//! The Meters window's geometry and words, pure: where its parts lie at any size, a level's
//! height on a peak meter, a loudness's place on the loudness bar, the readouts' text, the
//! loudness target and the rule that colours the integrated loudness. No widgets: the canvas
//! (`ui/meters_window.rs`) draws what this places, and its tests hold the words to their room.
//!
//! At the window's first size, 720 × 480, the canvas over the footer is 440 tall: the spectrum's
//! panel x 12..708, y 12..252, taking what the fixed lower part leaves; under it the peak meters
//! x 12..140, y 268..440 (each side's clip mark, its bar from 0 down to −60 dBFS, its letter),
//! the readouts x 156..708, y 268..392 in two rows of three, and the loudness bar x 156..708,
//! y 400..420, its ticks' words under it. In the spectrum's panel the curves' plot runs 20 Hz to
//! 20 kHz across (log) and 0 to −90 dB down, the frequencies' words in a band under it.

use std::ops::Range;

use iced::widget::text::LineHeight;
use iced::{Point, Rectangle, Size};

use crate::spectrum::{LOWEST_HZ, SHOWN_FLOOR_DB};
use crate::ui::fonts::size;
use crate::ui::mixer_state::signed;

/// The window's size at its first opening, and the least it is made.
pub const WINDOW_SIZE: Size = Size::new(720.0, 480.0);
pub const WINDOW_MIN: Size = Size::new(520.0, 380.0);
/// The footer's band under the canvas: its 24 px controls with 8 px over and under.
pub const FOOTER_HEIGHT: f32 = 40.0;

/// The canvas's padding at its edges, and the room between the spectrum and the part under it.
const PAD: f32 = 12.0;
const LOWER_GAP: f32 = 16.0;
/// The part under the spectrum: fixed, so the spectrum takes what a taller window gives.
const LOWER_HEIGHT: f32 = 172.0;
/// The peak meters' column and the room right of it.
const PEAKS_WIDTH: f32 = 128.0;
const PEAKS_GAP: f32 = 16.0;
/// A side's bar, where each starts from the column's left (44 and 76 in the window), its clip
/// mark over it and the gap under that, and its letter's row under the bar.
pub const BAR_WIDTH: f32 = 24.0;
const BAR_LEFT: [f32; 2] = [32.0, 64.0];
const CLIP_HEIGHT: f32 = 6.0;
const CLIP_GAP: f32 = 6.0;
const SIDE_HEIGHT: f32 = 16.0;
const SIDE_GAP: f32 = 4.0;
/// The scale's tick marks reach this far left of the bars, its words end this far.
pub const SCALE_TICK: f32 = 4.0;
const SCALE_WORDS: f32 = 6.0;
/// A readout, the room between two, and the loudness bar under them.
const READOUT_HEIGHT: f32 = 56.0;
const READOUT_GAP: f32 = 12.0;
/// How far inside its box a readout's words stand.
pub const READOUT_INSET: f32 = 8.0;
const BAR_GAP: f32 = 8.0;
const LOUDNESS_HEIGHT: f32 = 20.0;
/// The room between a tick and the words beside it.
pub const TICK_WORDS_GAP: f32 = 3.0;
/// The spectrum's plot inside its panel: the room over its 0 dB line, at its sides, and the band
/// under it holding the frequencies' words (their line and 3 px either side).
const PLOT_TOP: f32 = 6.0;
const PLOT_SIDE: f32 = 2.0;
pub const PLOT_WORDS_GAP: f32 = 3.0;
const PLOT_WORDS_BAND: f32 = size::DENSE + 2.0 * PLOT_WORDS_GAP;
/// The decades from 20 Hz to 20 kHz, across the plot.
const DECADES: f32 = 3.0;
/// The most points a curve has. Why: the software renderer draws a path whole, its cost
/// growing with its points, and 256 are more than a 3 px step needs at the first size.
pub const MOST_POINTS: usize = 256;
/// The plot's grid: a line at each frequency, its words under the plot, and a line at each
/// level with its words over it.
pub const GRID_HZ: [(f32, &str); 8] = [
    (50.0, "50"),
    (100.0, "100"),
    (200.0, "200"),
    (500.0, "500"),
    (1000.0, "1k"),
    (2000.0, "2k"),
    (5000.0, "5k"),
    (10_000.0, "10k"),
];
pub const GRID_DB: [f32; 4] = [-20.0, -40.0, -60.0, -80.0];

/// The peak meters show 0 dBFS at their top down to this at their foot, as the mixer's floor.
pub const METER_FLOOR_DB: f32 = -60.0;
/// The scale beside the peak meters: a tick at each, words where they fit ([`scale_words`]).
pub const SCALE_DB: [f32; 7] = [0.0, -3.0, -6.0, -10.0, -20.0, -40.0, -60.0];
/// The least room between two of the scale's worded marks: the words' line and 6 px. Why 6:
/// with 2, "0" and "−6" 14 px apart read as one crowded label.
const SCALE_SPACING: f32 = size::DENSE + 6.0;
/// The loudness bar runs from this to 0 LUFS.
pub const BAR_FLOOR_LUFS: f64 = -40.0;
/// How near the integrated loudness must read to the target to be drawn in the meters' green.
pub const ON_TARGET_LU: f64 = 1.0;

/// Where the Meters window's parts lie on a canvas of a size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The spectrum's panel, and the plot inside it where the grid and the curves lie.
    pub spectrum: Rectangle,
    pub plot: Rectangle,
    /// Each side's bar (left, right), its clip mark over it and its letter's row under it.
    pub bars: [Rectangle; 2],
    pub clips: [Rectangle; 2],
    pub sides: [Rectangle; 2],
    /// The readouts, in [`Readout::ALL`]'s order: two rows of three.
    pub readouts: [Rectangle; 6],
    /// The loudness bar, [`BAR_FLOOR_LUFS`] to 0 LUFS.
    pub loudness: Rectangle,
}

impl Layout {
    /// The parts on a canvas `canvas` big: the window's size less [`FOOTER_HEIGHT`].
    pub fn of(canvas: Size) -> Self {
        let lower = canvas.height - LOWER_HEIGHT;
        let spectrum = Rectangle {
            x: PAD,
            y: PAD,
            width: (canvas.width - 2.0 * PAD).max(0.0),
            height: (lower - LOWER_GAP - PAD).max(0.0),
        };
        let plot = Rectangle {
            x: spectrum.x + PLOT_SIDE,
            y: spectrum.y + PLOT_TOP,
            width: (spectrum.width - 2.0 * PLOT_SIDE).max(0.0),
            height: (spectrum.height - PLOT_TOP - PLOT_WORDS_BAND).max(0.0),
        };
        let bar_top = lower + CLIP_HEIGHT + CLIP_GAP;
        let side_top = canvas.height - SIDE_HEIGHT;
        let column = |at: f32, y: f32, height: f32| Rectangle {
            x: PAD + at,
            y,
            width: BAR_WIDTH,
            height,
        };
        let bars = BAR_LEFT.map(|at| column(at, bar_top, side_top - SIDE_GAP - bar_top));
        let clips = BAR_LEFT.map(|at| column(at, lower, CLIP_HEIGHT));
        let sides = BAR_LEFT.map(|at| column(at, side_top, SIDE_HEIGHT));
        let left = PAD + PEAKS_WIDTH + PEAKS_GAP;
        let width = (canvas.width - PAD - left).max(0.0);
        let readout_width = ((width - 2.0 * READOUT_GAP) / 3.0).max(0.0);
        let readouts = std::array::from_fn(|index| {
            let (row, column) = ((index / 3) as f32, (index % 3) as f32);
            Rectangle {
                x: left + column * (readout_width + READOUT_GAP),
                y: lower + row * (READOUT_HEIGHT + READOUT_GAP),
                width: readout_width,
                height: READOUT_HEIGHT,
            }
        });
        let loudness = Rectangle {
            x: left,
            y: lower + 2.0 * READOUT_HEIGHT + READOUT_GAP + BAR_GAP,
            width,
            height: LOUDNESS_HEIGHT,
        };
        Self {
            spectrum,
            plot,
            bars,
            clips,
            sides,
            readouts,
            loudness,
        }
    }

    /// The x the scale's words end at, left of the bars.
    pub fn scale_words_right(&self) -> f32 {
        self.bars[0].x - SCALE_WORDS
    }
}

/// The canvas a window `window` big holds over its footer: as the tests and the probe lay it
/// out (the window's canvas is told its own size).
#[cfg(test)]
pub fn canvas_size(window: Size) -> Size {
    Size::new(window.width, (window.height - FOOTER_HEIGHT).max(0.0))
}

/// How much of a peak meter fills for a sample peak of `level` (linear): (dB + 60)/60, nothing
/// at −60 dBFS and below, all of it at 0 dBFS and above.
pub fn meter_fraction(level: f32) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * level.log10();
    ((db - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0)
}

/// Where `db` lies on `bar`: its top at 0 dBFS, its foot at [`METER_FLOOR_DB`].
pub fn db_y(db: f32, bar: Rectangle) -> f32 {
    bar.y + bar.height * (db / METER_FLOOR_DB).clamp(0.0, 1.0)
}

/// The marks of [`SCALE_DB`] that get words on `bar`, top down: each at least
/// [`SCALE_SPACING`] under the last one worded, so no two crowd. At the first size's 140 px:
/// 0, −10, −20, −40 and −60.
pub fn scale_words(bar: Rectangle) -> Vec<f32> {
    let mut worded: Vec<f32> = Vec::new();
    for db in SCALE_DB {
        let y = db_y(db, bar);
        if worded
            .last()
            .is_none_or(|&last| y - db_y(last, bar) >= SCALE_SPACING)
        {
            worded.push(db);
        }
    }
    worded
}

/// Where `lufs` lies across `bar`, [`BAR_FLOOR_LUFS`] at its left to 0 at its right.
pub fn lufs_x(lufs: f64, bar: Rectangle) -> f32 {
    let share = ((lufs - BAR_FLOOR_LUFS) / -BAR_FLOOR_LUFS).clamp(0.0, 1.0);
    bar.x + bar.width * share as f32
}

/// Where `hz` lies across `plot`: 20 Hz at its left to 20 kHz at its right, log; outside those,
/// at the edge.
pub fn frequency_x(hz: f32, plot: Rectangle) -> f32 {
    let share = ((hz / LOWEST_HZ).log10() / DECADES).clamp(0.0, 1.0);
    plot.x + plot.width * share
}

/// Where a level of `db` lies down `plot`: 0 dB at its top to [`SHOWN_FLOOR_DB`] at its foot;
/// louder at the top, quieter at the foot.
pub fn level_y(db: f32, plot: Rectangle) -> f32 {
    plot.y + plot.height * (db / SHOWN_FLOOR_DB).clamp(0.0, 1.0)
}

/// A curve of the spectrum on `plot`: the bins `bins`, `bin_hz` apart, each reading `value`.
/// One point per column of ⌈width/256⌉ px, at the column's middle, so never more than
/// [`MOST_POINTS`]: a column reads the highest of the bins in it; one with none (in the bass,
/// where bins lie further apart than columns) reads the bin nearest its middle, so the bass
/// draws as steps; past the last bin (half the rate, under 20 kHz) the curve ends, its last
/// point no further right than that bin. Every point lies inside `plot`.
pub fn curve(
    plot: Rectangle,
    bins: Range<usize>,
    bin_hz: f32,
    value: impl Fn(usize) -> f32,
) -> Vec<Point> {
    let column = (plot.width / MOST_POINTS as f32).ceil();
    let Some(last) = bins.clone().last() else {
        return Vec::new();
    };
    if column < 1.0 {
        return Vec::new();
    }
    let columns = (plot.width / column).ceil() as usize;
    let x_of = |bin: usize| frequency_x(bin as f32 * bin_hz, plot) - plot.x;
    let mut highest: Vec<Option<f32>> = vec![None; columns];
    for bin in bins.clone() {
        let at = ((x_of(bin) / column) as usize).min(columns - 1);
        highest[at] = Some(highest[at].map_or(value(bin), |most| most.max(value(bin))));
    }
    let end = x_of(last);
    let nearest = |middle: f32| {
        let hz = LOWEST_HZ * 10f32.powf(DECADES * middle / plot.width);
        let below = ((hz / bin_hz) as usize).clamp(bins.start, last);
        let above = (below + 1).min(last);
        if (x_of(above) - middle).abs() < (middle - x_of(below)).abs() {
            above
        } else {
            below
        }
    };
    highest
        .iter()
        .enumerate()
        .map_while(|(index, most)| {
            let middle = (index as f32 + 0.5) * column;
            let level = match *most {
                Some(most) => most,
                None if middle <= end => value(nearest(middle)),
                None => return None,
            };
            Some(Point::new(plot.x + middle.min(end), level_y(level, plot)))
        })
        .collect()
}

/// A level line's words: "−20 dB".
pub fn level_words(db: f32) -> String {
    signed(db, 0, " dB")
}

/// How far a level line's ground reaches past its words, left and right.
const WORDS_GROUND_PAD: f32 = 2.0;

/// Where a level line's words stand on `plot`: their bottom-left corner, over the line at `db`
/// at the plot's left.
pub fn level_words_at(db: f32, plot: Rectangle) -> Point {
    Point::new(
        plot.x + PLOT_WORDS_GAP,
        level_y(db, plot).round() - PLOT_WORDS_GAP,
    )
}

/// The ground behind a level line's words, `width` their measured width: from the line up past
/// the words' line, a little wider than them. Drawn in the plot's own colour after the curves
/// and under the words, so a curve never crosses the glyphs; it stops at the line, which stays.
pub fn level_words_ground(db: f32, plot: Rectangle, width: f32) -> Rectangle {
    let at = level_words_at(db, plot);
    let line = level_y(db, plot).round();
    let top = at.y - LineHeight::default().to_absolute(size::DENSE.into()).0;
    Rectangle {
        x: at.x - WORDS_GROUND_PAD,
        y: top,
        width: width + 2.0 * WORDS_GROUND_PAD,
        height: line - top,
    }
}

/// A loudness target the window is set to: where a song is turned to on streaming services
/// (−14 LUFS), a quieter one some use (−16), and broadcast's (−23, EBU R 128).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Streaming,
    Quieter,
    Broadcast,
}

impl Target {
    pub const ALL: [Target; 3] = [Target::Streaming, Target::Quieter, Target::Broadcast];

    /// Its loudness, LUFS.
    pub fn lufs(self) -> i64 {
        match self {
            Target::Streaming => -14,
            Target::Quieter => -16,
            Target::Broadcast => -23,
        }
    }

    /// The target of `lufs`; none for a loudness that is no target here.
    pub fn of_lufs(lufs: i64) -> Option<Self> {
        Self::ALL.into_iter().find(|target| target.lufs() == lufs)
    }

    /// Its button's words: "−14".
    pub fn label(self) -> String {
        signed(self.lufs() as f32, 0, "")
    }
}

/// A labelled tick on the loudness bar: its loudness, its words and which side of the tick
/// they stand, and whether it is the target (drawn brighter).
#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    pub lufs: f64,
    pub words: String,
    /// The words end left of the tick instead of starting right of it.
    pub words_left: bool,
    pub target: bool,
}

/// The loudness bar's ticks for `target`: broadcast's (−23, "EBU") and streaming's (−14,
/// "streaming") always, and the target's own when it is neither. Why −16's words stand left of
/// its tick: right of it they would run into "streaming" 2 LU on.
pub fn ticks(target: Target) -> Vec<Tick> {
    let tick = |of: Target, words: String, words_left: bool| Tick {
        lufs: of.lufs() as f64,
        words,
        words_left,
        target: of == target,
    };
    let mut ticks = vec![tick(Target::Broadcast, "EBU".to_owned(), false)];
    if target == Target::Quieter {
        ticks.push(tick(Target::Quieter, Target::Quieter.label(), true));
    }
    ticks.push(tick(Target::Streaming, "streaming".to_owned(), false));
    ticks
}

/// A readout of the window, in its order: the loudness of the last 400 ms and 3 s, of the
/// whole song played since the reset (integrated) and its range, and the highest true peak and
/// sample peak since the reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readout {
    Momentary,
    ShortTerm,
    Integrated,
    Range,
    TruePeak,
    SamplePeak,
}

impl Readout {
    pub const ALL: [Readout; 6] = [
        Readout::Momentary,
        Readout::ShortTerm,
        Readout::Integrated,
        Readout::Range,
        Readout::TruePeak,
        Readout::SamplePeak,
    ];

    /// Its words over the number.
    pub fn label(self) -> &'static str {
        match self {
            Readout::Momentary => "Momentary",
            Readout::ShortTerm => "Short-term",
            Readout::Integrated => "Integrated",
            Readout::Range => "Range",
            Readout::TruePeak => "True peak max",
            // Not "Sample peak max": 100 px, wider than the box's room at the least size.
            Readout::SamplePeak => "Peak max",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Readout::Momentary | Readout::ShortTerm | Readout::Integrated => "LUFS",
            Readout::Range => "LU",
            Readout::TruePeak => "dBTP",
            Readout::SamplePeak => "dBFS",
        }
    }

    /// `value` as the readout shows it: rounded to a tenth (EBU Tech 3341: no more than one
    /// decimal) with the mixer's minus sign, a plus before a peak over 0 dB (the range is never
    /// below 0 and has no sign), and "—" for none (silence, a window not filled yet, a gate
    /// nothing passed).
    pub fn text(self, value: Option<f64>) -> String {
        let Some(value) = value.map(tenths) else {
            return "\u{2014}".to_owned();
        };
        match self {
            Readout::Range => format!("{value:.1}"),
            _ => signed(value as f32, 1, ""),
        }
    }
}

/// `value` rounded to a tenth, halves away from zero: what a readout shows and what the target
/// rule reads, so the colour never disagrees with the number.
fn tenths(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// Whether the integrated loudness `integrated` reads within [`ON_TARGET_LU`] of `target`, as
/// shown (to a tenth): it is then drawn in the meters' green.
pub fn on_target(integrated: Option<f64>, target: Target) -> bool {
    integrated.is_some_and(|value| (tenths(value) - target.lufs() as f64).abs() <= ON_TARGET_LU)
}

/// The line the footer shows while samples that were not numbers were measured since the reset;
/// none while there were none.
pub fn invalid_samples_line(count: u64) -> Option<String> {
    match count {
        0 => None,
        1 => Some("A plugin sent 1 invalid sample; it was measured as silence".to_owned()),
        count => Some(format!(
            "A plugin sent {count} invalid samples; they were measured as silence"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::text_fit::text_width;

    // Each level line's ground, at the first size and the least: it holds its words (their
    // measured width, a whole line's height above where they stand), stays inside the plot, and
    // ends on the line's own row, so the line still shows under it.
    #[test]
    fn a_level_lines_ground_holds_its_words_and_spares_its_line() {
        for window in [WINDOW_SIZE, WINDOW_MIN] {
            let plot = Layout::of(canvas_size(window)).plot;
            for db in GRID_DB {
                let width = text_width(&level_words(db), size::DENSE);
                let at = level_words_at(db, plot);
                let ground = level_words_ground(db, plot, width);
                assert!(
                    ground.x < at.x && at.x + width < ground.x + ground.width,
                    "{db}"
                );
                assert!(
                    ground.y <= at.y - size::DENSE * 1.3 + 1e-3,
                    "{db}: {ground:?}"
                );
                assert_eq!(ground.y + ground.height, level_y(db, plot).round(), "{db}");
                assert!(ground.x >= plot.x && ground.y >= plot.y, "{db}: {ground:?}");
            }
        }
    }

    // The spec's places at the first size (720 × 480, a 440 px canvas), by hand.
    #[test]
    fn the_first_size_places_each_part_where_the_design_has_it() {
        let layout = Layout::of(canvas_size(WINDOW_SIZE));
        assert_eq!(
            layout.spectrum,
            Rectangle::new((12.0, 12.0).into(), Size::new(696.0, 240.0))
        );
        assert_eq!(
            layout.bars.map(|bar| (bar.x, bar.y, bar.width, bar.height)),
            [(44.0, 280.0, 24.0, 140.0), (76.0, 280.0, 24.0, 140.0)]
        );
        assert_eq!(
            layout.clips.map(|clip| (clip.y, clip.height)),
            [(268.0, 6.0); 2]
        );
        assert_eq!(
            layout.sides.map(|side| (side.y, side.height)),
            [(424.0, 16.0); 2]
        );
        let first = layout.readouts[0];
        let last = layout.readouts[5];
        assert_eq!(
            (first.x, first.y, first.width, first.height),
            (156.0, 268.0, 176.0, 56.0)
        );
        assert_eq!((last.x + last.width, last.y + last.height), (708.0, 392.0));
        assert_eq!(
            (layout.loudness.x, layout.loudness.y, layout.loudness.width),
            (156.0, 400.0, 552.0)
        );
    }

    // At the least size the lower part keeps its height and the spectrum gives way: 140 px
    // of it (340 − 172 − 16 − 12) over the same 172 px.
    #[test]
    fn the_spectrum_gives_way_in_a_smaller_window() {
        let layout = Layout::of(canvas_size(WINDOW_MIN));
        assert_eq!(layout.spectrum.height, 140.0);
        assert_eq!(layout.bars[0].height, 140.0);
        assert_eq!(layout.readouts[0].y, 168.0);
        assert_eq!(layout.loudness.width, 352.0);
    }

    #[test]
    fn levels_fill_from_minus_60_to_0_dbfs() {
        assert_eq!(meter_fraction(0.0), 0.0);
        assert_eq!(meter_fraction(0.001), 0.0, "−60 dBFS: the floor");
        assert_eq!(meter_fraction(1.0), 1.0);
        assert_eq!(meter_fraction(2.0), 1.0, "past full scale: held at the top");
        assert!(
            (meter_fraction(0.5) - (60.0 - 6.0206) / 60.0).abs() < 1e-4,
            "−6 dBFS"
        );
        let bar = Rectangle::new((0.0, 280.0).into(), Size::new(24.0, 140.0));
        assert_eq!(
            (db_y(0.0, bar), db_y(-60.0, bar), db_y(-30.0, bar)),
            (280.0, 420.0, 350.0)
        );
        assert_eq!(db_y(-80.0, bar), 420.0, "below the floor: at the foot");
    }

    // At 140 px (2.33 px a dB) −3 lies 7 px under 0 and −6 14: closer than the 17 px each
    // worded mark keeps, so they keep their ticks alone; −10 lies 23.3 under 0.
    #[test]
    fn the_scale_words_the_marks_with_room() {
        let first = Layout::of(canvas_size(WINDOW_SIZE));
        assert_eq!(
            scale_words(first.bars[0]),
            [0.0, -10.0, -20.0, -40.0, -60.0]
        );
        let widest = SCALE_DB
            .iter()
            .map(|&db| text_width(&signed(db, 0, ""), size::DENSE))
            .fold(0.0, f32::max);
        assert!(
            first.scale_words_right() - widest >= PAD - 2.0,
            "the scale's words, {widest} px, keep inside the canvas's padding"
        );
    }

    #[test]
    fn loudness_lies_across_minus_40_to_0_lufs() {
        let bar = Rectangle::new((156.0, 400.0).into(), Size::new(552.0, 20.0));
        assert_eq!(lufs_x(-40.0, bar), 156.0);
        assert_eq!(lufs_x(0.0, bar), 708.0);
        assert_eq!(lufs_x(-20.0, bar), 432.0);
        assert_eq!(lufs_x(-70.0, bar), 156.0);
        assert_eq!(lufs_x(3.0, bar), 708.0);
    }

    // Every target's ticks: their words inside the canvas and clear of one another, at the
    // least size and the first.
    #[test]
    fn the_bars_tick_words_keep_apart() {
        for window in [WINDOW_MIN, WINDOW_SIZE] {
            let bar = Layout::of(canvas_size(window)).loudness;
            for target in Target::ALL {
                let spans: Vec<(f32, f32)> = ticks(target)
                    .iter()
                    .map(|tick| {
                        let x = lufs_x(tick.lufs, bar);
                        let width = text_width(&tick.words, size::DENSE);
                        if tick.words_left {
                            (x - TICK_WORDS_GAP - width, x - TICK_WORDS_GAP)
                        } else {
                            (x + TICK_WORDS_GAP, x + TICK_WORDS_GAP + width)
                        }
                    })
                    .collect();
                for pair in spans.windows(2) {
                    assert!(pair[0].1 < pair[1].0, "{target:?} at {window:?}: {spans:?}");
                }
                assert!(spans
                    .iter()
                    .all(|&(from, to)| from >= 0.0 && to <= window.width));
            }
        }
        assert_eq!(
            ticks(Target::Quieter)
                .iter()
                .map(|tick| (tick.lufs, tick.target))
                .collect::<Vec<_>>(),
            [(-23.0, false), (-16.0, true), (-14.0, false)]
        );
        assert!(ticks(Target::Broadcast)[0].target);
    }

    // One decimal, the typographic minus, "—" for none; −0.04 reads 0.0, never −0.0; an exact
    // half rounds away from zero (−22.25, exact in binary, to −22.3).
    #[test]
    fn readouts_read_to_a_tenth_with_the_mixers_minus() {
        let minus = "\u{2212}";
        assert_eq!(
            Readout::Integrated.text(Some(-14.0)),
            format!("{minus}14.0")
        );
        assert_eq!(
            Readout::Integrated.text(Some(-22.9933)),
            format!("{minus}23.0")
        );
        assert_eq!(
            Readout::Momentary.text(Some(-22.25)),
            format!("{minus}22.3")
        );
        assert_eq!(Readout::ShortTerm.text(Some(-8.04)), format!("{minus}8.0"));
        assert_eq!(Readout::TruePeak.text(Some(-0.04)), "0.0");
        assert_eq!(Readout::TruePeak.text(Some(0.26)), "+0.3");
        assert_eq!(Readout::SamplePeak.text(Some(-0.3)), format!("{minus}0.3"));
        assert_eq!(Readout::Range.text(Some(5.27)), "5.3");
        assert_eq!(Readout::Range.text(Some(0.0)), "0.0");
        for readout in Readout::ALL {
            assert_eq!(readout.text(None), "\u{2014}", "{readout:?}");
        }
    }

    // Within 1.0 LU of the target as shown, both edges in: −13.0 and −15.0 for −14; −12.9
    // (shown) is out, and so is −15.06, shown −15.1; −12.96 is shown −13.0, so it is in.
    #[test]
    fn the_integrated_loudness_is_on_target_within_1_lu_as_shown() {
        let on = |value: f64, target| on_target(Some(value), target);
        assert!(on(-14.0, Target::Streaming));
        assert!(on(-13.0, Target::Streaming) && on(-15.0, Target::Streaming));
        assert!(!on(-12.9, Target::Streaming) && !on(-15.06, Target::Streaming));
        assert!(on(-12.96, Target::Streaming));
        assert!(on(-22.0, Target::Broadcast) && !on(-21.9, Target::Broadcast));
        assert!(on(-17.0, Target::Quieter) && !on(-14.0, Target::Quieter));
        assert!(!on_target(None, Target::Streaming));
    }

    #[test]
    fn targets_name_their_loudness() {
        assert_eq!(Target::default(), Target::Streaming);
        assert_eq!(
            Target::ALL.map(Target::lufs),
            [-14, -16, -23],
            "streaming, quieter, broadcast"
        );
        assert_eq!(Target::Broadcast.label(), "\u{2212}23");
        assert_eq!(Target::of_lufs(-16), Some(Target::Quieter));
        assert_eq!(Target::of_lufs(-18), None);
    }

    // Each readout's words, the widest number it can show and its unit fit its box at the least
    // size: the canvas draws them, which the layout dump does not see.
    #[test]
    fn each_readouts_words_fit_its_box_at_the_least_size() {
        let readout = Layout::of(canvas_size(WINDOW_MIN)).readouts[0];
        for kind in Readout::ALL {
            let label = text_width(kind.label(), size::LABEL);
            let number = text_width(&kind.text(Some(-150.04)), size::TITLE);
            let unit = text_width(kind.unit(), size::DENSE);
            assert!(
                label + 2.0 * READOUT_INSET <= readout.width,
                "{kind:?}'s label"
            );
            assert!(
                number + unit + 3.0 * READOUT_INSET <= readout.width,
                "{kind:?}'s number and unit: {number} + {unit} in {}",
                readout.width
            );
        }
    }

    #[test]
    fn the_invalid_samples_line_counts_them() {
        assert_eq!(invalid_samples_line(0), None);
        assert_eq!(
            invalid_samples_line(1).as_deref(),
            Some("A plugin sent 1 invalid sample; it was measured as silence")
        );
        assert_eq!(
            invalid_samples_line(96).as_deref(),
            Some("A plugin sent 96 invalid samples; they were measured as silence")
        );
    }

    // The plot inside the spectrum's panel at the first size: 2 px in at the sides, 6 under its
    // top, and the frequencies' band, 11 + 6 px, under it: x 14..706, y 18..235.
    #[test]
    fn the_plot_lies_inside_the_spectrums_panel() {
        let layout = Layout::of(canvas_size(WINDOW_SIZE));
        assert_eq!(
            layout.plot,
            Rectangle::new((14.0, 18.0).into(), Size::new(692.0, 217.0))
        );
        assert_eq!(Layout::of(canvas_size(WINDOW_MIN)).plot.height, 117.0);
    }

    // 20 Hz at the plot's left, 20 kHz at its right, a decade a third of the way; 0 dB at its
    // top, −90 at its foot; beyond either end, at the edge.
    #[test]
    fn the_plots_axes_run_20_hz_to_20_khz_and_0_to_minus_90_db() {
        let plot = Rectangle::new((14.0, 18.0).into(), Size::new(690.0, 180.0));
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(near(frequency_x(20.0, plot), 14.0));
        assert!(near(frequency_x(200.0, plot), 244.0));
        assert!(near(frequency_x(2000.0, plot), 474.0));
        assert!(near(frequency_x(20_000.0, plot), 704.0));
        assert_eq!(frequency_x(10.0, plot), 14.0, "under 20 Hz: the left edge");
        assert_eq!(
            frequency_x(40_000.0, plot),
            704.0,
            "over 20 kHz: the right edge"
        );
        assert_eq!(level_y(0.0, plot), 18.0);
        assert_eq!(level_y(-45.0, plot), 108.0);
        assert_eq!(level_y(-90.0, plot), 198.0);
        assert_eq!(level_y(6.0, plot), 18.0, "over 0 dB: the top");
        assert_eq!(level_y(-120.0, plot), 198.0, "under −90 dB: the foot");
    }

    /// A plot `width` wide at the first size's place.
    fn plot(width: f32) -> Rectangle {
        Rectangle::new((14.0, 18.0).into(), Size::new(width, 217.0))
    }

    /// 48 kHz's bins: 11.71875 Hz apart, 2 (23.4 Hz) to 1706 (19 992 Hz) drawn.
    const BIN_HZ_48K: f32 = 48_000.0 / 4096.0;

    // A curve has one point per column of ⌈width/256⌉ px, never more than 256: 3 px columns at
    // the first size's 692 px, 231 points.
    #[test]
    fn a_curve_has_at_most_256_points() {
        for width in [10.0, 255.0, 256.0, 257.0, 692.0, 1000.0, 3836.0] {
            let points = curve(plot(width), 2..1707, BIN_HZ_48K, |_| -50.0);
            assert!(
                !points.is_empty() && points.len() <= MOST_POINTS,
                "{width} px: {}",
                points.len()
            );
        }
        assert_eq!(
            curve(plot(692.0), 2..1707, BIN_HZ_48K, |_| -50.0).len(),
            231
        );
        assert!(curve(plot(0.0), 2..1707, BIN_HZ_48K, |_| 0.0).is_empty());
        assert!(curve(plot(692.0), 5..5, BIN_HZ_48K, |_| 0.0).is_empty());
    }

    // A column reads the highest of its bins: bin 1000 (11 718.75 Hz, 638.45 px in, column 212
    // of 3 px) at −10 dB among bins at −80 lifts that column's point alone, at its middle.
    #[test]
    fn a_column_reads_the_highest_of_its_bins() {
        let plot = plot(692.0);
        let points = curve(plot, 2..1707, BIN_HZ_48K, |bin| {
            if bin == 1000 {
                -10.0
            } else {
                -80.0
            }
        });
        let lifted: Vec<Point> = points
            .iter()
            .copied()
            .filter(|point| point.y < level_y(-80.0, plot))
            .collect();
        assert_eq!(lifted, [Point::new(14.0 + 637.5, level_y(-10.0, plot))]);
    }

    // In the bass a column may hold no bin: it reads the bin nearest its middle. Bin 2 (23.4 Hz)
    // lies 15.9 px in, column 5; bin 3 (35.2 Hz) 56.5 px, column 18; bin 4 (46.9 Hz) 85.3 px,
    // column 28. Halfway from 2 to 3 is 36.2 px and from 3 to 4 70.9 px, so columns 0 to 11
    // (middles 1.5 to 34.5) read bin 2, 12 to 23 (37.5 to 70.5) bin 3, and 24 on bin 4: steps.
    #[test]
    fn a_column_with_no_bin_reads_the_nearest() {
        let plot = plot(692.0);
        let points = curve(plot, 2..1707, BIN_HZ_48K, |bin| match bin {
            2 => -30.0,
            3 => -50.0,
            _ => -80.0,
        });
        let levels: Vec<f32> = points[..25].iter().map(|point| point.y).collect();
        let (bin_2, bin_3, rest) = (
            level_y(-30.0, plot),
            level_y(-50.0, plot),
            level_y(-80.0, plot),
        );
        assert_eq!(levels[..12], [bin_2; 12]);
        assert_eq!(levels[12..24], [bin_3; 12]);
        assert_eq!(levels[24], rest);
    }

    // At 22.05 kHz the bins stop at 2047 (11 019.6 Hz), under half the rate: the curve ends
    // there, its last point at that bin's column's middle (631.5 px in, short of the bin's
    // 632.29), nothing drawn past half the rate (632.34 px); and every point lies in the plot.
    #[test]
    fn the_curve_ends_where_the_bins_do() {
        let plot = plot(692.0);
        let points = curve(plot, 4..2048, 22_050.0 / 4096.0, |_| 3.0);
        assert_eq!(points.len(), 211);
        let half_rate = frequency_x(11_025.0, plot);
        assert!(points.iter().all(|point| point.x <= half_rate));
        assert_eq!(points.last().map(|point| point.x), Some(14.0 + 631.5));
        assert!(points.iter().all(|point| plot.contains(*point)));
    }

    // The grid's words: the frequencies' clear of one another and inside the plot's width, the
    // levels' clear of one another down it, at the least size and the first.
    #[test]
    fn the_grids_words_keep_apart() {
        for window in [WINDOW_MIN, WINDOW_SIZE] {
            let plot = Layout::of(canvas_size(window)).plot;
            let spans: Vec<(f32, f32)> = GRID_HZ
                .iter()
                .map(|&(hz, words)| {
                    let half = text_width(words, size::DENSE) / 2.0;
                    let x = frequency_x(hz, plot);
                    (x - half, x + half)
                })
                .collect();
            for pair in spans.windows(2) {
                assert!(pair[1].0 - pair[0].1 >= 6.0, "{window:?}: {spans:?}");
            }
            assert!(spans
                .iter()
                .all(|&(from, to)| from >= plot.x && to <= plot.x + plot.width));
            let rows: Vec<f32> = GRID_DB.iter().map(|&db| level_y(db, plot)).collect();
            for pair in rows.windows(2) {
                assert!(
                    pair[1] - pair[0] >= size::DENSE + 6.0,
                    "{window:?}: {rows:?}"
                );
            }
            assert!(
                rows[0] - PLOT_WORDS_GAP - size::DENSE >= plot.y,
                "over the top line"
            );
        }
        assert_eq!(level_words(-20.0), "\u{2212}20 dB");
    }
}
