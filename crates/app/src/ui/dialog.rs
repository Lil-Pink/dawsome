//! The modal dialogs: unsaved changes, recovering an autosave, the import report, the export
//! settings and an export's report. Each one sits over the dimmed window and takes every click
//! while shown.

use std::path::PathBuf;
use std::sync::OnceLock;

use dawsome_engine::dsp::loudness::Summary;
use dawsome_media::{BitDepth, Dither};
use iced::alignment::Horizontal;
use iced::widget::{
    button, column, container, mouse_area, opaque, pick_list, row, rule, scrollable, slider, space,
    text, text_input, Id,
};
use iced::{Center, Element, Fill, Padding, Point};

use crate::app::{
    Choice, ExportKind, ExportMessage, FileMessage, MediaMessage, Message, PatternMessage,
    PlayMode, RecordMessage, SignatureMessage, TakeKind,
};
use crate::keys::{Action, Keys};
use crate::play_to::RecordSource;
use crate::ui::fonts::size;
use crate::ui::hint::{hover_area, EditRow, FileRow, Hover, MenuRow, RecordRow};
use crate::ui::layout::TOOLBAR_HEIGHT;
use crate::ui::meters_layout::{invalid_samples_line, on_target, Readout, Target};
use crate::ui::panels::Panel;
use crate::ui::roll::QuantizeForm;
use crate::ui::style;
use crate::ui::text_fit::widest;

/// The width every dialog box takes.
const DIALOG_WIDTH: f32 = 460.0;

/// How tall the import report's list grows before it scrolls.
const REPORT_HEIGHT: f32 = 300.0;

fn file(message: FileMessage) -> Message {
    Message::File(message)
}

fn action<'a>(label: &'a str, message: Option<Message>) -> Element<'a, Message> {
    button(text(label).size(size::BODY))
        .padding([6, 14])
        .style(style::tool_button(false))
        .on_press_maybe(message)
        .into()
}

/// A row of buttons on the right.
fn actions<'a>(buttons: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    row![space().width(Fill)]
        .extend(buttons)
        .spacing(8)
        .align_y(Center)
        .into()
}

/// `content` in a dialog box over the dimmed window.
pub fn overlay<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    opaque(container(boxed(content)).center(Fill).style(style::scrim))
}

/// A helper window (Quantize, Chord, Arpeggiate) in a dialog's box, over the piano roll this
/// stands in: at the roll's right under its strip, else centred ([`crate::ui::beside_roll`]).
/// Clicks stop at it everywhere in its window. Its content scrolls, under the File menu's thin
/// bar, in a window shorter than it: the roll's own window at its least is 224 px, and there the
/// rows were squeezed to nothing, Apply and Close out of reach.
pub fn beside_roll<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    let content = scrollable(content)
        .width(Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ));
    crate::ui::beside_roll::view(boxed(content.into()))
}

/// A dialog's box: its width, margin and face.
fn boxed<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .width(DIALOG_WIDTH)
        .padding(18)
        .style(style::dialog)
        .into()
}

/// "Save changes to <name>?" with Save, Don't Save and Cancel.
pub fn unsaved(name: &str) -> Element<'_, Message> {
    let choice = |label, choice| action(label, Some(file(FileMessage::Unsaved(choice))));
    column![
        text(format!("Save changes to {name}?")).size(size::TITLE),
        text("Changes not saved are lost.")
            .size(size::LABEL)
            .color(style::palette().text_secondary),
        actions(vec![
            choice("Save", Choice::Save),
            choice("Don't Save", Choice::DontSave),
            choice("Cancel", Choice::Cancel),
        ]),
    ]
    .spacing(14)
    .into()
}

/// "Recover unsaved changes from <age>?" with Open autosave, and Open saved file (or Discard,
/// when the document has no file).
pub fn recover(age: &str, has_file: bool) -> Element<'_, Message> {
    let other = if has_file {
        "Open saved file"
    } else {
        "Discard"
    };
    column![
        text(format!("Recover unsaved changes from {age}?")).size(size::TITLE),
        actions(vec![
            action("Open autosave", Some(file(FileMessage::Recover(true)))),
            action(other, Some(file(FileMessage::Recover(false)))),
        ]),
    ]
    .spacing(14)
    .into()
}

/// The import report: its summary line, then each heading with its lines.
pub fn report<'a>(
    summary: &'a str,
    groups: &'a [(&'static str, Vec<String>)],
) -> Element<'a, Message> {
    let groups = groups.iter().map(|(title, lines)| {
        let lines = lines
            .iter()
            .map(|line| text(line.as_str()).size(size::LABEL).into());
        column![
            text(*title).size(size::BODY).color(style::accent()),
            column(lines).spacing(2)
        ]
        .spacing(4)
        .into()
    });
    column![
        text(summary).size(size::TITLE),
        scrollable(column(groups).spacing(12).padding(Padding::ZERO.right(12)))
            .height(REPORT_HEIGHT),
        actions(vec![action("OK", Some(file(FileMessage::CloseReport)))]),
    ]
    .spacing(14)
    .into()
}

/// A finished WAV or MP3 export's report: the file it wrote, what was measured as it rendered
/// (the master's frames before the file rounded or encoded them, as `dawsome render --report`
/// measures), the Meters window's target, and the plugins that failed on the way.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportReport {
    /// The file's name.
    pub file: String,
    pub loudness: Summary,
    pub target: Target,
    /// The file is an MP3: its readings are of what the encoder was given.
    pub mp3: bool,
    /// The plugins that failed, each once.
    pub failures: Vec<String>,
}

/// An MP3 report's small print. Why: the encoder changes the samples a little, and a reader
/// comparing with a meter on the decoded file should know which was measured.
pub const MEASURED_BEFORE_MP3: &str = "Measured before MP3 encoding";

impl ExportReport {
    /// Its heading: "Exported song.wav".
    pub fn title(&self) -> String {
        format!("Exported {}", self.file)
    }

    /// Each reading's words and its value as the Meters window shows it (one decimal, the
    /// mixer's minus sign) with its unit, or "—" alone where there is none (silence, a song
    /// shorter than the measure's window).
    pub fn readings(&self) -> [(&'static str, String); 4] {
        let summary = &self.loudness;
        [
            ("Integrated", Readout::Integrated, summary.integrated_lufs),
            ("Loudness range", Readout::Range, summary.loudness_range_lu),
            ("True peak", Readout::TruePeak, summary.true_peak_dbtp),
            ("Sample peak", Readout::SamplePeak, summary.sample_peak_dbfs),
        ]
        .map(|(words, readout, value)| match value {
            Some(_) => (words, format!("{} {}", readout.text(value), readout.unit())),
            None => (words, readout.text(None)),
        })
    }

    /// The target beside the integrated loudness: "target −14".
    pub fn target_words(&self) -> String {
        format!("target {}", self.target.label())
    }

    /// Whether the integrated loudness reads within 1 LU of the target, as shown: the Meters
    /// window's rule, so both colour it alike.
    pub fn on_target(&self) -> bool {
        on_target(self.loudness.integrated_lufs, self.target)
    }

    /// The warning while samples that were not numbers were measured (as silence).
    pub fn warning(&self) -> Option<String> {
        invalid_samples_line(self.loudness.non_finite_samples)
    }
}

/// An export's report: its heading, the four readings (the integrated loudness in the meters'
/// green within 1 LU of the target, the target beside it), a warning while samples were not
/// numbers, an MP3's small print, the plugins that failed, and OK.
pub fn exported(report: &ExportReport) -> Element<'_, Message> {
    let secondary = style::palette().text_secondary;
    let readings = report
        .readings()
        .into_iter()
        .enumerate()
        .map(|(at, (words, value))| {
            let value = text(value).size(size::BODY);
            let value: Element<'_, Message> = match at {
                0 => {
                    let value = if report.on_target() {
                        value.color(style::METER_GREEN)
                    } else {
                        value
                    };
                    row![
                        value,
                        text(report.target_words())
                            .size(size::LABEL)
                            .color(secondary)
                    ]
                    .spacing(12)
                    .align_y(Center)
                    .into()
                }
                _ => value.into(),
            };
            field(words, value)
        });
    let mut readings = column(readings).spacing(4);
    if let Some(warning) = report.warning() {
        readings = readings.push(text(warning).size(size::LABEL).color(style::WARNING));
    }
    if report.mp3 {
        readings = readings.push(text(MEASURED_BEFORE_MP3).size(size::LABEL).color(secondary));
    }
    let mut content = column![text(report.title()).size(size::TITLE), readings].spacing(14);
    if !report.failures.is_empty() {
        let lines = report
            .failures
            .iter()
            .map(|line| text(line.as_str()).size(size::LABEL).into());
        content = content.push(
            column![
                text("Plugins that failed")
                    .size(size::BODY)
                    .color(style::accent()),
                column(lines).spacing(2)
            ]
            .spacing(4),
        );
    }
    content
        .push(actions(vec![action(
            "OK",
            Some(file(FileMessage::CloseReport)),
        )]))
        .into()
}

/// What the export dialog shows.
pub struct ExportForm<'a> {
    pub mp3: bool,
    /// Exporting stems: the playlist's tracks, a file each besides the master's. The song
    /// plays, its whole bars, so neither what plays nor the bars are chosen.
    pub stems: Option<usize>,
    pub bars: &'a str,
    pub depth: BitDepth,
    /// Whether a 16-bit file is dithered (WAV and stems).
    pub dither: Dither,
    pub rate: u32,
    /// What plays: the pattern on screen or the song.
    pub plays: PlayMode,
    /// The pattern on screen's name, when there is one.
    pub pattern: Option<&'a str>,
    /// While exporting: the share done.
    pub progress: Option<f32>,
    pub error: Option<&'a str>,
}

/// The width of a dialog row's label.
const FIELD_LABEL_WIDTH: f32 = 110.0;

fn field<'a>(label: &'a str, value: Element<'a, Message>) -> Element<'a, Message> {
    row![text(label).size(size::BODY).width(FIELD_LABEL_WIDTH), value]
        .spacing(8)
        .align_y(Center)
        .into()
}

/// What plays: "Pattern" (lit when chosen, and off without a pattern on screen) and "Song",
/// then the chosen pattern's name, dim.
fn plays<'a>(form: &ExportForm<'a>, running: bool) -> Element<'a, Message> {
    let send = |message| file(FileMessage::ExportForm(message));
    let choice = |label, plays: PlayMode, offered: bool| {
        button(text(label).size(size::LABEL))
            .padding([5, 8])
            .style(style::tool_button(plays == form.plays))
            .on_press_maybe((offered && !running).then_some(send(ExportMessage::Plays(plays))))
    };
    let mut choices = row![
        choice("Pattern", PlayMode::Pattern, form.pattern.is_some()),
        choice("Song", PlayMode::Song, true),
    ]
    .spacing(2)
    .align_y(Center);
    if let (PlayMode::Pattern, Some(name)) = (form.plays, form.pattern) {
        choices = choices.push(space().width(6));
        choices = choices.push(
            text(name)
                .size(size::LABEL)
                .color(style::palette().text_secondary),
        );
    }
    choices.into()
}

/// Dither: "TPDF" (lit when on) and "Off", offered at 16 bits, the only depth dithered; at
/// another the choices rest and say so.
fn dither<'a>(form: &ExportForm<'a>, running: bool) -> Element<'a, Message> {
    let send = |message| file(FileMessage::ExportForm(message));
    let sixteen = form.depth == BitDepth::Int16;
    let choice = |label, dither: Dither| {
        button(text(label).size(size::LABEL))
            .padding([5, 8])
            .style(style::tool_button(sixteen && dither == form.dither))
            .on_press_maybe((sixteen && !running).then_some(send(ExportMessage::Dither(dither))))
    };
    let mut choices = row![choice("TPDF", Dither::Tpdf), choice("Off", Dither::Off)]
        .spacing(2)
        .align_y(Center);
    if !sixteen {
        choices = choices.push(space().width(6));
        choices = choices.push(
            text("16-bit only")
                .size(size::LABEL)
                .color(style::palette().text_secondary),
        );
    }
    choices.into()
}

/// What plays, the bars, the rate, the bit depth and dither (WAV); Export… and Cancel, or the
/// progress.
pub fn export<'a>(form: ExportForm<'a>) -> Element<'a, Message> {
    let send = |message| file(FileMessage::ExportForm(message));
    let title = match (form.stems, form.mp3) {
        (Some(_), _) => "Export stems",
        (None, true) => "Export MP3",
        (None, false) => "Export WAV",
    };
    let running = form.progress.is_some();
    let bars = text_input("1", form.bars)
        .size(size::BODY)
        .width(80)
        .on_input_maybe((!running).then_some(move |value| send(ExportMessage::Bars(value))));
    let format: Element<'a, Message> = if form.mp3 {
        text("320 kbps stereo").size(size::BODY).into()
    } else {
        let depths = BitDepth::ALL.into_iter().map(|depth| {
            button(text(depth.label()).size(size::LABEL))
                .padding([5, 8])
                .style(style::tool_button(depth == form.depth))
                .on_press_maybe((!running).then_some(send(ExportMessage::Depth(depth))))
                .into()
        });
        row(depths).spacing(2).into()
    };
    let mut content = column![text(title).size(size::TITLE)].spacing(10);
    content = match form.stems {
        Some(tracks) => {
            let plural = if tracks == 1 { "" } else { "s" };
            let files = format!("{tracks} track{plural} and the master, a WAV file each");
            content
                .push(field("Files", text(files).size(size::BODY).into()))
                .push(field(
                    "Length",
                    text(format!("the song, {} bars", form.bars))
                        .size(size::BODY)
                        .into(),
                ))
        }
        None => content
            .push(field("Plays", plays(&form, running)))
            .push(field("Bars", bars.into())),
    };
    content = content
        .push(field(
            "Sample rate",
            text(format!("{} Hz", form.rate)).size(size::BODY).into(),
        ))
        .push(field(if form.mp3 { "Format" } else { "Bit depth" }, format));
    if !form.mp3 {
        content = content.push(field("Dither", dither(&form, running)));
    }
    if let Some(error) = form.error {
        content = content.push(text(error).size(size::LABEL).color(style::WARNING));
    }
    let buttons = match form.progress {
        Some(done) => row![
            text(format!("Exporting… {:.0}%", done * 100.0)).size(size::BODY),
            space().width(Fill),
            action("Cancel", Some(send(ExportMessage::Cancel))),
        ]
        .align_y(Center)
        .into(),
        None => actions(vec![
            action("Export…", Some(send(ExportMessage::Start))),
            action("Cancel", Some(send(ExportMessage::Cancel))),
        ]),
    };
    content.push(buttons).into()
}

/// The Quantize dialog: the grid (the snap or a note value), the strength, the swing (with a
/// Triplet button, lit at 66.7 %), whether the ends move too, how many notes its preview
/// merges (in the warning color when any do), Quantize and Cancel. Each control says what it
/// is in the hint bar.
/// The Strength readout's words for `strength` percent.
fn strength_words(strength: u8) -> String {
    format!("{strength} %")
}

/// The room the Strength readout keeps: its widest value's (0 to 100 % in fives), so the row
/// stays put as the slider moves (the type scale's digits are proportional).
fn strength_width() -> f32 {
    static WIDTH: OnceLock<f32> = OnceLock::new();
    *WIDTH.get_or_init(|| widest((0..=100).step_by(5).map(strength_words), size::BODY))
}

pub fn quantize<'a>(
    form: &QuantizeForm,
    merges: Option<crate::ui::roll::QuantizeMerges>,
) -> Element<'a, Message> {
    use dawsome_engine::time::{SWING_RANGE, TRIPLET_SWING};

    use crate::ui::hint::QuantizePart;
    use crate::ui::rack::swing_text;
    use crate::ui::roll::{QuantizeGrid, QuantizeMessage};
    let send = Message::Quantize;
    let grid = pick_list(QuantizeGrid::ALL, Some(form.grid), move |grid| {
        send(QuantizeMessage::Grid(grid))
    })
    .text_size(size::BODY)
    .padding([4, 8]);
    let strength = row![
        slider(0..=100u8, form.strength, move |value| send(
            QuantizeMessage::Strength(value)
        ))
        .step(5u8)
        .width(200),
        container(text(strength_words(form.strength)).size(size::BODY))
            .width(strength_width())
            .align_x(Horizontal::Right),
    ]
    .spacing(10)
    .align_y(Center);
    // The readout has a width of its own, so the Triplet button stays put as the digits change.
    let swing = row![
        slider(SWING_RANGE, form.swing_tenths, move |value| send(
            QuantizeMessage::Swing(value)
        ))
        .step(1u16)
        .width(200),
        text(swing_text(form.swing_tenths))
            .size(size::BODY)
            .width(44)
            .align_x(Horizontal::Right),
        button(text("Triplet").size(size::LABEL))
            .padding([5, 8])
            .style(style::tool_button(form.swing_tenths == TRIPLET_SWING))
            .on_press(send(QuantizeMessage::Swing(TRIPLET_SWING))),
    ]
    .spacing(10)
    .align_y(Center);
    let choice = |label: &'a str, lit: bool, ends: bool| {
        button(text(label).size(size::LABEL))
            .padding([5, 8])
            .style(style::tool_button(lit))
            .on_press(send(QuantizeMessage::Ends(ends)))
    };
    let moves = row![
        choice("Starts", !form.ends, false),
        choice("Starts + ends", form.ends, true),
    ]
    .spacing(2);
    let merges = merges.map(|merges| {
        let color = if merges.merged == 0 {
            style::palette().text_secondary
        } else {
            style::WARNING
        };
        text(merges.to_string()).size(size::LABEL).color(color)
    });
    column![
        text("Quantize").size(size::TITLE),
        field(
            "Grid",
            hover_area(grid, Hover::Quantize(QuantizePart::Grid))
        ),
        field(
            "Strength",
            hover_area(strength, Hover::Quantize(QuantizePart::Strength))
        ),
        field(
            "Swing",
            hover_area(swing, Hover::Quantize(QuantizePart::Swing))
        ),
        field(
            "Moves",
            hover_area(moves, Hover::Quantize(QuantizePart::Ends))
        ),
    ]
    .push(merges)
    .push(actions(vec![
        hover_area(
            action("Quantize", Some(send(QuantizeMessage::Apply))),
            Hover::Quantize(QuantizePart::Apply),
        ),
        action("Cancel", Some(send(QuantizeMessage::Cancel))),
    ]))
    .spacing(10)
    .into()
}

/// The Chord window: in the key or a shape, the stack's or the shape's list, the inversion (0
/// to the chord's notes less 1), close or open voicing, the line its preview gives, Apply and
/// Close. Without a key or scale to stack in (`keyed` false) In key is dim and the shapes show.
pub fn chord<'a>(
    form: &crate::ui::roll::ChordForm,
    keyed: bool,
    line: Option<crate::ui::roll::ChordLine>,
) -> Element<'a, Message> {
    use dawsome_engine::notes::{Shape, Stack};

    use crate::ui::hint::ChordPart;
    use crate::ui::roll::ChordMessage;
    let send = Message::Chord;
    let in_key = form.in_key && keyed;
    let choice = |label: &'a str, lit: bool, message: Option<ChordMessage>| {
        button(text(label).size(size::LABEL))
            .padding([5, 8])
            .style(style::tool_button(lit))
            .on_press_maybe(message.map(send))
    };
    let kind = row![
        choice("In key", in_key, keyed.then_some(ChordMessage::InKey(true))),
        choice("Shape", !in_key, Some(ChordMessage::InKey(false))),
    ]
    .spacing(2);
    let list: Element<'a, Message> = if in_key {
        pick_list(Stack::ALL, Some(form.stack), move |stack| {
            send(ChordMessage::Stack(stack))
        })
        .text_size(size::BODY)
        .padding([4, 8])
        .into()
    } else {
        pick_list(Shape::ALL, Some(form.shape), move |shape| {
            send(ChordMessage::Shape(shape))
        })
        .text_size(size::BODY)
        .padding([4, 8])
        .into()
    };
    let chord = form.chord(keyed);
    let inversions = (0..chord.kind.notes()).filter_map(|n| u8::try_from(n).ok());
    let inversion = row(inversions.map(|n| {
        choice(
            INVERSION_WORDS[usize::from(n).min(INVERSION_WORDS.len() - 1)],
            chord.inversion == n,
            Some(ChordMessage::Inversion(n)),
        )
        .into()
    }))
    .spacing(2);
    let voicing = row![
        choice("Close", !form.open, Some(ChordMessage::Voicing(false))),
        choice("Open", form.open, Some(ChordMessage::Voicing(true))),
    ]
    .spacing(2);
    let refused = line.is_some_and(|line| line.refused.is_some());
    let line = line.map(|line| {
        let color = if line.warns() {
            style::WARNING
        } else {
            style::palette().text_secondary
        };
        text(line.to_string()).size(size::LABEL).color(color)
    });
    column![
        text("Chord").size(size::TITLE),
        field("Type", hover_area(kind, Hover::Chord(ChordPart::Kind))),
        field(
            if in_key { "Stack" } else { "Shape" },
            hover_area(list, Hover::Chord(ChordPart::Chord))
        ),
        field(
            "Inversion",
            hover_area(inversion, Hover::Chord(ChordPart::Inversion))
        ),
        field(
            "Voicing",
            hover_area(voicing, Hover::Chord(ChordPart::Voicing))
        ),
    ]
    .push(line)
    .push(actions(vec![
        hover_area(
            action("Apply", (!refused).then_some(send(ChordMessage::Apply))),
            Hover::Chord(ChordPart::Apply),
        ),
        action("Close", Some(send(ChordMessage::Close))),
    ]))
    .spacing(10)
    .into()
}

/// The Arpeggiate window: the pattern (with Reroll while it is Random), the rate's note values,
/// the gate's slider and readout, the octaves (dim for the Chord pattern, which they do not
/// change), the line its preview gives, Apply and Close.
pub fn arpeggiate<'a>(
    form: &dawsome_engine::notes::Arpeggio,
    line: Option<crate::ui::roll::ArpLine>,
) -> Element<'a, Message> {
    use dawsome_engine::notes::{ArpPattern, ArpRate, GATE_RANGE, OCTAVE_RANGE};

    use crate::ui::hint::ArpPart;
    use crate::ui::roll::ArpMessage;
    let send = Message::Arpeggiate;
    let choice = |label: &'a str, lit: bool, message: Option<ArpMessage>| {
        button(text(label).size(size::LABEL))
            .padding([5, 8])
            .style(style::tool_button(lit))
            .on_press_maybe(message.map(send))
    };
    let random = form.pattern == ArpPattern::Random;
    let pattern = row![
        pick_list(ArpPattern::ALL, Some(form.pattern), move |pattern| {
            send(ArpMessage::Pattern(pattern))
        })
        .text_size(size::BODY)
        .padding([4, 8])
    ]
    .push(random.then(|| {
        hover_area(
            choice("Reroll", false, Some(ArpMessage::Reroll)),
            Hover::Arpeggiate(ArpPart::Reroll),
        )
    }))
    .spacing(8)
    .align_y(Center);
    let rate = row(ArpRate::ALL
        .map(|rate| choice(rate.name(), form.rate == rate, Some(ArpMessage::Rate(rate))).into()))
    .spacing(2);
    let gate = row![
        slider(GATE_RANGE, form.gate, move |value| send(ArpMessage::Gate(
            value
        )))
        .step(1u8)
        .width(200),
        container(text(strength_words(form.gate)).size(size::BODY))
            .width(strength_width())
            .align_x(Horizontal::Right),
    ]
    .spacing(10)
    .align_y(Center);
    let climbs = form.pattern != ArpPattern::Chord;
    let octaves = row(OCTAVE_RANGE.map(|n| {
        choice(
            OCTAVE_WORDS[usize::from(n - 1).min(OCTAVE_WORDS.len() - 1)],
            form.octaves == n,
            climbs.then_some(ArpMessage::Octaves(n)),
        )
        .into()
    }))
    .spacing(2);
    let refused = line.is_some_and(|line| line.refused.is_some());
    let line = line.map(|line| {
        let color = if line.warns() {
            style::WARNING
        } else {
            style::palette().text_secondary
        };
        // Never wider than the gate's row (`arp_short_notice_fits_the_gate_row`), so it neither
        // widens the window nor is cut at its least size.
        let short = line.short_words().map(|words| {
            text(words)
                .size(size::LABEL)
                .color(style::palette().text_secondary)
        });
        column![text(line.to_string()).size(size::LABEL).color(color)]
            .push(short)
            .spacing(2)
    });
    column![
        text("Arpeggiate").size(size::TITLE),
        field(
            "Pattern",
            hover_area(pattern, Hover::Arpeggiate(ArpPart::Pattern))
        ),
        field("Rate", hover_area(rate, Hover::Arpeggiate(ArpPart::Rate))),
        field("Gate", hover_area(gate, Hover::Arpeggiate(ArpPart::Gate))),
        field(
            "Octaves",
            hover_area(octaves, Hover::Arpeggiate(ArpPart::Octaves))
        ),
    ]
    .push(line)
    .push(actions(vec![
        hover_area(
            action("Apply", (!refused).then_some(send(ArpMessage::Apply))),
            Hover::Arpeggiate(ArpPart::Apply),
        ),
        action("Close", Some(send(ArpMessage::Close))),
    ]))
    .spacing(10)
    .into()
}

/// The Strum window: the direction's three buttons, the delay's slider with its ticks and `ms`
/// (its milliseconds at the song's tempo), the curve's slider with its value and Reset (lit at
/// 0, which it sets), Keep ends (lit while on), the line its preview gives, Apply and Close.
pub fn strum<'a>(
    form: &dawsome_engine::notes::Strum,
    ms: u64,
    line: Option<crate::ui::roll::StrumLine>,
) -> Element<'a, Message> {
    use dawsome_engine::notes::{StrumDirection, CURVE_RANGE, DELAY_RANGE};

    use crate::ui::hint::StrumPart;
    use crate::ui::roll::StrumMessage;
    let send = Message::Strum;
    let choice = |label: &'a str, lit: bool, message: StrumMessage| {
        button(text(label).size(size::LABEL))
            .padding([5, 8])
            .style(style::tool_button(lit))
            .on_press(send(message))
    };
    let direction = row(StrumDirection::ALL.map(|direction| {
        choice(
            direction.name(),
            form.direction == direction,
            StrumMessage::Direction(direction),
        )
        .into()
    }))
    .spacing(2);
    let delay = row![
        slider(DELAY_RANGE, form.delay, move |value| send(
            StrumMessage::Delay(value)
        ))
        .step(1u8)
        .width(160),
        container(text(delay_words(form.delay, ms)).size(size::BODY))
            .width(delay_width())
            .align_x(Horizontal::Right),
    ]
    .spacing(10)
    .align_y(Center);
    let curve = row![
        // A slider of i16: iced's takes a type a u8 converts into, which i8 is not.
        slider(
            i16::from(*CURVE_RANGE.start())..=i16::from(*CURVE_RANGE.end()),
            i16::from(form.curve),
            move |value| send(StrumMessage::Curve(i8::try_from(value).unwrap_or(0)))
        )
        .step(1i16)
        .width(160),
        text(curve_words(form.curve))
            .size(size::BODY)
            .width(curve_width())
            .align_x(Horizontal::Right),
        choice("Reset", form.curve == 0, StrumMessage::Curve(0)),
    ]
    .spacing(10)
    .align_y(Center);
    let ends = choice(
        "Keep ends",
        form.keep_ends,
        StrumMessage::KeepEnds(!form.keep_ends),
    );
    let refused = line.is_some_and(|line| line.refused.is_some());
    let line = line.map(|line| {
        let color = if line.warns() {
            style::WARNING
        } else {
            style::palette().text_secondary
        };
        text(strum_line_words(line)).size(size::LABEL).color(color)
    });
    column![
        text("Strum").size(size::TITLE),
        field(
            "Direction",
            hover_area(direction, Hover::Strum(StrumPart::Direction))
        ),
        field("Delay", hover_area(delay, Hover::Strum(StrumPart::Delay))),
        field("Curve", hover_area(curve, Hover::Strum(StrumPart::Curve))),
        field("Ends", hover_area(ends, Hover::Strum(StrumPart::KeepEnds))),
    ]
    .push(line)
    .push(actions(vec![
        hover_area(
            action("Apply", (!refused).then_some(send(StrumMessage::Apply))),
            Hover::Strum(StrumPart::Apply),
        ),
        action("Close", Some(send(StrumMessage::Close))),
    ]))
    .spacing(10)
    .into()
}

/// The Strum window's line as it shows: cut with an ellipsis to the delay's row (its label,
/// slider and readout), so its counts never widen the window.
pub(crate) fn strum_line_words(line: crate::ui::roll::StrumLine) -> String {
    let room = FIELD_LABEL_WIDTH + 8.0 + 160.0 + 10.0 + delay_width();
    crate::ui::text_fit::fit_width(&line.to_string(), room, size::LABEL)
        .map(std::borrow::Cow::into_owned)
        .unwrap_or_default()
}

/// The Strum window's delay readout: "4 ticks · 21 ms" ("1 tick" alone in the singular).
pub fn delay_words(delay: u8, ms: u64) -> String {
    let ticks = if delay == 1 { "tick" } else { "ticks" };
    format!("{delay} {ticks} \u{b7} {ms} ms")
}

/// The room the delay readout keeps: its widest at any tempo the song takes (48 ticks, four
/// digits of milliseconds), so the row stays put as the slider moves.
fn delay_width() -> f32 {
    static WIDTH: OnceLock<f32> = OnceLock::new();
    *WIDTH.get_or_init(|| widest([delay_words(48, 8888)], size::BODY))
}

/// The Strum window's curve readout: its value, signed ("+50", "\u{2212}50", "0").
fn curve_words(curve: i8) -> String {
    match curve {
        0 => "0".to_owned(),
        c if c > 0 => format!("+{c}"),
        c => format!("\u{2212}{}", c.unsigned_abs()),
    }
}

fn curve_width() -> f32 {
    static WIDTH: OnceLock<f32> = OnceLock::new();
    *WIDTH.get_or_init(|| widest((-100..=100i8).map(curve_words), size::BODY))
}

/// The Arpeggiate window's octave buttons' words.
const OCTAVE_WORDS: [&str; 4] = ["1", "2", "3", "4"];

/// The Chord window's inversion buttons' words: the root lowest, then each inversion.
const INVERSION_WORDS: [&str; 4] = ["Root", "1st", "2nd", "3rd"];

/// What the File menu lists.
pub struct FileMenu<'k> {
    /// Recent documents, newest first, and whether each still exists.
    pub recent: Vec<(PathBuf, bool)>,
    /// Why MP3 export is not offered, if it is not.
    pub mp3_unavailable: Option<&'static str>,
    /// The shortcuts, whose keys the rows name.
    pub keys: &'k Keys,
    /// The window's height: a menu taller than the room under the toolbar scrolls.
    pub window_height: f32,
    /// How far the menu's right edge lies from the window's: under the File button's
    /// ([`crate::ui::toolbar::Spread::file_menu_right`]; Edit and Help stand right of File).
    pub right: f32,
}

/// The room under the toolbar a menu dropping from it has in a window `height` tall, a margin
/// clear of the window's foot.
fn room_under_toolbar(height: f32) -> f32 {
    (height - (TOOLBAR_HEIGHT - 6.0) - MENU_MARGIN).max(0.0)
}

/// The room a menu leaves under it at the window's foot.
const MENU_MARGIN: f32 = 8.0;

fn entry<'a>(
    label: String,
    keys: impl text::IntoFragment<'a>,
    message: Option<Message>,
    dimmed: bool,
) -> Element<'a, Message> {
    button(
        row![
            text(label).size(size::BODY),
            space().width(Fill),
            text(keys)
                .size(size::LABEL)
                .color(style::palette().text_secondary)
        ]
        .spacing(16),
    )
    .width(Fill)
    .padding([5, 10])
    .style(style::menu_item(dimmed))
    .on_press_maybe(message)
    .into()
}

/// `entry` as row `row` of a menu, saying when the cursor comes onto it and leaves, for the hint
/// bar.
fn menu_entry<'a>(
    row: MenuRow,
    label: String,
    keys: impl text::IntoFragment<'a>,
    message: Option<Message>,
    dimmed: bool,
) -> Element<'a, Message> {
    hover_area(entry(label, keys, message, dimmed), Hover::Menu(row))
}

/// The File menu under the toolbar's File button, over a backdrop that closes it when clicked:
/// its rows in [`FileRow::ALL`]'s order, the recent files where `Recent` stands, a rule before
/// the recent files, Save and the exports.
pub fn file_menu<'a>(menu: FileMenu) -> Element<'a, Message> {
    let key = |action| menu.keys.first(action);
    let mp3 = menu
        .mp3_unavailable
        .is_none()
        .then_some(file(FileMessage::Export(ExportKind::Mp3)));
    let mut list = column![].spacing(2);
    for row in FileRow::ALL {
        let fixed = |label: &str, keys: String, message: Message| {
            menu_entry(
                MenuRow::File(row),
                label.to_owned(),
                keys,
                Some(message),
                false,
            )
        };
        let shown = match row {
            FileRow::New => fixed("New", key(Action::New), file(FileMessage::New)),
            FileRow::NewEmpty => fixed(
                "New empty project",
                String::new(),
                file(FileMessage::NewEmpty),
            ),
            FileRow::Open => fixed("Open\u{2026}", key(Action::Open), file(FileMessage::Open)),
            FileRow::OpenDemo => fixed("Open demo", String::new(), file(FileMessage::OpenDemo)),
            FileRow::ImportAudio => fixed(
                "Import audio\u{2026}",
                String::new(),
                Message::Media(MediaMessage::ImportAudio),
            ),
            FileRow::ImportMidi => fixed(
                "Import MIDI\u{2026}",
                String::new(),
                file(FileMessage::ImportMidi),
            ),
            FileRow::Recent => {
                list = list.push(rule::horizontal(1)).push(
                    text("Open recent")
                        .size(size::LABEL)
                        .color(style::palette().text_secondary),
                );
                if menu.recent.is_empty() {
                    list = list.push(entry("No recent files".into(), "", None, true));
                }
                for (path, exists) in &menu.recent {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    let open = file(FileMessage::OpenRecent(path.clone()));
                    list = list.push(menu_entry(
                        MenuRow::File(row),
                        name,
                        "",
                        Some(open),
                        !*exists,
                    ));
                }
                continue;
            }
            FileRow::Save => {
                list = list.push(rule::horizontal(1));
                fixed("Save", key(Action::Save), file(FileMessage::Save))
            }
            FileRow::SaveAs => fixed(
                "Save As\u{2026}",
                key(Action::SaveAs),
                file(FileMessage::SaveAs),
            ),
            FileRow::ExportWav => {
                list = list.push(rule::horizontal(1));
                fixed(
                    "Export WAV\u{2026}",
                    String::new(),
                    file(FileMessage::Export(ExportKind::Wav)),
                )
            }
            FileRow::ExportMp3 => menu_entry(
                MenuRow::File(row),
                "Export MP3\u{2026}".into(),
                menu.mp3_unavailable.unwrap_or(""),
                mp3.clone(),
                false,
            ),
            FileRow::ExportMidi => fixed(
                "Export pattern as MIDI\u{2026}",
                String::new(),
                file(FileMessage::ExportMidi),
            ),
            FileRow::ExportSongMidi => fixed(
                "Export song as MIDI\u{2026}",
                String::new(),
                file(FileMessage::ExportSongMidi),
            ),
            FileRow::ExportStems => fixed(
                "Export stems\u{2026}",
                String::new(),
                file(FileMessage::Export(ExportKind::Stems)),
            ),
            FileRow::ExportDawproject => fixed(
                "Export DAWproject\u{2026}",
                String::new(),
                file(FileMessage::ExportDawproject),
            ),
        };
        list = list.push(shown);
    }
    // Ten recent files make it taller than a small window: then it scrolls inside the room
    // under the toolbar, rather than running past the window's foot.
    let list = scrollable(list).direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(4).scroller_width(4),
    ));
    let panel = container(list)
        .width(300)
        .max_height(room_under_toolbar(menu.window_height))
        .padding(6)
        .style(style::dialog);
    let placed = container(panel)
        .width(Fill)
        .height(Fill)
        .align_x(Horizontal::Right)
        .padding(Padding::ZERO.top(TOOLBAR_HEIGHT - 6.0).right(menu.right));
    iced::widget::stack![
        mouse_area(container(space()).width(Fill).height(Fill))
            .on_press(file(FileMessage::CloseMenu)),
        placed,
    ]
    .into()
}

/// What the Edit menu offers.
pub struct EditMenu<'k> {
    /// Undo's entry, "Undo Delete channel" (or "Undo" for a step without a name), while there
    /// is a step to undo; none when there is not.
    pub undo: Option<String>,
    /// Redo's entry, as Undo's.
    pub redo: Option<String>,
    /// Something is selected in the panel with the keys, so Delete and Duplicate act.
    pub selected: bool,
    /// Clips are selected on the playlist shown, so Split acts.
    pub split: bool,
    /// Clips are selected on the playlist shown, so Chop at the snap and Split at markers may
    /// act.
    pub chop: bool,
    /// Two clips are selected on the playlist shown, so Crossfade may act.
    pub crossfade: bool,
    /// Clips are selected on the playlist shown, so Quantize audio may act.
    pub quantize: bool,
    /// The piano roll shows a channel's notes, so Select all notes acts.
    pub notes: bool,
    /// The shortcuts, whose keys the rows name.
    pub keys: &'k Keys,
    /// How far the menu's right edge lies from the window's: under the Edit button's
    /// ([`crate::ui::toolbar::Spread::edit_menu_right`]).
    pub right: f32,
}

/// The Edit menu under the toolbar's Edit button, over a backdrop that closes it when clicked:
/// Undo and Redo naming their steps, Delete, Duplicate, Split, Crossfade, Quantize audio and Select all notes, each with its key
/// and dim when it would do nothing, then Settings, so the window is found from a menu too.
pub fn edit_menu<'a>(menu: EditMenu) -> Element<'a, Message> {
    let mut list = column![].spacing(2);
    for row in EditRow::ALL {
        let key = |action| menu.keys.first(action);
        let (label, keys, message, acts) = match row {
            EditRow::Undo => (
                menu.undo.clone().unwrap_or_else(|| "Undo".to_owned()),
                key(Action::Undo),
                Message::Undo,
                menu.undo.is_some(),
            ),
            EditRow::Redo => (
                menu.redo.clone().unwrap_or_else(|| "Redo".to_owned()),
                key(Action::Redo),
                Message::Redo,
                menu.redo.is_some(),
            ),
            EditRow::Delete => (
                "Delete".to_owned(),
                key(Action::Delete),
                Message::Delete,
                menu.selected,
            ),
            EditRow::Duplicate => (
                "Duplicate".to_owned(),
                key(Action::Duplicate),
                Message::Duplicate,
                menu.selected,
            ),
            EditRow::Split => (
                "Split".to_owned(),
                key(Action::Split),
                Message::Split,
                menu.split,
            ),
            EditRow::Chop => (
                "Chop at the snap".to_owned(),
                key(Action::Chop),
                Message::Chop,
                menu.chop,
            ),
            EditRow::SplitAtMarkers => (
                "Split at markers".to_owned(),
                String::new(),
                Message::SplitAtMarkers,
                menu.chop,
            ),
            EditRow::Crossfade => (
                "Crossfade".to_owned(),
                key(Action::Crossfade),
                Message::Crossfade,
                menu.crossfade,
            ),
            EditRow::QuantizeAudio => (
                "Quantize audio".to_owned(),
                key(Action::QuantizeAudio),
                Message::QuantizeAudio,
                menu.quantize,
            ),
            EditRow::SelectAll => (
                "Select all notes".to_owned(),
                key(Action::SelectAll),
                Message::SelectAllNotes,
                menu.notes,
            ),
            EditRow::Settings => (
                "Settings\u{2026}".to_owned(),
                key(Action::Panel(Panel::Settings)),
                Message::TogglePanel(Panel::Settings),
                true,
            ),
            EditRow::Meters => (
                "Meters\u{2026}".to_owned(),
                key(Action::Panel(Panel::Meters)),
                Message::TogglePanel(Panel::Meters),
                true,
            ),
        };
        if row == EditRow::Delete || row == EditRow::Settings {
            list = list.push(rule::horizontal(1));
        }
        list = list.push(menu_entry(
            MenuRow::Edit(row),
            label,
            keys,
            acts.then_some(message),
            !acts,
        ));
    }
    let panel = container(list).width(260).padding(6).style(style::dialog);
    let placed = container(panel)
        .width(Fill)
        .height(Fill)
        .align_x(Horizontal::Right)
        .padding(Padding::ZERO.top(TOOLBAR_HEIGHT - 6.0).right(menu.right));
    iced::widget::stack![
        mouse_area(container(space()).width(Fill).height(Fill)).on_press(Message::CloseEditMenu),
        placed,
    ]
    .into()
}

/// What the pattern name's menu offers.
pub struct PatternMenu {
    /// Where the pattern's name starts across the toolbar: the menu opens under it.
    pub x: f32,
    /// Delete can delete: more than one pattern, and no take of notes under way.
    pub can_delete: bool,
}

/// The pattern name's menu: Rename, Delete (dim when it cannot delete) and Time signature…
/// (the pattern's own, [`signature_menu`]). A press anywhere else closes it.
pub fn pattern_menu<'a>(menu: PatternMenu) -> Element<'a, Message> {
    let pattern = |message| Message::Pattern(message);
    let list = column![
        entry(
            "Rename".into(),
            "",
            Some(pattern(PatternMessage::Rename)),
            false
        ),
        entry(
            "Delete".into(),
            "",
            menu.can_delete.then(|| pattern(PatternMessage::Delete)),
            !menu.can_delete
        ),
        entry(
            "Time signature\u{2026}".into(),
            "",
            Some(Message::Signature(SignatureMessage::ForPattern)),
            false
        ),
    ]
    .spacing(2);
    let panel = container(list).width(160).padding(6).style(style::dialog);
    let placed = container(panel)
        .width(Fill)
        .height(Fill)
        .padding(Padding::ZERO.top(TOOLBAR_HEIGHT - 6.0).left(menu.x));
    iced::widget::stack![
        mouse_area(container(space()).width(Fill).height(Fill))
            .on_press(pattern(PatternMessage::CloseMenu)),
        placed,
    ]
    .into()
}

/// A row of the time signature menu: a choice (ticked when it is the one in force), or a note
/// that names what the menu is about.
pub struct SignatureRow {
    label: String,
    message: Option<Message>,
    ticked: bool,
}

impl SignatureRow {
    /// A row a press acts on.
    pub fn act(label: String, message: Message, ticked: bool) -> Self {
        Self {
            label,
            message: Some(message),
            ticked,
        }
    }

    /// A row that only says something.
    pub fn note(label: String) -> Self {
        Self {
            label,
            message: None,
            ticked: false,
        }
    }
}

/// What the time signature menu shows.
pub struct SignatureMenuView {
    /// Where it opens, window coordinates.
    pub at: Point,
    pub rows: Vec<SignatureRow>,
    /// The typed box's text, while "Other…" has opened it.
    pub typed: Option<String>,
}

/// The time signature menu: its rows, the one in force ticked, and under them the typed box
/// "Other…" opens (Enter applies, a wrong one says why in the hint bar). A press anywhere else
/// closes it.
pub fn signature_menu<'a>(menu: SignatureMenuView) -> Element<'a, Message> {
    let mut list = column![].spacing(2);
    for row in menu.rows {
        list = list.push(match row.message {
            Some(message) => entry(
                row.label,
                if row.ticked { "\u{2713}" } else { "" },
                Some(message),
                false,
            ),
            None => container(
                text(row.label)
                    .size(size::LABEL)
                    .color(style::palette().text_secondary),
            )
            .padding([4, 10])
            .into(),
        });
    }
    if let Some(typed) = menu.typed {
        list = list.push(
            text_input("3/4, 6/8 \u{2026}", &typed)
                .id(Id::new(crate::app::SIGNATURE_MENU_INPUT))
                .on_input(|typed| Message::Signature(SignatureMessage::Typed(typed)))
                .on_submit(Message::Signature(SignatureMessage::Submitted))
                .size(size::BODY)
                .padding([4, 8]),
        );
    }
    let panel = container(list).width(170).padding(6).style(style::dialog);
    let placed = container(panel)
        .width(Fill)
        .height(Fill)
        .padding(Padding::ZERO.top(menu.at.y).left(menu.at.x));
    iced::widget::stack![
        mouse_area(container(space()).width(Fill).height(Fill))
            .on_press(Message::Signature(SignatureMessage::Close)),
        placed,
    ]
    .into()
}

/// What a Record menu shows ticked: Notes' or Audio's.
pub struct RecordMenu<'k> {
    /// The menu shown: Notes' (quantize, count-in) or Audio's (what it records, count-in).
    pub kind: TakeKind,
    /// What a take records now, the switch's side.
    pub recording: TakeKind,
    /// What an audio take records.
    pub source: RecordSource,
    /// The input channel the line in records from (the selected one, open), by name; none
    /// records the system's default input.
    pub input: Option<String>,
    pub quantize: bool,
    pub count_in: bool,
    /// The shortcuts, whose keys the rows name.
    pub keys: &'k Keys,
    /// Where the column right of Record starts across the toolbar: the menu opens under it
    /// ([`crate::ui::toolbar::Spread::take_column_x`]).
    pub x: f32,
}

/// A Record menu, on the overlay layer: Notes' ("Record notes", "Quantize notes to snap") or
/// Audio's ("Record audio", "What you hear (master)", "Line in …"), then the count-in. A press
/// anywhere else closes it.
pub fn record_menu<'a>(menu: RecordMenu) -> Element<'a, Message> {
    let record = |message| Some(Message::Record(message));
    let mark = |on: bool| if on { "\u{2713}" } else { "" };
    // Both menus start with what a take records, so a narrow window, whose Record says N or A
    // with no switch beside it, still picks it from either.
    let mut list = column![
        menu_entry(
            MenuRow::Record(RecordRow::Notes),
            "Record notes (into the piano roll)".into(),
            mark(menu.recording == TakeKind::Notes),
            record(RecordMessage::Kind(TakeKind::Notes)),
            false,
        ),
        menu_entry(
            MenuRow::Record(RecordRow::Audio),
            "Record audio (into a sound file)".into(),
            mark(menu.recording == TakeKind::Audio),
            record(RecordMessage::Kind(TakeKind::Audio)),
            false,
        ),
        rule::horizontal(1),
    ]
    .spacing(2);
    match menu.kind {
        TakeKind::Notes => {
            list = list.push(menu_entry(
                MenuRow::Record(RecordRow::Quantize),
                "Quantize notes to snap".into(),
                mark(menu.quantize),
                record(RecordMessage::ToggleQuantize),
                false,
            ));
            list = list.push(menu_entry(
                MenuRow::Record(RecordRow::Capture),
                "Capture the last 30 s played".into(),
                menu.keys.first(Action::Capture),
                record(RecordMessage::Capture),
                false,
            ));
        }
        TakeKind::Audio => {
            let audio = menu.recording == TakeKind::Audio;
            list = list.push(menu_entry(
                MenuRow::Record(RecordRow::Master),
                "What you hear (master)".into(),
                mark(audio && menu.source == RecordSource::Master),
                record(RecordMessage::Source(RecordSource::Master)),
                false,
            ));
            list = list.push(menu_entry(
                MenuRow::Record(RecordRow::LineIn),
                menu.input.as_ref().map_or_else(
                    || "Line in (default input)".to_owned(),
                    |name| format!("Line in: {name}"),
                ),
                mark(audio && menu.source == RecordSource::Input),
                record(RecordMessage::Source(RecordSource::Input)),
                false,
            ));
        }
    }
    let list = list.push(rule::horizontal(1)).push(menu_entry(
        MenuRow::Record(RecordRow::CountIn),
        format!("Count-in {}", mark(menu.count_in)),
        menu.keys.first(Action::CountIn),
        record(RecordMessage::ToggleCountIn),
        false,
    ));
    let panel = container(list).width(260).padding(6).style(style::dialog);
    let placed = container(panel)
        .width(Fill)
        .height(Fill)
        .padding(Padding::ZERO.top(TOOLBAR_HEIGHT - 6.0).left(menu.x));
    iced::widget::stack![
        mouse_area(container(space()).width(Fill).height(Fill))
            .on_press(Message::Record(RecordMessage::CloseMenu)),
        placed,
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The Arpeggiate window's short-chord line at its widest (20000 chords: more chords than
    // that would put in more notes than the cap, and a refused preview counts none) fits the
    // gate's row, its label, slider and readout, the narrowest of the window's rows it sits
    // under, so the line never sets the window's width.
    #[test]
    fn arp_short_notice_fits_the_gate_row() {
        let line = crate::ui::roll::ArpLine {
            chords: dawsome_engine::notes::HELPER_CAP,
            left: 0,
            short: dawsome_engine::notes::HELPER_CAP,
            refused: None,
        };
        let words = line.short_words().expect("short");
        assert_eq!(words, "20000 chords too short for this rate");
        let gate_row = FIELD_LABEL_WIDTH + 200.0 + 10.0 + strength_width();
        assert!(
            widest([&words], size::LABEL) <= gate_row,
            "{} > {gate_row}",
            widest([&words], size::LABEL)
        );
    }

    fn report(integrated: Option<f64>, mp3: bool, non_finite_samples: u64) -> ExportReport {
        ExportReport {
            file: "song.wav".to_owned(),
            loudness: Summary {
                integrated_lufs: integrated,
                loudness_range_lu: None,
                true_peak_dbtp: Some(0.46),
                sample_peak_dbfs: Some(-0.34),
                frames: 48_000,
                seconds: 1.0,
                non_finite_samples,
            },
            target: Target::Streaming,
            mp3,
            failures: Vec::new(),
        }
    }

    // The report's words, written out by hand: one decimal with the mixer's minus sign (U+2212)
    // and the unit, a plus on a peak over 0 dB, "—" alone where there is no reading, the target
    // beside the integrated loudness and green within 1 LU of it as shown (−15.04 shows −15.0,
    // exactly 1 LU off: green; −15.06 shows −15.1: not), a warning while samples were not
    // numbers.
    #[test]
    fn an_exports_report_says_each_reading_as_the_meters_window_does() {
        let shown = report(Some(-15.04), false, 0);
        assert_eq!(shown.title(), "Exported song.wav");
        assert_eq!(
            shown.readings(),
            [
                ("Integrated", "\u{2212}15.0 LUFS".to_owned()),
                ("Loudness range", "\u{2014}".to_owned()),
                ("True peak", "+0.5 dBTP".to_owned()),
                ("Sample peak", "\u{2212}0.3 dBFS".to_owned()),
            ]
        );
        assert_eq!(shown.target_words(), "target \u{2212}14");
        assert!(shown.on_target());
        assert!(!report(Some(-15.06), false, 0).on_target());
        assert!(!report(None, false, 0).on_target());
        assert_eq!(report(None, false, 0).readings()[0].1, "\u{2014}");
        assert_eq!(shown.warning(), None);
        assert_eq!(
            report(Some(-15.04), false, 3).warning().as_deref(),
            Some("A plugin sent 3 invalid samples; they were measured as silence")
        );
    }
}
