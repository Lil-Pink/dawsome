//! The Meters window's view: one canvas (the spectrum's grid and its two curves, the peak meters
//! with their scale and clip marks, the six readouts and the loudness bar, all placed by
//! `ui/meters_layout.rs`) over a footer of widgets (Reset, the target, Tilt, and a line while
//! invalid samples were measured). The canvas is drawn whole on each frame, as the mixer's
//! meters are: it is a few rectangles, words and two paths of at most 256 points. Colours are
//! the palette's (the readouts on the readouts' glass, the shown curve in the accent, its hold
//! in the disabled text's grey, which stands 3:1 off the meters' ground in every theme, the level
//! lines' words on grounds of the plot's own colour, over the curves) and the mixer meters'
//! green, yellow and red. Nothing is drawn under `frame.with_clip` (the GPU
//! renderer drops shapes there): the curves' points are kept inside the plot by
//! `meters_layout::curve`.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, canvas as canvas_widget, column, container, responsive, row, space, text,
};
use std::sync::OnceLock;

use iced::{mouse, Center, Element, Fill, Point, Rectangle, Renderer, Size, Theme};

use crate::app::Message;
use crate::spectrum::Spectrum;
use crate::ui::fonts::size;
use crate::ui::hint::with_tip;
use crate::ui::meters_layout::{
    curve, db_y, frequency_x, level_words, level_words_at, level_words_ground, level_y, lufs_x,
    meter_fraction, on_target, scale_words, ticks, Layout, Readout, Target, FOOTER_HEIGHT, GRID_DB,
    GRID_HZ, PLOT_WORDS_GAP, READOUT_INSET, SCALE_DB, SCALE_TICK, TICK_WORDS_GAP,
};
use crate::ui::mixer::{centered, draw_meter};
use crate::ui::mixer_state::signed;
use crate::ui::palette;
use crate::ui::style;
use crate::ui::text_fit::{fit_width, text_width};

/// What the Meters window asks of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetersMessage {
    /// Forget the programme: the integrated loudness, the range, the maxes and the clip marks.
    Reset,
    /// Measure against this target from now on.
    Target(Target),
    /// Tilt the spectrum's curves, or stop.
    Tilt(bool),
}

/// What the Tilt switch says it does.
pub const TILT_TIP: &str =
    "Tilts the curve 4.5 dB per octave around 1 kHz, so a balanced mix reads flat";

/// What the window shows now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// Each side's peak meter, its hold mark (linear) and whether it went past 0 dBFS since
    /// the reset.
    pub levels: [f32; 2],
    pub marks: [f32; 2],
    pub clipped: [bool; 2],
    /// The readouts' values, in [`Readout::ALL`]'s order; none shows "—".
    pub readouts: [Option<f64>; 6],
    pub target: Target,
    /// Whether the spectrum's curves are tilted.
    pub tilt: bool,
}

impl Shown {
    fn value(&self, readout: Readout) -> Option<f64> {
        let at = Readout::ALL.iter().position(|&each| each == readout);
        at.and_then(|at| self.readouts[at])
    }
}

/// The window's content: the canvas over the footer, `spectrum` its curves (none: the grid
/// alone), `invalid` the footer's line, if any.
pub fn view<'a>(
    shown: Shown,
    spectrum: Option<&'a Spectrum>,
    invalid: Option<String>,
) -> Element<'a, Message> {
    let meters = canvas_widget(Meters { shown, spectrum })
        .width(Fill)
        .height(Fill);
    let message = |message| Message::Meters(message);
    let reset = button(text("Reset").size(size::LABEL))
        .padding([2, 8])
        .style(style::tool_button(false))
        .on_press(message(MetersMessage::Reset));
    let targets = Target::ALL.map(|target| {
        button(text(target.label()).size(size::LABEL))
            .padding([2, 8])
            .style(style::tool_button(target == shown.target))
            .on_press(message(MetersMessage::Target(target)))
            .into()
    });
    let tilt = button(text("Tilt").size(size::LABEL))
        .padding([2, 8])
        .style(style::tool_button(shown.tilt))
        .on_press(message(MetersMessage::Tilt(!shown.tilt)));
    let line = responsive(move |room| {
        let words = invalid.as_deref().unwrap_or_default();
        let shown = fit_width(words, room.width, size::LABEL)
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_default();
        container(
            text(shown)
                .size(size::LABEL)
                .color(style::WARNING)
                .wrapping(Wrapping::None),
        )
        .width(Fill)
        .height(Fill)
        .align_x(Horizontal::Right)
        .align_y(Center)
        .into()
    });
    let footer = row![
        reset,
        space().width(8),
        text("Target")
            .size(size::LABEL)
            .color(style::palette().text_secondary),
        row(targets).spacing(2),
        space().width(8),
        with_tip(tilt, TILT_TIP),
        space().width(8),
        line,
    ]
    .spacing(6)
    .align_y(Center);
    let footer = container(footer)
        .width(Fill)
        .height(FOOTER_HEIGHT)
        .padding([0, 12])
        .align_y(Center);
    container(column![meters, footer])
        .width(Fill)
        .height(Fill)
        .style(style::panel)
        .into()
}

/// The canvas.
struct Meters<'a> {
    shown: Shown,
    spectrum: Option<&'a Spectrum>,
}

impl canvas::Program<Message> for Meters<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let layout = Layout::of(bounds.size());
        let spectrum = layout.spectrum;
        frame.fill_rectangle(
            spectrum.position(),
            spectrum.size(),
            style::palette().meter_ground,
        );
        self.draw_spectrum(&mut frame, layout.plot);
        self.draw_peaks(&mut frame, &layout);
        self.draw_readouts(&mut frame, &layout);
        self.draw_loudness(&mut frame, layout.loudness);
        vec![frame.into_geometry()]
    }
}

impl Meters<'_> {
    /// The spectrum's grid on `plot` (a line at each of its frequencies, their words under the
    /// plot; a line at each of its levels), then the hold's curve and over it the shown one, then
    /// each level's words over its line at the plot's left, on a ground of the plot's colour.
    fn draw_spectrum(&self, frame: &mut Frame, plot: Rectangle) {
        let palette = style::palette();
        let foot = plot.y + plot.height;
        for (hz, words) in GRID_HZ {
            let x = frequency_x(hz, plot).round();
            frame.fill_rectangle(
                Point::new(x, plot.y),
                Size::new(1.0, plot.height),
                palette.grid_beat,
            );
            frame.fill_text(Text {
                content: words.to_owned(),
                position: Point::new(x, foot + PLOT_WORDS_GAP),
                color: palette.text_secondary,
                size: size::DENSE.into(),
                align_x: Horizontal::Center.into(),
                align_y: Vertical::Top,
                ..Text::default()
            });
        }
        for db in GRID_DB {
            let y = level_y(db, plot).round();
            frame.fill_rectangle(
                Point::new(plot.x, y),
                Size::new(plot.width, 1.0),
                palette.grid_beat,
            );
        }
        if let Some(spectrum) = self.spectrum {
            self.draw_curves(frame, plot, spectrum);
        }
        // The words last, so the curves pass under their grounds.
        static WIDTHS: OnceLock<[f32; GRID_DB.len()]> = OnceLock::new();
        let widths =
            WIDTHS.get_or_init(|| GRID_DB.map(|db| text_width(&level_words(db), size::DENSE)));
        for (db, &width) in GRID_DB.into_iter().zip(widths) {
            let ground = level_words_ground(db, plot, width);
            frame.fill_rectangle(ground.position(), ground.size(), palette.meter_ground);
            frame.fill_text(Text {
                content: level_words(db),
                position: level_words_at(db, plot),
                color: palette.text_secondary,
                size: size::DENSE.into(),
                align_x: Horizontal::Left.into(),
                align_y: Vertical::Bottom,
                ..Text::default()
            });
        }
    }

    /// The hold's curve of `spectrum` on `plot`, and over it the shown one.
    fn draw_curves(&self, frame: &mut Frame, plot: Rectangle, spectrum: &Spectrum) {
        let palette = style::palette();
        let tilt = self.shown.tilt;
        let curves = [
            (
                curve(plot, spectrum.shown_bins(), spectrum.bin_hz(), |bin| {
                    spectrum.hold(bin, tilt)
                }),
                palette.text_disabled,
                1.0,
            ),
            (
                curve(plot, spectrum.shown_bins(), spectrum.bin_hz(), |bin| {
                    spectrum.shown(bin, tilt)
                }),
                palette::accent(),
                1.5,
            ),
        ];
        for (points, color, width) in curves {
            let Some((&first, rest)) = points.split_first() else {
                continue;
            };
            let path = Path::new(|line| {
                line.move_to(first);
                rest.iter().for_each(|&point| line.line_to(point));
            });
            frame.stroke(&path, Stroke::default().with_color(color).with_width(width));
        }
    }

    /// Each side's bar on its ground with its hold mark, its clip mark (red once past 0 dBFS,
    /// until the reset), its letter, and the scale left of them.
    fn draw_peaks(&self, frame: &mut Frame, layout: &Layout) {
        let palette = style::palette();
        for (side, letter) in ["L", "R"].into_iter().enumerate() {
            let bar = layout.bars[side];
            frame.fill_rectangle(bar.position(), bar.size(), palette.meter_ground);
            draw_meter(
                frame,
                bar,
                self.shown.levels[side],
                self.shown.marks[side],
                |level| (meter_fraction(level) * bar.height).round(),
            );
            let clip = layout.clips[side];
            let lit = if self.shown.clipped[side] {
                style::METER_RED
            } else {
                palette.led_off
            };
            frame.fill_rectangle(clip.position(), clip.size(), lit);
            let row = layout.sides[side];
            centered(
                frame,
                letter,
                row.center(),
                palette.text_secondary,
                size::DENSE,
            );
        }
        let bar = layout.bars[0];
        let right = layout.scale_words_right();
        for db in SCALE_DB {
            let y = db_y(db, bar).round().min(bar.y + bar.height - 1.0);
            frame.fill_rectangle(
                Point::new(bar.x - SCALE_TICK, y),
                Size::new(SCALE_TICK, 1.0),
                palette.text_secondary,
            );
        }
        for db in scale_words(bar) {
            frame.fill_text(Text {
                content: signed(db, 0, ""),
                position: Point::new(right, db_y(db, bar).round()),
                color: palette.text_secondary,
                size: size::DENSE.into(),
                align_x: Horizontal::Right.into(),
                align_y: Vertical::Center,
                ..Text::default()
            });
        }
    }

    /// Each readout on the readouts' glass: its words at its top, its number and unit along
    /// its foot, the integrated loudness in the meters' green within 1 LU of the target.
    fn draw_readouts(&self, frame: &mut Frame, layout: &Layout) {
        let palette = style::palette();
        for (&rect, readout) in layout.readouts.iter().zip(Readout::ALL) {
            frame.fill_rectangle(rect.position(), rect.size(), palette.lcd);
            let value = self.shown.value(readout);
            let number_color =
                if readout == Readout::Integrated && on_target(value, self.shown.target) {
                    style::METER_GREEN
                } else {
                    palette.lcd_text
                };
            let foot = rect.y + rect.height - READOUT_INSET;
            let words = [
                (
                    readout.label().to_owned(),
                    Point::new(rect.x + READOUT_INSET, rect.y + READOUT_INSET),
                    Horizontal::Left,
                    Vertical::Top,
                    size::LABEL,
                    palette.text_secondary,
                ),
                (
                    readout.text(value),
                    Point::new(rect.x + READOUT_INSET, foot),
                    Horizontal::Left,
                    Vertical::Bottom,
                    size::TITLE,
                    number_color,
                ),
                (
                    readout.unit().to_owned(),
                    Point::new(rect.x + rect.width - READOUT_INSET, foot),
                    Horizontal::Right,
                    Vertical::Bottom,
                    size::DENSE,
                    palette.text_secondary,
                ),
            ];
            for (content, position, align_x, align_y, size, color) in words {
                frame.fill_text(Text {
                    content,
                    position,
                    color,
                    size: size.into(),
                    align_x: align_x.into(),
                    align_y,
                    ..Text::default()
                });
            }
        }
    }

    /// The loudness bar: filled to the momentary loudness in the meters' green, a line at the
    /// integrated loudness, and the ticks of broadcast's and streaming's loudness (and the
    /// target's), the target's brighter, their words under the bar.
    fn draw_loudness(&self, frame: &mut Frame, bar: Rectangle) {
        let palette = style::palette();
        frame.fill_rectangle(bar.position(), bar.size(), palette.meter_ground);
        if let Some(momentary) = self.shown.value(Readout::Momentary) {
            let width = (lufs_x(momentary, bar) - bar.x).round();
            if width > 0.0 {
                frame.fill_rectangle(
                    bar.position(),
                    Size::new(width, bar.height),
                    style::METER_GREEN,
                );
            }
        }
        for tick in ticks(self.shown.target) {
            let x = lufs_x(tick.lufs, bar).round();
            let color = if tick.target {
                palette.text
            } else {
                palette.text_secondary
            };
            frame.fill_rectangle(Point::new(x, bar.y), Size::new(1.0, bar.height), color);
            let (words_x, align_x) = if tick.words_left {
                (x - TICK_WORDS_GAP, Horizontal::Right)
            } else {
                (x + TICK_WORDS_GAP, Horizontal::Left)
            };
            frame.fill_text(Text {
                content: tick.words,
                position: Point::new(words_x, bar.y + bar.height + 2.0),
                color,
                size: size::DENSE.into(),
                align_x: align_x.into(),
                align_y: Vertical::Top,
                ..Text::default()
            });
        }
        if let Some(integrated) = self.shown.value(Readout::Integrated) {
            let x = lufs_x(integrated, bar).round();
            frame.fill_rectangle(
                Point::new((x - 1.0).max(bar.x), bar.y),
                Size::new(2.0, bar.height),
                palette.text,
            );
        }
    }
}
