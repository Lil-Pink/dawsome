//! The app's own settings, kept per user in `dawsome/settings.json` in the settings folder
//! ([`project_file::config_dir`]), not in any project: which MIDI inputs play,
//! `"midi_inputs": "all"` or a list of port names (absent or empty until the first choice: every
//! port plays; `"midi_inputs_none": true` beside the empty list once every port is unticked), the
//! window's layout when it last closed
//! (`"window"`, the panels popped out of it among them, `"popped"`, written only when one is;
//! its size, as the pop-out windows' below, in the system's logical pixels, so a window keeps its
//! size on the screen whatever the zoom), the zoom (`"ui_zoom"`, a percentage, written only when
//! not 100), the theme (`"ui_theme"`, its name, written only when not Slate, the default; a
//! name this build does not know shows Slate and is kept as it was), the accent of the user's own
//! (`"ui_accent"`, `"#RRGGBB"`, written only while one is set; a value that is no such colour
//! shows the theme's and is kept as it was) and its Lock (`"ui_accent_lock"`, written only while
//! on: the accent kept through a theme chosen, which otherwise gives the theme's own back), the
//! piano roll's notes' colour of the user's own
//! (`"ui_note_color"`, likewise; none: each channel's own),
//! the instrument window's, the Help window's, the Meters window's, the parameter window's and
//! the sample editor's size and position (`"instrument_window"`, `"help_window"`,
//! `"meters_window"`, `"params_window"`, `"sample_editor_window"`), the Meters window's
//! loudness target (`"loudness_target"`, −16 or −23, written only when not −14; any other value
//! reads as −14) and its spectrum's Tilt (`"spectrum_tilt"`, written only while on), the
//! Settings window's position alone (`"settings_window"`: it
//! opens as a share of the main window's size each time and cannot be resized, so a size an
//! earlier build kept there is passed over on reading and gone from the next save), each
//! popped panel's window's (`"panel_windows"`: a panel's name to its place, written once one
//! was popped), the
//! sample editor's Snap to zero (`"snap_to_zero"`, written only when off), and the
//! audio output device chosen (`"audio_output"`: a sound server's sink as `sink:` and its node
//! name, any other device by its name; none is the system's default; `"audio_output_name"`, the
//! name it was listed by, beside a sink's), the input device new input channels play
//! (`"audio_input"`, its name; none is the system's default input), whether the computer
//! keyboard plays notes (`"keyboard_plays_notes"`, written only when off), its note layout
//! (`"note_layout"`, written only when not the piano row) and the shortcuts bound otherwise
//! than by default (`"keys"`: an action's name to its chords, a comma apart; a name this build
//! does not know, or a value that is no text, is kept as it was and does nothing, and costs no
//! other name its chords), the
//! first-run notes already seen (`"callouts"`, `"keyboard_shown"`) and the piano roll's zoom
//! and Follow switch (`"piano_roll"`: `"zoom"`, pixels per step, written only when not 16,
//! `"follow"`, written only when off, `"loop_player"`, its player's Loop switch, written only
//! when off; a `"lane_height"` an earlier build wrote, when a handle
//! resized the velocity lane, is read and ignored, and not written again), the playlist's
//! Follow switch,
//! lane height and zoom (`"playlist"`: `"follow"`, written only when off, `"lane_height"`,
//! written only while a height was chosen over the lanes fitting the panel, `"zoom"`, pixels per
//! bar, written only when not 64) and the mixer's height
//! (`"mixer"`: `"height"`, written only when dragged off its default), and how late the line in
//! records what the output plays (`"input_latency"`: one entry per output and input device,
//! [`InputLatency`], written once one is kept). Keys this
//! build does not know are kept as they were, so an older build saving
//! the file loses nothing a newer one wrote; a value of a key this build knows that it cannot
//! read is the default, without the other keys losing theirs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use dawsome_engine::project::{same_port, stable_port_name};
use iced::{Point, Size};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::desktop::PopOut;
use crate::keys::{Keys, NoteLayout};
use crate::project_file::{self, SaveError};
use crate::ui::meters_layout::Target;
use crate::ui::palette::{Rgb, ThemeId};
use crate::ui::panels::{Kept, Panel, Panels};
use crate::ui::playlist_layout::{self, Lanes};
use crate::ui::{mixer_layout, piano_layout};
use crate::zoom::Zoom;

/// Which MIDI input ports play.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MidiInputs {
    /// No choice made yet: the settings never held one. Every port plays, those plugged in
    /// later too, each shown ticked, and nothing is written; the first tick changed writes a
    /// choice. Why: a first-time user with one keyboard expects it to play, and nothing told
    /// them to tick it.
    #[default]
    Unchosen,
    /// Every port, those plugged in later too.
    All,
    /// The ports of these names; an empty list plays none. A port is chosen by its name without
    /// the numbers the system appends on Linux ([`stable_port_name`]), and compared so, so a
    /// choice holds when another device is found first; a name and the same name with the
    /// instance number Windows gives a second socket ("2- Name") match while the chosen name
    /// itself is not found ([`renamed`]).
    Named(BTreeSet<String>),
}

impl MidiInputs {
    /// A choice of no port.
    pub fn none() -> Self {
        MidiInputs::Named(BTreeSet::new())
    }

    /// Whether "All ports" is chosen (a first run's every port playing is not a choice).
    pub fn is_all(&self) -> bool {
        matches!(self, MidiInputs::All)
    }

    /// Whether port `port` plays, `listed` being the ports there are: a chosen name matches its
    /// port by [`same_port`], and by [`renamed`] while no listed port is that name's own.
    pub fn plays(&self, port: &str, listed: &[String]) -> bool {
        match self {
            MidiInputs::Unchosen | MidiInputs::All => true,
            MidiInputs::Named(names) => names.iter().any(|name| chosen_as(name, port, listed)),
        }
    }

    /// "All ports" switched: from all to none, else to all.
    pub fn toggle_all(&mut self) {
        *self = match self {
            MidiInputs::All => MidiInputs::none(),
            MidiInputs::Unchosen | MidiInputs::Named(_) => MidiInputs::All,
        };
    }

    /// The port `name` switched; `listed` are the ports there are, which "all" (and a first
    /// run's every port) stands for when one of them goes. Switched off, every name that chose
    /// the port goes (one stored under former numbers, or renamed, too); switched on, it is
    /// stored without the system's numbers.
    pub fn toggle(&mut self, name: &str, listed: &[String]) {
        let mut names: BTreeSet<String> = match std::mem::take(self) {
            MidiInputs::Unchosen | MidiInputs::All => listed
                .iter()
                .map(|port| stable_port_name(port).to_owned())
                .collect(),
            MidiInputs::Named(names) => names,
        };
        let before = names.len();
        names.retain(|kept| !chosen_as(kept, name, listed));
        if names.len() == before {
            names.insert(stable_port_name(name).to_owned());
        }
        *self = MidiInputs::Named(names);
    }
}

/// Whether the chosen name `chosen` picks port `port` among `listed`: the same port, or
/// [`renamed`] while no listed port is `chosen`'s own.
fn chosen_as(chosen: &str, port: &str, listed: &[String]) -> bool {
    same_port(chosen, port)
        || (renamed(chosen, port) && !listed.iter().any(|found| same_port(found, chosen)))
}

/// Whether `a` and `b` are one port's names with and without the instance number Windows puts
/// before a second device of one name ("2- Keys" for "Keys": digits, a hyphen, a space).
fn renamed(a: &str, b: &str) -> bool {
    let (a, b) = (stable_port_name(a), stable_port_name(b));
    without_instance(a) == Some(b) || without_instance(b) == Some(a)
}

/// `name` without a leading instance number ("2- Keys" → "Keys"); none when it has none.
fn without_instance(name: &str) -> Option<&str> {
    let (number, rest) = name.split_once("- ")?;
    let digits = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    (digits && !rest.is_empty()).then_some(rest)
}

/// How the choice of MIDI inputs sits in the settings file: `"midi_inputs"`, "all" or a list of
/// names, and `"midi_inputs_none": true` beside an empty list for a choice of none (written only
/// while so). An empty list without it is no choice. Why the flag: every build before this one
/// wrote the empty list on any save, unticked or not, so it cannot also mean "none chosen". A
/// flag that is no `true` reads as none written.
mod midi_choice {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use serde_json::Value;

    use super::MidiInputs;

    #[derive(Deserialize)]
    struct Read {
        #[serde(default)]
        midi_inputs: Option<MidiInputs>,
        #[serde(default)]
        midi_inputs_none: Option<Value>,
    }

    #[derive(Serialize)]
    struct Write<'a> {
        #[serde(skip_serializing_if = "Option::is_none")]
        midi_inputs: Option<&'a MidiInputs>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        midi_inputs_none: bool,
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<MidiInputs, D::Error> {
        let read = Read::deserialize(deserializer)?;
        let none = read.midi_inputs_none == Some(Value::Bool(true));
        Ok(choice(read.midi_inputs, none))
    }

    /// The choice a file's list (none when absent) and flag make.
    pub(super) fn choice(list: Option<MidiInputs>, none: bool) -> MidiInputs {
        match list {
            Some(MidiInputs::Named(names)) if !names.is_empty() => MidiInputs::Named(names),
            Some(MidiInputs::All) => MidiInputs::All,
            _ if none => MidiInputs::none(),
            _ => MidiInputs::Unchosen,
        }
    }

    pub fn serialize<S: Serializer>(inputs: &MidiInputs, serializer: S) -> Result<S::Ok, S::Error> {
        Write {
            midi_inputs: (!matches!(inputs, MidiInputs::Unchosen)).then_some(inputs),
            midi_inputs_none: matches!(inputs, MidiInputs::Named(names) if names.is_empty()),
        }
        .serialize(serializer)
    }
}

impl Serialize for MidiInputs {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            // Never written as such (the settings leave the key out); were it, every port plays.
            MidiInputs::Unchosen | MidiInputs::All => serializer.serialize_str("all"),
            MidiInputs::Named(names) => serializer.collect_seq(names),
        }
    }
}

impl<'de> Deserialize<'de> for MidiInputs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            Word(String),
            Names(BTreeSet<String>),
        }
        match Written::deserialize(deserializer)? {
            Written::Word(word) if word == "all" => Ok(MidiInputs::All),
            Written::Word(word) => Err(serde::de::Error::custom(format!(
                "midi_inputs is \"all\" or a list of port names, not {word:?}"
            ))),
            Written::Names(names) => Ok(MidiInputs::Named(names)),
        }
    }
}

/// The window as it last closed: its panels, its size while not maximized, and whether it was
/// maximized.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowLayout {
    /// The open panels by their command-line names; names this build does not know are
    /// passed over.
    pub panels: Vec<String>,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
    /// The open panels popped out of the stack into windows of their own, by name; written only
    /// when one is (a layout an earlier build saved has none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub popped: Vec<String>,
}

/// The size a first start gives the window under the maximized one, which it shows when the
/// window is restored: the content's size, which grows with the zoom as every pop-out window's
/// first size does.
pub const FIRST_START_SIZE: Size = Size::new(1280.0, 800.0);

/// The smallest window a saved layout restores: a size smaller than this (a file edited by
/// hand) opens at [`FIRST_START_SIZE`]'s.
const SMALLEST_RESTORED: Size = Size::new(400.0, 300.0);

/// The largest window a saved layout restores, each side on its own (an 8K screen): a size
/// past it (a file edited by hand, or corrupt) opens at it, and the open window is then fitted
/// to its monitor ([`fit_to_monitor`]).
const LARGEST_RESTORED: Size = Size::new(7680.0, 4320.0);

/// The size a window of `size` takes on a monitor of `monitor`: each side no longer than the
/// monitor's; `None` when it fits already.
pub fn fit_to_monitor(size: Size, monitor: Size) -> Option<Size> {
    let fitted = Size::new(
        size.width.min(monitor.width),
        size.height.min(monitor.height),
    );
    (fitted != size).then_some(fitted)
}

impl WindowLayout {
    /// The layout of a window with `panels` open, `size` when not maximized (in the system's
    /// logical pixels: the window's own times the zoom). The Settings and Meters windows are
    /// left out: like the instrument window they open when asked for, not at the next start
    /// (Settings was a panel of the main window's before).
    pub fn of(panels: Panels, size: Size, maximized: bool) -> Self {
        Self {
            panels: panels
                .open()
                .filter(|&panel| !panel.is_window())
                .map(|panel| panel.name().to_owned())
                .collect(),
            width: size.width,
            height: size.height,
            maximized,
            popped: panels
                .popped
                .panels()
                .map(|panel| panel.name().to_owned())
                .collect(),
        }
    }
}

/// Where a pop-out window (the instrument window, the Settings window, a popped panel's) was
/// when it last closed:
/// its size, and its position where the system tells a window its place (X11 and Windows do; a
/// Wayland compositor places every window itself and tells it nothing, so there it is none).
/// The app holds a place in its window's own logical pixels, the layout's; the settings keep it
/// in the system's ([`WindowPlace::system`]), so a window keeps its size on the screen when the
/// zoom changes between two runs. The position is the system's in both.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub width: f32,
    pub height: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<(f32, f32)>,
}

impl WindowPlace {
    /// The place of a window of `size` at `position`.
    pub fn of(size: Size, position: Option<Point>) -> Self {
        Self {
            width: size.width,
            height: size.height,
            position: position.map(|at| (at.x, at.y)),
        }
    }

    /// The size `window` opens at: as saved, each side at most the largest a window takes; a
    /// size not finite or smaller than the window's least (a hand edit) opens at its first
    /// size.
    pub fn size(&self, window: PopOut) -> Size {
        let least = window.least_size();
        let usable = self.width.is_finite()
            && self.height.is_finite()
            && self.width >= least.width
            && self.height >= least.height;
        if !usable {
            return window.first_size();
        }
        Size::new(
            self.width.min(LARGEST_RESTORED.width),
            self.height.min(LARGEST_RESTORED.height),
        )
    }

    /// Where the window opens: where it was, when the system said; else none, the system's
    /// choice.
    pub fn position(&self) -> Option<Point> {
        self.position
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| Point::new(x, y))
    }
}

impl WindowPlace {
    /// `window`'s first opening: its first size, where the system puts it.
    pub fn first(window: PopOut) -> Self {
        Self::of(window.first_size(), None)
    }

    /// This place, held in a window at `zoom`, as the settings keep it: its size times the zoom,
    /// in the system's logical pixels.
    pub fn system(self, zoom: Zoom) -> Self {
        self.sized(zoom.factor())
    }

    /// A place the settings keep, as a window at `zoom` holds it: its size divided by the zoom
    /// (the toolkit opens a window of size `s` at `s` times the zoom).
    pub fn zoomed(self, zoom: Zoom) -> Self {
        self.sized(1.0 / zoom.factor())
    }

    fn sized(self, by: f32) -> Self {
        Self {
            width: self.width * by,
            height: self.height * by,
            ..self
        }
    }
}

/// Where a window the user does not size (the Settings window) was when it last closed: its
/// position alone, the system's, as [`WindowPlace`] keeps one. Its size is worked out each time
/// it opens ([`crate::ui::settings_panel::window_size_for`]); a `"width"` and `"height"` beside
/// the position, as an earlier build kept them, are passed over.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPosition {
    pub position: (f32, f32),
}

impl WindowPosition {
    /// The position of a window at `at`.
    pub fn at(at: Point) -> Self {
        Self {
            position: (at.x, at.y),
        }
    }

    /// Where the window opens: there, when the position is a place at all.
    pub fn point(&self) -> Option<Point> {
        let (x, y) = self.position;
        (x.is_finite() && y.is_finite()).then(|| Point::new(x, y))
    }
}

/// How the window opens: its panels, its size, and whether it is maximized.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartWindow {
    pub panels: Panels,
    pub size: Size,
    pub maximized: bool,
}

/// How the window opens with no layout given on the command line: as `saved` left it, or, on a
/// first start (nothing saved), with the Library, the rack, the playlist and the mixer
/// ([`Panels::FIRST_START`]), maximized over a [`FIRST_START_SIZE`] window. A saved layout
/// naming no panel this build knows opens the rack, so the window is never empty; a saved size
/// too small to use is the first start's. A
/// saved size, in the system's logical pixels, opens divided by `zoom`, so the window takes the
/// room on the screen it took (saved 1600 × 1000 at 125 % opens as 1280 × 800, which the
/// toolkit makes 1600 × 1000 again).
/// "settings" in a layout an earlier build saved (when Settings was a panel of the main window)
/// is passed over: the Settings window opens when asked for. The panels it names popped open
/// popped, each in its own window; a popped name of a panel not open, or of no stacked panel,
/// is passed over.
pub fn start_window(saved: Option<&WindowLayout>, zoom: Zoom) -> StartWindow {
    let Some(saved) = saved else {
        return StartWindow {
            panels: Panels::FIRST_START,
            size: FIRST_START_SIZE,
            maximized: true,
        };
    };
    let mut panels = Panels::NONE;
    for panel in saved
        .panels
        .iter()
        .filter_map(|name| Panel::from_name(name))
        .filter(|&panel| !panel.is_window())
    {
        panels.set(panel, true);
    }
    if panels == Panels::NONE {
        panels = Panels::default();
    }
    for panel in saved
        .popped
        .iter()
        .filter_map(|name| Panel::from_name(name))
    {
        panels.pop_out(panel);
    }
    let usable = saved.width.is_finite()
        && saved.height.is_finite()
        && saved.width >= SMALLEST_RESTORED.width
        && saved.height >= SMALLEST_RESTORED.height;
    StartWindow {
        panels,
        size: if usable {
            Size::new(
                saved.width.min(LARGEST_RESTORED.width),
                saved.height.min(LARGEST_RESTORED.height),
            ) * (1.0 / zoom.factor())
        } else {
            FIRST_START_SIZE
        },
        maximized: saved.maximized,
    }
}

/// The settings file's content.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// `"midi_inputs"` and `"midi_inputs_none"` ([`midi_choice`]): absent or an empty list
    /// (never chosen), every port plays and nothing is written.
    #[serde(flatten, with = "midi_choice")]
    pub midi_inputs: MidiInputs,
    /// The window's layout when it last closed; none before the first close.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub window: Option<WindowLayout>,
    /// The instrument window's size and position when it last closed; none before.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub instrument_window: Option<WindowPlace>,
    /// The Settings window's position when it last closed; none before, and none where the
    /// system tells a window nothing of its place (Wayland).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub settings_window: Option<WindowPosition>,
    /// The Help window's size and position when it last closed; none before.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub help_window: Option<WindowPlace>,
    /// The Meters window's size and position when it last closed; none before.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub meters_window: Option<WindowPlace>,
    /// The Meters window's loudness target, LUFS; written only when not −14, the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    loudness_target: Option<i64>,
    /// Whether the Meters window's spectrum is tilted; written only while on.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    spectrum_tilt: Option<bool>,
    /// The parameter window's size and position when it last closed; none before.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub params_window: Option<WindowPlace>,
    /// The sample editor's size and position when it last closed; none before.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub sample_editor_window: Option<WindowPlace>,
    /// Each popped panel's window's size and position when it last closed, by the panel's name;
    /// written once one was popped. A value this build cannot read keeps none.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    panel_windows: BTreeMap<String, WindowPlace>,
    /// Whether the sample editor's selection snaps to zero crossings; written only when off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    snap_to_zero: Option<bool>,
    /// Whether drawing, moving and clicking notes in the piano roll plays them; written only
    /// when off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    preview_notes: Option<bool>,
    /// Whether the hint bar shows at the window's foot; written only when off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    show_hints: Option<bool>,
    /// The zoom, a percentage ([`Zoom`]); written only when not 100. A value off the stops
    /// reads as the nearest ([`Zoom::nearest`]); one that is no whole number from 0 to 65535 as
    /// none, 100.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    ui_zoom: Option<u16>,
    /// The theme, by its name ([`ThemeId::name`]); written only when not Slate. A name this
    /// build does not know (a newer build's, a hand edit) shows Slate and is written back as it
    /// was; a value that is no text is none.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    ui_theme: Option<String>,
    /// The accent of the user's own, `"#RRGGBB"` ([`Rgb::hex`]); written only while one is set
    /// (none: each theme's own). A value that is no such colour (a hand edit) shows the theme's
    /// and is written back as it was; one that is no text is none.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    ui_accent: Option<String>,
    /// The Theme page's Lock: `true` keeps the accent of the user's own through a theme chosen
    /// ([`Settings::set_theme`]); written only while on (none: off). A value that is no true or
    /// false reads off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    ui_accent_lock: Option<bool>,
    /// The colour the piano roll draws its notes and their velocity stems in, `"#RRGGBB"`;
    /// written only while one is set (none: the channel's own). As [`Settings::accent`]'s: a
    /// value that is no such colour shows the channel's and is written back as it was; one that
    /// is no text is none.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    ui_note_color: Option<String>,
    /// The output device chosen: what Settings lists it by ([`crate::audio::SINK`] and a sink's
    /// node name, else its name); written only when one is (none plays through the system's
    /// default output).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    audio_output: Option<String>,
    /// The name the chosen output was shown by, kept to name it while it is not there; written
    /// only when it is not what `audio_output` holds (a sink's description).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    audio_output_name: Option<String>,
    /// The input device a new input channel plays, by name; written only when one is chosen
    /// (none: the system's default input).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    audio_input: Option<String>,
    /// Whether the computer keyboard plays notes; written only when off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    keyboard_plays_notes: Option<bool>,
    /// The note layout the keyboard plays, by its id; written only when not the piano row. An
    /// id this build does not know (a newer build's) plays the piano row and is written back.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    note_layout: Option<String>,
    /// The shortcuts bound otherwise than by default: an action's name to its chords
    /// ([`crate::keys::Keys::saved`]). Names this build does not know, and values that are no
    /// text, are kept as they were for the build that wrote them. Why each value apart: read as
    /// one map of texts, one list among them cost every rebound action its keys.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Map::is_empty"
    )]
    keys: Map<String, Value>,
    /// The first-run notes seen and put away; written once one is.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Callouts::is_default"
    )]
    callouts: Callouts,
    /// The channel rack's own settings; written once one is not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "RackSettings::is_default"
    )]
    rack: RackSettings,
    /// The piano roll's own settings; written once one is not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "RollSettings::is_default"
    )]
    piano_roll: RollSettings,
    /// The playlist's own settings; written once one is not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "PlaylistSettings::is_default"
    )]
    playlist: PlaylistSettings,
    /// The mixer's own settings; written once one is not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "MixerSettings::is_default"
    )]
    mixer: MixerSettings,
    /// The Library's own settings; written once one is not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "LibrarySettings::is_default"
    )]
    library: LibrarySettings,
    /// How late the line in records what the output plays, per output and input device; written
    /// once one is kept.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Vec::is_empty"
    )]
    input_latency: Vec<InputLatency>,
    /// What this build does not know, written back as it was read.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// How many frames late a take of the line in records what the output plays, when `input`
/// records while `output` plays (device names as Settings lists them, "" for the system's
/// default): measured by Settings → Input latency, or set there by hand. Kept at the rate it was
/// measured at, which a project at another rate converts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputLatency {
    pub output: String,
    pub input: String,
    /// Negative when the input records ahead of what plays.
    pub input_latency_frames: i64,
    pub rate: u32,
    /// Measured (or set by hand).
    pub measured: bool,
}

impl InputLatency {
    /// The latency in frames at `rate`: `input_latency_frames · rate / self.rate`, rounded half
    /// away from zero.
    pub fn frames_at(&self, rate: u32) -> i64 {
        let scaled = i128::from(self.input_latency_frames) * i128::from(rate);
        let from = i128::from(self.rate.max(1));
        let rounded = (scaled.abs() * 2 + from) / (2 * from);
        i64::try_from(rounded * scaled.signum()).unwrap_or(0)
    }

    /// The latency as Settings shows it: milliseconds with one decimal, rounded half up, and
    /// how it was found: "25.7 ms (measured)", "12.0 ms (set by hand)".
    pub fn words(&self) -> String {
        // Tenths of a millisecond are frames at 10 kHz.
        let tenths = self.frames_at(10_000);
        let sign = if tenths < 0 { "-" } else { "" };
        let how = if self.measured {
            "measured"
        } else {
            "set by hand"
        };
        format!(
            "{sign}{}.{} ms ({how})",
            tenths.abs() / 10,
            tenths.abs() % 10
        )
    }
}

/// The channel rack's settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RackSettings {
    /// The panel's height as the divider under it left it, while another panel takes what is
    /// left; written only once one is dragged (none: its rows' height up to half the stack).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    height: Option<f32>,
    /// The rack's settings this build does not know, written back as they were read.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl RackSettings {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The piano roll's settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RollSettings {
    /// The panel's height, the divider over it included, as the dividers left it while the
    /// playlist takes what is left; written only once one is dragged (none: an octave of rows).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    height: Option<f32>,
    /// The velocity lane's height an earlier build kept, as its handle left it: read past and
    /// never written, the lane's height being fixed now. Why a field, not one of the keys this
    /// build does not know: those are written back as they were read.
    #[serde(default, deserialize_with = "lenient", skip_serializing)]
    lane_height: (),
    /// The zoom in pixels per step (Ctrl+wheel); written only when not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    zoom: Option<f32>,
    /// Whether the view jumps a page as the playhead leaves it while playing; written only
    /// when off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    follow: Option<bool>,
    /// Whether the roll's Play loops the pattern (else plays it once); written only when off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    loop_player: Option<bool>,
    /// The piano roll's settings this build does not know, written back as they were read.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl RollSettings {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The playlist's settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaylistSettings {
    /// Whether the view jumps a page as the song position leaves it while playing; written
    /// only when off.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    follow: Option<bool>,
    /// The lane height chosen (Alt+wheel), while the lanes do not fit the panel; written only
    /// then.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    lane_height: Option<f32>,
    /// The zoom in pixels per bar (− and +, Ctrl+wheel); written only when not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    zoom: Option<f32>,
    /// The playlist's settings this build does not know, written back as they were read.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl PlaylistSettings {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The mixer's settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MixerSettings {
    /// The panel's height as the divider over it left it (its handle's before every panel had
    /// one: the same key); written only when not the default.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    height: Option<f32>,
    /// The mixer's settings this build does not know, written back as they were read.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl MixerSettings {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The Library's settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibrarySettings {
    /// The groups of the Instruments section folded, by name ([`crate::ui::library::fold_key`]:
    /// "Plugins", "Instrument sets/Drums", "Plugins/Example"); written only when one is. A
    /// value that is no list of names folds nothing.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Vec::is_empty"
    )]
    folded: Vec<String>,
    /// The Library's settings this build does not know, written back as they were read.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl LibrarySettings {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The first-run notes put away, each once per install.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Callouts {
    /// The note saying the computer keyboard plays notes.
    #[serde(default)]
    pub keyboard_shown: bool,
    /// The note over Record saying how to record notes; written only once put away.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub record_shown: bool,
    /// The notes this build does not know, written back as they were read.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl Callouts {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// A value of a key this build knows, read as its default when it cannot be: one bad value
/// then costs that setting alone.
fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    let value = Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

impl Settings {
    /// Whether the piano roll plays the notes drawn, moved and clicked: on unless switched off.
    pub fn preview_notes(&self) -> bool {
        self.preview_notes != Some(false)
    }

    /// Switches the piano roll's note preview on or off.
    pub fn set_preview_notes(&mut self, on: bool) {
        self.preview_notes = (!on).then_some(false);
    }

    /// Whether the sample editor's selection snaps to zero crossings: on unless switched off.
    pub fn snap_to_zero(&self) -> bool {
        self.snap_to_zero != Some(false)
    }

    /// The Meters window's loudness target: as kept; −14 when none is, or a value that is no
    /// target.
    pub fn loudness_target(&self) -> Target {
        self.loudness_target
            .and_then(Target::of_lufs)
            .unwrap_or_default()
    }

    /// Keeps `target`; the default, −14, is written as nothing.
    pub fn set_loudness_target(&mut self, target: Target) {
        self.loudness_target = (target != Target::default()).then_some(target.lufs());
    }

    /// Whether the Meters window's spectrum is tilted: off unless switched on.
    pub fn spectrum_tilt(&self) -> bool {
        self.spectrum_tilt == Some(true)
    }

    /// Switches the spectrum's Tilt on or off; off, the default, is written as nothing.
    pub fn set_spectrum_tilt(&mut self, on: bool) {
        self.spectrum_tilt = on.then_some(true);
    }

    /// Switches the sample editor's Snap to zero on or off.
    pub fn set_snap_to_zero(&mut self, on: bool) {
        self.snap_to_zero = (!on).then_some(false);
    }

    /// Whether the hint bar shows: on unless switched off.
    pub fn show_hints(&self) -> bool {
        self.show_hints != Some(false)
    }

    /// Switches the hint bar on or off.
    pub fn set_show_hints(&mut self, on: bool) {
        self.show_hints = (!on).then_some(false);
    }

    /// The zoom: as kept, at its nearest stop; 100 % when none is.
    pub fn zoom(&self) -> Zoom {
        self.ui_zoom.map_or(Zoom::DEFAULT, Zoom::nearest)
    }

    /// Keeps `zoom`; 100 % is written as nothing.
    pub fn set_zoom(&mut self, zoom: Zoom) {
        self.ui_zoom = (zoom != Zoom::DEFAULT).then_some(zoom.percent());
    }

    /// The theme: as kept; the default, Slate, when none is, or when its name is unknown.
    pub fn theme(&self) -> ThemeId {
        self.ui_theme
            .as_deref()
            .and_then(ThemeId::from_name)
            .unwrap_or_default()
    }

    /// The name kept for a theme this build does not know, which shows Slate.
    pub fn unknown_theme(&self) -> Option<&str> {
        self.ui_theme
            .as_deref()
            .filter(|name| ThemeId::from_name(name).is_none())
    }

    /// Keeps `theme`; the default, Slate, is written as nothing. A theme other than the one shown
    /// gives the accent back to its own, the user's forgotten, unless the Lock is on
    /// ([`Settings::accent_lock`]). Why: each theme's accent is tuned to its colours, and a user
    /// who chose an accent over one theme rarely wants it over the next; the Lock is for one who
    /// does. The theme shown chosen again is no change and keeps the accent.
    pub fn set_theme(&mut self, theme: ThemeId) {
        if theme != self.theme() && !self.accent_lock() {
            self.ui_accent = None;
        }
        self.ui_theme = (theme != ThemeId::default()).then(|| theme.name().to_owned());
    }

    /// The accent of the user's own, as kept; none when none is, or when what is kept is no
    /// colour.
    pub fn accent(&self) -> Option<Rgb> {
        self.ui_accent.as_deref().and_then(Rgb::parse)
    }

    /// Keeps `accent` as the user's own; none: each theme's own, written as nothing.
    pub fn set_accent(&mut self, accent: Option<Rgb>) {
        self.ui_accent = accent.map(Rgb::hex);
    }

    /// Whether the Lock keeps the accent of the user's own through a theme chosen: off unless
    /// switched on.
    pub fn accent_lock(&self) -> bool {
        self.ui_accent_lock == Some(true)
    }

    /// Switches the Lock on or off; off is written as nothing. No colour changes.
    pub fn set_accent_lock(&mut self, locked: bool) {
        self.ui_accent_lock = locked.then_some(true);
    }

    /// The piano roll's notes' colour of the user's own, as kept; none when none is (each
    /// channel's own colour), or when what is kept is no colour.
    pub fn note_color(&self) -> Option<Rgb> {
        self.ui_note_color.as_deref().and_then(Rgb::parse)
    }

    /// Keeps `color` as the piano roll's notes'; none: each channel's own, written as nothing.
    pub fn set_note_color(&mut self, color: Option<Rgb>) {
        self.ui_note_color = color.map(Rgb::hex);
    }

    /// The output device chosen, as Settings lists it (`sink:<node name>`, or its name); none
    /// for the system's default.
    pub fn audio_output(&self) -> Option<&str> {
        self.audio_output.as_deref()
    }

    /// The name the chosen output was shown by, when it is not what
    /// [`audio_output`](Self::audio_output) holds.
    pub fn audio_output_name(&self) -> Option<&str> {
        self.audio_output_name.as_deref()
    }

    /// Chooses the output device kept and shown as `name`, or the system's default (none).
    #[cfg(test)]
    pub fn set_audio_output(&mut self, name: Option<String>) {
        self.choose_audio_output(name, None);
    }

    /// Chooses the output device Settings lists as `id` and shows as `name`, or the system's
    /// default (none). The name is kept only when it is not the id.
    pub fn choose_audio_output(&mut self, id: Option<String>, name: Option<String>) {
        self.audio_output_name = name.filter(|name| id.as_ref().is_some_and(|id| id != name));
        self.audio_output = id;
    }

    /// The input device a new input channel plays, by name; none for the system's default.
    pub fn audio_input(&self) -> Option<&str> {
        self.audio_input.as_deref()
    }

    /// Chooses the input device `name` for new input channels, or the system's default (none).
    pub fn set_audio_input(&mut self, name: Option<String>) {
        self.audio_input = name;
    }

    /// Whether the computer keyboard plays notes: on unless switched off.
    pub fn keyboard_plays_notes(&self) -> bool {
        self.keyboard_plays_notes != Some(false)
    }

    /// Switches the computer keyboard's notes on or off.
    pub fn set_keyboard_plays_notes(&mut self, on: bool) {
        self.keyboard_plays_notes = (!on).then_some(false);
    }

    /// Whether the note saying the computer keyboard plays notes was put away.
    pub fn keyboard_callout_shown(&self) -> bool {
        self.callouts.keyboard_shown
    }

    /// The note saying the computer keyboard plays notes was put away: it never shows again.
    pub fn put_away_keyboard_callout(&mut self) {
        self.callouts.keyboard_shown = true;
    }

    /// Whether the note over Record saying how to record notes was put away.
    pub fn record_callout_shown(&self) -> bool {
        self.callouts.record_shown
    }

    /// The note over Record was put away: it never shows again.
    pub fn put_away_record_callout(&mut self) {
        self.callouts.record_shown = true;
    }

    /// The shortcuts: the defaults, with the actions the file rebinds by a text.
    pub fn keys(&self) -> Keys {
        let texts: BTreeMap<String, String> = self
            .keys
            .iter()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect();
        Keys::from_saved(&texts)
    }

    /// Keeps `keys`: each action bound otherwise than by default, by its name; the names this
    /// build does not know stay as they were.
    pub fn set_keys(&mut self, keys: &Keys) {
        self.keys
            .retain(|name, _| crate::keys::Action::from_id(name).is_none());
        self.keys.extend(
            keys.saved()
                .into_iter()
                .map(|(name, chords)| (name, Value::String(chords))),
        );
    }

    /// The piano roll's zoom in pixels per step: as kept, held to its ends (4..64); the default,
    /// 16, when none is or the kept one is no number.
    pub fn roll_zoom(&self) -> f32 {
        self.piano_roll
            .zoom
            .map_or(piano_layout::ZOOM.default, |px| piano_layout::ZOOM.kept(px))
    }

    /// Keeps the piano roll's zoom `px` pixels per step; the default is written as nothing.
    pub fn set_roll_zoom(&mut self, px: f32) {
        self.piano_roll.zoom = (px != piano_layout::ZOOM.default).then_some(px);
    }

    /// The heights the dividers between the stacked panels left the rack, the piano roll and
    /// the mixer ([`Kept`]): a stored value that is no number is none; the mixer's is never
    /// under its least height ([`mixer_layout::LEAST_HEIGHT`], 235: a height an earlier build
    /// let the divider leave, down to 180, reads as that), nor any under nothing (the stack
    /// keeps each at least at its least height).
    pub fn kept_heights(&self) -> Kept {
        let number = |height: Option<f32>| height.filter(|height| height.is_finite());
        Kept {
            rack: number(self.rack.height).map(|height| height.max(0.0)),
            piano_roll: number(self.piano_roll.height).map(|height| height.max(0.0)),
            mixer: number(self.mixer.height).map(|height| height.max(mixer_layout::LEAST_HEIGHT)),
        }
    }

    /// Keeps `kept` as the dividers left it; a height not kept, and the mixer's default, are
    /// written as nothing.
    pub fn set_kept_heights(&mut self, kept: &Kept) {
        self.rack.height = kept.rack;
        self.piano_roll.height = kept.piano_roll;
        self.mixer.height = kept
            .mixer
            .filter(|&height| height != mixer_layout::DEFAULT_HEIGHT);
    }

    /// Where `panel`'s own window was when it last closed, popped out of the stack; none before.
    pub fn panel_window(&self, panel: Panel) -> Option<WindowPlace> {
        self.panel_windows.get(panel.name()).copied()
    }

    /// Keeps where `panel`'s own window is for its next opening.
    pub fn set_panel_window(&mut self, panel: Panel, place: WindowPlace) {
        self.panel_windows.insert(panel.name().to_owned(), place);
    }

    /// Whether these are a first start's settings: no window layout kept yet, as a missing file
    /// gives; [`start_window`] opens the first start's panels then.
    pub fn first_start(&self) -> bool {
        self.window.is_none()
    }

    /// The Library's groups folded, by name.
    pub fn library_folded(&self) -> std::collections::BTreeSet<String> {
        self.library.folded.iter().cloned().collect()
    }

    /// Keeps `folded` as the Library's groups folded; none is written as nothing.
    pub fn set_library_folded(&mut self, folded: &std::collections::BTreeSet<String>) {
        self.library.folded = folded.iter().cloned().collect();
    }

    /// The playlist's lanes: fitting the panel, the default, or the height chosen.
    pub fn playlist_lanes(&self) -> Lanes {
        self.playlist
            .lane_height
            .filter(|height| height.is_finite())
            .map_or(Lanes::Fit, |height| {
                Lanes::Fixed(playlist_layout::kept_lane(height))
            })
    }

    /// Keeps the playlist's lanes `lanes`; fitting the panel is written as nothing.
    pub fn set_playlist_lanes(&mut self, lanes: Lanes) {
        self.playlist.lane_height = match lanes {
            Lanes::Fit => None,
            Lanes::Fixed(height) => Some(height),
        };
    }

    /// The playlist's zoom in pixels per bar: as kept, held to its ends (16..256); the default,
    /// 64, when none is or the kept one is no number.
    pub fn playlist_zoom(&self) -> f32 {
        self.playlist
            .zoom
            .map_or(playlist_layout::ZOOM.default, |px| {
                playlist_layout::ZOOM.kept(px)
            })
    }

    /// Keeps the playlist's zoom `px` pixels per bar; the default is written as nothing.
    pub fn set_playlist_zoom(&mut self, px: f32) {
        self.playlist.zoom = (px != playlist_layout::ZOOM.default).then_some(px);
    }

    /// Whether `panel`'s view jumps a page as the playhead leaves it while playing: on unless
    /// switched off, for the piano roll and the playlist; no other panel follows.
    pub fn follows(&self, panel: Panel) -> bool {
        match panel {
            Panel::PianoRoll => self.piano_roll.follow != Some(false),
            Panel::Playlist => self.playlist.follow != Some(false),
            _ => false,
        }
    }

    /// Settings → General's "Reset to defaults": the looks and the layout as a first start has
    /// them. The zoom, the theme, the accent and its Lock, and the notes' colour; the window's
    /// panels (the first start's, none popped; its size kept), the dividers' heights (the
    /// rack's, the piano roll's and the mixer's); the playlist's zoom and lane height; the piano
    /// roll's zoom and Follow; the Library's folded groups; the hint bar shown. Kept: the MIDI
    /// inputs, the audio
    /// devices and the input latency, the shortcuts, the pop-out windows' places, the first-run
    /// notes put away, the typing keyboard, the playlist's Follow and the roll player's Loop (how
    /// it plays, no look), and whatever this build
    /// does not know. Why not everything: devices and keys are set up once and are tedious to
    /// set again, and a reset is for a look or a layout gone astray.
    pub fn reset_looks_and_layout(&mut self) {
        self.ui_zoom = None;
        self.ui_theme = None;
        self.ui_accent = None;
        self.ui_accent_lock = None;
        self.ui_note_color = None;
        if let Some(window) = &mut self.window {
            let first = WindowLayout::of(Panels::FIRST_START, Size::ZERO, false);
            window.panels = first.panels;
            window.popped.clear();
        }
        self.rack.height = None;
        self.piano_roll.height = None;
        self.mixer.height = None;
        self.playlist.zoom = None;
        self.playlist.lane_height = None;
        self.piano_roll.zoom = None;
        self.piano_roll.follow = None;
        self.library.folded.clear();
        self.show_hints = None;
    }

    /// Whether the piano roll's Play loops the pattern: on unless switched off.
    pub fn loops_roll_player(&self) -> bool {
        self.piano_roll.loop_player != Some(false)
    }

    /// Switches the piano roll's Loop on or off; on is written as nothing.
    pub fn set_loops_roll_player(&mut self, on: bool) {
        self.piano_roll.loop_player = (!on).then_some(false);
    }

    /// Switches `panel`'s Follow on or off; a panel without one changes nothing.
    pub fn set_follows(&mut self, panel: Panel, on: bool) {
        let off = (!on).then_some(false);
        match panel {
            Panel::PianoRoll => self.piano_roll.follow = off,
            Panel::Playlist => self.playlist.follow = off,
            _ => {}
        }
    }

    /// Chooses the note layout `layout`.
    pub fn set_note_layout(&mut self, layout: NoteLayout) {
        self.note_layout = (layout != NoteLayout::default()).then(|| layout.id().to_owned());
    }

    /// The note layout the keyboard plays: the piano row unless another is chosen.
    pub fn note_layout(&self) -> NoteLayout {
        self.note_layout
            .as_deref()
            .and_then(NoteLayout::from_id)
            .unwrap_or_default()
    }

    /// The latency kept for `input` recording while `output` plays ("" for a system default).
    pub fn input_latency(&self, output: &str, input: &str) -> Option<&InputLatency> {
        self.input_latency
            .iter()
            .find(|kept| kept.output == output && kept.input == input)
    }

    /// Keeps `latency` in place of the one its devices had; `forget` takes theirs out.
    pub fn set_input_latency(&mut self, latency: InputLatency) {
        self.forget_input_latency(&latency.output, &latency.input);
        self.input_latency.push(latency);
    }

    /// Takes out the latency kept for `input` recording while `output` plays.
    pub fn forget_input_latency(&mut self, output: &str, input: &str) {
        self.input_latency
            .retain(|kept| kept.output != output || kept.input != input);
    }

    /// The settings in `file`; the defaults when there is none, or it is no JSON object. A
    /// value this build cannot read (a newer build's, say) is the default, and the keys beside
    /// it are kept.
    pub fn load(file: Option<&Path>) -> Self {
        let Some(text) = file.and_then(|file| fs::read_to_string(file).ok()) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let mut rest: Map<String, Value> = serde_json::from_str(&text).unwrap_or_default();
            // A value there held a choice this build cannot read: none plays, as it did before
            // the first-run rule; absent (or no object at all) is a first run.
            let none_flag = rest.remove("midi_inputs_none");
            let midi_inputs = match rest.remove("midi_inputs") {
                Some(_) => MidiInputs::none(),
                None => midi_choice::choice(None, none_flag == Some(Value::Bool(true))),
            };
            // Taken out of the rest too, so it is never written twice.
            let window = rest
                .remove("window")
                .and_then(|value| serde_json::from_value(value).ok());
            let instrument_window = rest
                .remove("instrument_window")
                .and_then(|value| serde_json::from_value(value).ok());
            let settings_window = rest
                .remove("settings_window")
                .and_then(|value| serde_json::from_value(value).ok());
            let help_window = rest
                .remove("help_window")
                .and_then(|value| serde_json::from_value(value).ok());
            let meters_window = rest
                .remove("meters_window")
                .and_then(|value| serde_json::from_value(value).ok());
            let loudness_target = rest
                .remove("loudness_target")
                .and_then(|value| serde_json::from_value(value).ok());
            let spectrum_tilt = rest
                .remove("spectrum_tilt")
                .and_then(|value| serde_json::from_value(value).ok());
            let params_window = rest
                .remove("params_window")
                .and_then(|value| serde_json::from_value(value).ok());
            let sample_editor_window = rest
                .remove("sample_editor_window")
                .and_then(|value| serde_json::from_value(value).ok());
            let panel_windows = rest
                .remove("panel_windows")
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default();
            let mut flag = |key: &str| {
                rest.remove(key)
                    .and_then(|value| serde_json::from_value(value).ok())
            };
            let (preview_notes, show_hints, keyboard_plays_notes, snap_to_zero, ui_accent_lock) = (
                flag("preview_notes"),
                flag("show_hints"),
                flag("keyboard_plays_notes"),
                flag("snap_to_zero"),
                flag("ui_accent_lock"),
            );
            let mut text = |key: &str| {
                rest.remove(key)
                    .and_then(|value| serde_json::from_value(value).ok())
            };
            let (audio_output, audio_output_name, audio_input, note_layout) = (
                text("audio_output"),
                text("audio_output_name"),
                text("audio_input"),
                text("note_layout"),
            );
            let (ui_theme, ui_accent, ui_note_color) =
                (text("ui_theme"), text("ui_accent"), text("ui_note_color"));
            let ui_zoom = rest
                .remove("ui_zoom")
                .and_then(|value| serde_json::from_value(value).ok());
            let mut read = |key: &str| rest.remove(key).unwrap_or(Value::Null);
            let keys = serde_json::from_value(read("keys")).unwrap_or_default();
            let callouts = serde_json::from_value(read("callouts")).unwrap_or_default();
            let rack = serde_json::from_value(read("rack")).unwrap_or_default();
            let piano_roll = serde_json::from_value(read("piano_roll")).unwrap_or_default();
            let playlist = serde_json::from_value(read("playlist")).unwrap_or_default();
            let mixer = serde_json::from_value(read("mixer")).unwrap_or_default();
            let library = serde_json::from_value(read("library")).unwrap_or_default();
            let input_latency = serde_json::from_value(read("input_latency")).unwrap_or_default();
            Self {
                midi_inputs,
                window,
                instrument_window,
                settings_window,
                help_window,
                meters_window,
                loudness_target,
                spectrum_tilt,
                params_window,
                sample_editor_window,
                panel_windows,
                snap_to_zero,
                preview_notes,
                show_hints,
                ui_zoom,
                ui_theme,
                ui_accent,
                ui_accent_lock,
                ui_note_color,
                audio_output,
                audio_output_name,
                audio_input,
                keyboard_plays_notes,
                note_layout,
                keys,
                callouts,
                rack,
                piano_roll,
                playlist,
                mixer,
                library,
                input_latency,
                rest,
            }
        })
    }

    /// Writes the settings to `file`, atomically, making its folder when needed. A file there
    /// that is no JSON object is moved to `<file>.bak` first, and while that name is taken
    /// nothing is written. Why: such a file is a hand edit gone wrong or a format this build
    /// does not know, and overwriting it would lose it.
    pub fn save(&self, file: &Path) -> Result<(), SaveError> {
        let failed = |source| SaveError::Write {
            path: file.to_path_buf(),
            source,
        };
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(failed)?;
        }
        let unreadable = match fs::read_to_string(file) {
            Ok(text) => serde_json::from_str::<Map<String, Value>>(&text).is_err(),
            Err(error) => error.kind() != io::ErrorKind::NotFound,
        };
        if unreadable {
            let mut backup = file.as_os_str().to_owned();
            backup.push(".bak");
            let backup = PathBuf::from(backup);
            if backup.exists() {
                return Err(failed(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                        "it cannot be read, and {} is taken for a copy of it",
                        backup.display()
                    ),
                )));
            }
            fs::rename(file, &backup).map_err(failed)?;
        }
        let mut text =
            serde_json::to_string_pretty(self).map_err(|source| SaveError::Serialize {
                path: file.to_path_buf(),
                source,
            })?;
        text.push('\n');
        project_file::write_atomically(file, text.as_bytes())
    }
}

/// `dawsome/settings.json` in the settings folder.
pub fn settings_file() -> Option<PathBuf> {
    project_file::config_dir().map(|dir| dir.join("dawsome/settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(frames: i64, rate: u32, measured: bool) -> InputLatency {
        InputLatency {
            output: String::new(),
            input: "USB Audio Line Input".to_owned(),
            input_latency_frames: frames,
            rate,
            measured,
        }
    }

    // The zoom in settings.json: absent reads 100 % and nothing is written for 100, so every
    // settings file written before stays byte for byte; 125 is written "ui_zoom": 125 and read
    // back; a value off the stops reads as the nearest (123 as 125, 300 as 200, 0 as 50); one
    // that is no whole number from 0 to 65535 ("big", -5, 1.25) reads as 100, the other keys
    // keeping theirs.
    #[test]
    fn the_zoom_is_kept_off_100_and_read_to_its_nearest_stop() {
        let dir = std::env::temp_dir().join(format!("dawsome-zoom-set-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("settings.json");
        fs::create_dir_all(&dir).expect("temp dir");
        let mut settings = Settings::default();
        assert_eq!(settings.zoom(), Zoom::DEFAULT);
        settings.save(&file).expect("saves");
        assert_eq!(fs::read_to_string(&file).expect("reads"), "{}\n");
        settings.set_zoom(Zoom::exact(125).expect("a stop"));
        settings.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""ui_zoom": 125"#), "{text}");
        assert_eq!(Settings::load(Some(&file)).zoom().percent(), 125);
        settings.set_zoom(Zoom::DEFAULT);
        settings.save(&file).expect("saves");
        assert!(!fs::read_to_string(&file)
            .expect("reads")
            .contains("ui_zoom"));
        for (written, read) in [
            ("123", 125),
            ("300", 200),
            ("0", 50),
            (r#""big""#, 100),
            ("-5", 100),
            ("1.25", 100),
        ] {
            let text = format!(r#"{{"ui_zoom":{written},"show_hints":false}}"#);
            fs::write(&file, text).expect("writes");
            let loaded = Settings::load(Some(&file));
            assert_eq!(loaded.zoom().percent(), read, "{written}");
            assert!(
                !loaded.show_hints(),
                "{written}: the other keys keep theirs"
            );
        }
        fs::remove_dir_all(&dir).expect("removed");
    }

    // Themes, in settings.json: absent reads Slate, the default, and nothing is written for it;
    // Gilt is written "ui_theme": "gilt" and read back, Graphite "ui_theme": "graphite" (written
    // as nothing while it was the default, so a file from then reads Slate: the default moved,
    // as asked); "walnut", the name Gilt had in a build before, reads as Gilt, is no unknown name
    // and is written back as it was until a theme is chosen; a name this build does not know
    // ("oak", a newer build's) reads as Slate, is named as unknown and is written back as it
    // was; one that is no text (3) is none, the other keys keeping theirs.
    #[test]
    fn the_theme_is_kept_by_name_and_an_unknown_one_shows_slate() {
        let dir = std::env::temp_dir().join(format!("dawsome-theme-set-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("settings.json");
        fs::create_dir_all(&dir).expect("temp dir");
        let mut settings = Settings::default();
        assert_eq!(settings.theme(), ThemeId::Slate);
        settings.set_theme(ThemeId::Gilt);
        settings.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""ui_theme": "gilt""#), "{text}");
        assert_eq!(Settings::load(Some(&file)).theme(), ThemeId::Gilt);
        fs::write(&file, r#"{"ui_theme":"walnut","show_hints":false}"#).expect("writes");
        let mut earlier = Settings::load(Some(&file));
        assert_eq!(
            (earlier.theme(), earlier.unknown_theme()),
            (ThemeId::Gilt, None)
        );
        earlier.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""ui_theme": "walnut""#), "kept: {text}");
        earlier.set_theme(ThemeId::Gilt);
        earlier.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(
            text.contains(r#""ui_theme": "gilt""#),
            "chosen again: {text}"
        );
        settings.set_theme(ThemeId::Graphite);
        settings.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""ui_theme": "graphite""#), "{text}");
        assert_eq!(Settings::load(Some(&file)).theme(), ThemeId::Graphite);
        settings.set_theme(ThemeId::Slate);
        settings.save(&file).expect("saves");
        assert_eq!(fs::read_to_string(&file).expect("reads"), "{}\n");
        fs::write(&file, r#"{"ui_theme":"oak","show_hints":false}"#).expect("writes");
        let newer = Settings::load(Some(&file));
        assert_eq!(newer.theme(), ThemeId::Slate);
        assert_eq!(newer.unknown_theme(), Some("oak"));
        newer.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""ui_theme": "oak""#), "kept: {text}");
        fs::write(&file, r#"{"ui_theme":3,"show_hints":false}"#).expect("writes");
        let odd = Settings::load(Some(&file));
        assert_eq!((odd.theme(), odd.unknown_theme()), (ThemeId::Slate, None));
        assert!(!odd.show_hints(), "the other keys keep theirs");
        fs::remove_dir_all(&dir).expect("removed");
    }

    // The accent, in settings.json: absent reads none (each theme's own) and nothing is written
    // for it, so every settings file written before stays byte for byte; #3FA7D6 is written
    // "ui_accent": "#3FA7D6" and read back; one in small letters, hand-written, reads too; a value
    // that is no colour ("blue", a three-digit "#36D") reads none and is written back as it was;
    // one that is no text (7) is none, the other keys keeping theirs.
    #[test]
    fn the_accent_is_kept_as_hex_and_anything_else_shows_the_themes() {
        let dir = std::env::temp_dir().join(format!("dawsome-accent-set-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("settings.json");
        fs::create_dir_all(&dir).expect("temp dir");
        let blue = Rgb([0x3F, 0xA7, 0xD6]);
        let mut settings = Settings::default();
        assert_eq!(settings.accent(), None);
        settings.set_accent(Some(blue));
        settings.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r##""ui_accent": "#3FA7D6""##), "{text}");
        assert_eq!(Settings::load(Some(&file)).accent(), Some(blue));
        settings.set_accent(None);
        settings.save(&file).expect("saves");
        assert_eq!(fs::read_to_string(&file).expect("reads"), "{}\n");
        fs::write(&file, r##"{"ui_accent":"#3fa7d6"}"##).expect("writes");
        assert_eq!(Settings::load(Some(&file)).accent(), Some(blue));
        for odd in ["blue", "#36D"] {
            fs::write(
                &file,
                format!(r#"{{"ui_accent":"{odd}","show_hints":false}}"#),
            )
            .expect("writes");
            let read = Settings::load(Some(&file));
            assert_eq!(read.accent(), None, "{odd}");
            read.save(&file).expect("saves");
            let text = fs::read_to_string(&file).expect("reads");
            assert!(
                text.contains(&format!(r#""ui_accent": "{odd}""#)),
                "kept: {text}"
            );
        }
        fs::write(&file, r#"{"ui_accent":7,"show_hints":false}"#).expect("writes");
        let number = Settings::load(Some(&file));
        assert_eq!(number.accent(), None);
        assert!(!number.show_hints(), "the other keys keep theirs");
        fs::remove_dir_all(&dir).expect("removed");
    }

    // The accent's Lock, in settings.json: {"ui_accent":"#3FA7D6","ui_accent_lock":true} reads
    // the lock on beside the accent; absent reads off and nothing is written for it, so a file
    // written before stays byte for byte; on is written "ui_accent_lock": true and read back; off
    // is written as nothing again; a value that is no true or false ("yes") reads off, the other
    // keys keeping theirs.
    #[test]
    fn the_accent_lock_is_written_only_while_on() {
        let dir = std::env::temp_dir().join(format!("dawsome-accent-lock-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("settings.json");
        fs::create_dir_all(&dir).expect("temp dir");
        let blue = Rgb([0x3F, 0xA7, 0xD6]);
        fs::write(&file, r##"{"ui_accent":"#3FA7D6","ui_accent_lock":true}"##).expect("writes");
        let read = Settings::load(Some(&file));
        assert_eq!((read.accent(), read.accent_lock()), (Some(blue), true));
        fs::write(&file, r##"{"ui_accent":"#3FA7D6"}"##).expect("writes");
        let absent = Settings::load(Some(&file));
        assert_eq!((absent.accent(), absent.accent_lock()), (Some(blue), false));
        let mut settings = Settings::default();
        assert!(!settings.accent_lock());
        settings.set_accent_lock(true);
        settings.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""ui_accent_lock": true"#), "{text}");
        assert!(Settings::load(Some(&file)).accent_lock());
        settings.set_accent_lock(false);
        settings.save(&file).expect("saves");
        assert_eq!(fs::read_to_string(&file).expect("reads"), "{}\n");
        fs::write(&file, r#"{"ui_accent_lock":"yes","show_hints":false}"#).expect("writes");
        let odd = Settings::load(Some(&file));
        assert!(!odd.accent_lock());
        assert!(!odd.show_hints(), "the other keys keep theirs");
        fs::remove_dir_all(&dir).expect("removed");
    }

    // A theme chosen gives the accent back to that theme, the user's own forgotten, while the
    // Lock is off; on, the user's own stays over the new theme, the lock with it. The theme shown
    // chosen again is no change and keeps the accent either way.
    #[test]
    fn a_theme_chosen_drops_an_unlocked_accent_of_ones_own() {
        let blue = Rgb([0x3F, 0xA7, 0xD6]);
        let mut settings = Settings::default();
        settings.set_accent(Some(blue));
        settings.set_theme(ThemeId::Slate);
        assert_eq!(settings.accent(), Some(blue), "Slate again: no change");
        settings.set_theme(ThemeId::Gilt);
        assert_eq!(
            (settings.theme(), settings.accent()),
            (ThemeId::Gilt, None),
            "unlocked: Gilt's own"
        );
        settings.set_accent(Some(blue));
        settings.set_accent_lock(true);
        settings.set_theme(ThemeId::Fjord);
        assert_eq!(
            (settings.theme(), settings.accent(), settings.accent_lock()),
            (ThemeId::Fjord, Some(blue), true),
            "locked: kept"
        );
    }

    // The piano roll's notes' colour, in settings.json, as the accent's: absent reads none (each
    // channel's own) and nothing is written for it, so a file written before stays byte for
    // byte; #3FA7D6 is written "ui_note_color": "#3FA7D6" beside an accent of its own and read
    // back, the two apart; one in small letters reads too; one that is no colour ("blue") reads
    // none and is written back as it was.
    #[test]
    fn the_note_colour_is_kept_as_hex_beside_the_accent() {
        let dir = std::env::temp_dir().join(format!("dawsome-note-color-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("settings.json");
        fs::create_dir_all(&dir).expect("temp dir");
        let (blue, green) = (Rgb([0x3F, 0xA7, 0xD6]), Rgb([0x6C, 0xC2, 0x4A]));
        let mut settings = Settings::default();
        assert_eq!(settings.note_color(), None);
        settings.set_note_color(Some(blue));
        settings.set_accent(Some(green));
        settings.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r##""ui_note_color": "#3FA7D6""##), "{text}");
        let read = Settings::load(Some(&file));
        assert_eq!(
            (read.note_color(), read.accent()),
            (Some(blue), Some(green))
        );
        settings.set_note_color(None);
        settings.set_accent(None);
        settings.save(&file).expect("saves");
        assert_eq!(fs::read_to_string(&file).expect("reads"), "{}\n");
        fs::write(&file, r##"{"ui_note_color":"#3fa7d6"}"##).expect("writes");
        assert_eq!(Settings::load(Some(&file)).note_color(), Some(blue));
        fs::write(&file, r#"{"ui_note_color":"blue"}"#).expect("writes");
        let odd = Settings::load(Some(&file));
        assert_eq!(odd.note_color(), None);
        odd.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""ui_note_color": "blue""#), "kept: {text}");
        fs::remove_dir_all(&dir).expect("removed");
    }

    // "Reset to defaults", by a table written by hand: a settings file with every key it resets
    // set off its default and every key it keeps set too. After the reset each reset key reads
    // its default (zoom 100 %, Slate, the theme's accent with the Lock off, each channel's
    // colour, the first
    // start's panels Library, rack and playlist with none popped, no divider height kept, the
    // playlist at 64 px a bar fitting its lanes, the piano roll at 16 px a step following, no
    // Library group folded, the hints shown) and is written as nothing, and every kept key
    // reads as it was (the MIDI inputs, the output and input devices, the input latency, a
    // shortcut, the pop-out windows' places, the first-run notes, the note layout, the playlist's
    // Follow, the window's size, a key this build does not know).
    #[test]
    fn a_reset_restores_the_looks_and_layout_and_keeps_the_rest() {
        let file = r##"{
            "midi_inputs": "all",
            "window": {"panels": ["piano-roll", "mixer"], "width": 1500.0, "height": 900.0,
                       "maximized": false, "popped": ["mixer"]},
            "instrument_window": {"width": 600.0, "height": 500.0},
            "panel_windows": {"mixer": {"width": 1000.0, "height": 300.0}},
            "ui_zoom": 150, "ui_theme": "gilt", "ui_accent": "#3FA7D6",
            "ui_accent_lock": true, "ui_note_color": "#E8F04A",
            "audio_output": "sink:speakers", "audio_output_name": "Speakers",
            "audio_input": "Line in", "note_layout": "two-rows",
            "keys": {"play": "Ctrl+P"},
            "callouts": {"keyboard_shown": true, "record_shown": true},
            "show_hints": false,
            "rack": {"height": 300.0},
            "piano_roll": {"height": 400.0, "zoom": 32.0, "follow": false},
            "playlist": {"follow": false, "lane_height": 48.0, "zoom": 128.0},
            "mixer": {"height": 312.0},
            "library": {"folded": ["Plugins"]},
            "input_latency": [{"output": "o", "input": "i", "input_latency_frames": 1234,
                               "rate": 48000, "measured": true}],
            "newer_key": 7
        }"##;
        let mut settings: Settings = serde_json::from_str(file).expect("reads");
        let before = settings.clone();
        // Every kept key read as written, so keeping it is no default kept.
        assert_eq!(settings.zoom().percent(), 150);
        assert_eq!(settings.midi_inputs, MidiInputs::All);
        assert_eq!(settings.audio_input(), Some("Line in"));
        assert_eq!(settings.input_latency.len(), 1);
        assert_ne!(settings.keys(), Keys::default());
        assert!(settings.callouts.keyboard_shown && settings.callouts.record_shown);
        assert_eq!(settings.note_layout(), NoteLayout::TwoRows);
        assert!(settings.instrument_window.is_some() && !settings.panel_windows.is_empty());
        assert!(settings.accent_lock(), "the lock read as written");
        settings.reset_looks_and_layout();
        let first_start: Vec<String> = ["browser", "rack", "playlist", "mixer"]
            .map(String::from)
            .into();
        let window = settings.window.clone().expect("a window layout");
        let reset = [
            ("ui_zoom", settings.zoom().percent() == 100),
            ("ui_theme", settings.theme() == ThemeId::Slate),
            ("ui_accent", settings.accent().is_none()),
            ("ui_accent_lock", !settings.accent_lock()),
            ("ui_note_color", settings.note_color().is_none()),
            ("window panels", window.panels == first_start),
            ("window popped", window.popped.is_empty()),
            (
                "divider heights",
                settings.kept_heights() == Kept::default(),
            ),
            ("playlist zoom", settings.playlist_zoom() == 64.0),
            ("playlist lanes", settings.playlist_lanes() == Lanes::Fit),
            ("roll zoom", settings.roll_zoom() == 16.0),
            ("roll follow", settings.follows(Panel::PianoRoll)),
            ("library folded", settings.library_folded().is_empty()),
            ("hints", settings.show_hints()),
        ];
        for (key, default) in reset {
            assert!(default, "{key} is back to its default");
        }
        let kept = [
            ("midi inputs", settings.midi_inputs == before.midi_inputs),
            ("output", settings.audio_output() == before.audio_output()),
            ("input", settings.audio_input() == before.audio_input()),
            ("latency", settings.input_latency == before.input_latency),
            ("keys", settings.keys() == before.keys()),
            (
                "instrument window",
                settings.instrument_window == before.instrument_window,
            ),
            (
                "panel windows",
                settings.panel_windows == before.panel_windows,
            ),
            ("callouts", settings.callouts == before.callouts),
            (
                "note layout",
                settings.note_layout() == before.note_layout(),
            ),
            ("playlist follow", !settings.follows(Panel::Playlist)),
            (
                "window size",
                (window.width, window.height) == (1500.0, 900.0),
            ),
            (
                "unknown key",
                settings.rest.get("newer_key") == Some(&Value::from(7)),
            ),
        ];
        for (key, same) in kept {
            assert!(same, "{key} is kept");
        }
        let written = serde_json::to_value(&settings).expect("writes");
        for key in [
            "ui_zoom",
            "ui_theme",
            "ui_accent",
            "ui_accent_lock",
            "ui_note_color",
            "show_hints",
            "rack",
            "mixer",
            "library",
        ] {
            assert!(
                written.get(key).is_none(),
                "{key} written as nothing: {written}"
            );
        }
        assert_eq!(written["piano_roll"], Value::Null, "{written}");
        assert_eq!(written["playlist"], serde_json::json!({"follow": false}));
    }

    // Known answer: a window's size is kept in the system's logical pixels, so a window
    // saved 1600 x 1000 at a zoom of 125 % opens asking the toolkit for 1280 x 800 (1600 / 1.25,
    // 1000 / 1.25), which it makes 1600 x 1000 again; at 100 % as saved. A first start's size
    // is the content's and stays 1280 x 800 at any zoom (the toolkit grows it). A pop-out's
    // place round-trips the same way: 800 x 600 in a window at 125 % is kept as 1000 x 750 and
    // opens at 800 x 600 again, its position (the system's own) untouched.
    #[test]
    fn a_saved_window_size_opens_divided_by_the_zoom() {
        let zoom = Zoom::exact(125).expect("a stop");
        let saved = WindowLayout::of(Panels::default(), Size::new(1600.0, 1000.0), false);
        assert_eq!(
            start_window(Some(&saved), zoom).size,
            Size::new(1280.0, 800.0)
        );
        assert_eq!(
            start_window(Some(&saved), Zoom::DEFAULT).size,
            Size::new(1600.0, 1000.0)
        );
        assert_eq!(start_window(None, zoom).size, FIRST_START_SIZE);
        let place = WindowPlace::of(Size::new(800.0, 600.0), Some(Point::new(30.0, 40.0)));
        let kept = place.system(zoom);
        assert_eq!((kept.width, kept.height), (1000.0, 750.0));
        assert_eq!(kept.position(), Some(Point::new(30.0, 40.0)));
        assert_eq!(kept.zoomed(zoom), place);
        assert_eq!(place.system(Zoom::DEFAULT), place);
    }

    // gen_p23: a latency is kept per output and input device, read back as written beside the
    // keys this build does not know, replaced for the same devices and forgotten alone; a list
    // this build cannot read is none, the other keys keeping theirs. 1134 frames at 44.1 kHz are
    // 1234.28 at 48 kHz: 1234; 1234 at 48 kHz show as 25.7 ms, -960 as -20.0 ms.
    #[test]
    fn an_input_latency_is_kept_per_output_and_input() {
        let dir = std::env::temp_dir().join(format!("dawsome-latency-set-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("settings.json");
        fs::create_dir_all(&dir).expect("temp dir");
        fs::write(&file, r#"{"newer":1}"#).expect("writes");
        let mut settings = Settings::load(Some(&file));
        settings.set_input_latency(kept(1134, 44_100, true));
        let other = InputLatency {
            output: "Speakers".to_owned(),
            ..kept(512, 48_000, false)
        };
        settings.set_input_latency(other.clone());
        settings.save(&file).expect("saves");
        let text = fs::read_to_string(&file).expect("reads");
        assert!(text.contains(r#""input_latency_frames": 1134"#), "{text}");
        let loaded = Settings::load(Some(&file));
        assert_eq!(loaded, settings);
        assert_eq!(loaded.rest.get("newer"), Some(&Value::from(1)));
        let line = loaded
            .input_latency("", "USB Audio Line Input")
            .expect("kept");
        assert_eq!(line.frames_at(48_000), 1234);
        assert_eq!(
            loaded.input_latency("Speakers", "USB Audio Line Input"),
            Some(&other)
        );
        assert_eq!(loaded.input_latency("", ""), None);
        settings.set_input_latency(kept(-960, 48_000, false));
        assert_eq!(settings.input_latency.len(), 2, "replaced, not added");
        settings.forget_input_latency("", "USB Audio Line Input");
        assert_eq!(settings.input_latency, [other]);
        fs::write(
            &file,
            r#"{"input_latency":[{"output":3}],"show_hints":false}"#,
        )
        .expect("w");
        let unreadable = Settings::load(Some(&file));
        assert!(unreadable.input_latency.is_empty());
        assert!(!unreadable.show_hints());
        assert_eq!(kept(1234, 48_000, true).words(), "25.7 ms (measured)");
        assert_eq!(kept(-960, 48_000, false).words(), "-20.0 ms (set by hand)");
        assert_eq!(kept(-1134, 44_100, true).frames_at(48_000), -1234);
    }

    fn names(list: &[&str]) -> MidiInputs {
        MidiInputs::Named(list.iter().map(|name| (*name).to_owned()).collect())
    }

    // On Linux a port's name ends in the system's client and port numbers, which change from
    // one session to the next. A port chosen under its former numbers still plays; choosing a
    // port stores its name without them; switching the renumbered port off forgets the former
    // entry. A name with no such numbers (every Windows name) is kept whole.
    #[test]
    fn a_port_is_chosen_by_its_name_without_the_systems_numbers() {
        let mut inputs = names(&["USB Keyboard:USB Keyboard MIDI 1 32:0"]);
        assert!(inputs.plays("USB Keyboard:USB Keyboard MIDI 1 36:0", &[]));
        assert!(!inputs.plays("USB Keyboard:USB Keyboard MIDI 2 36:1", &[]));
        let listed = [
            "USB Keyboard:USB Keyboard MIDI 1 36:0".to_owned(),
            "2- Digital Piano".to_owned(),
        ];
        inputs.toggle(&listed[0], &listed);
        assert_eq!(inputs, MidiInputs::none(), "the former entry goes");
        inputs.toggle(&listed[0], &listed);
        assert_eq!(inputs, names(&["USB Keyboard:USB Keyboard MIDI 1"]));
        inputs.toggle(&listed[1], &listed);
        assert_eq!(
            inputs,
            names(&["2- Digital Piano", "USB Keyboard:USB Keyboard MIDI 1"])
        );
        let mut all = MidiInputs::All;
        all.toggle(&listed[1], &listed);
        assert_eq!(all, names(&["USB Keyboard:USB Keyboard MIDI 1"]));
    }

    #[test]
    fn inputs_read_and_write_as_all_or_a_list_and_keep_unknown_keys() {
        let all: Settings =
            serde_json::from_str(r#"{"midi_inputs":"all","theme":"dark"}"#).expect("reads");
        assert_eq!(all.midi_inputs, MidiInputs::All);
        assert_eq!(
            serde_json::to_string(&all).expect("writes"),
            r#"{"midi_inputs":"all","theme":"dark"}"#
        );
        let two: Settings =
            serde_json::from_str(r#"{"midi_inputs":["Port B","Port A"]}"#).expect("reads");
        assert_eq!(two.midi_inputs, names(&["Port A", "Port B"]));
        assert_eq!(
            serde_json::to_string(&two).expect("writes"),
            r#"{"midi_inputs":["Port A","Port B"]}"#
        );
        assert!(serde_json::from_str::<Settings>(r#"{"midi_inputs":"some"}"#).is_err());
        let empty: Settings = serde_json::from_str("{}").expect("reads");
        assert_eq!(empty.midi_inputs, MidiInputs::default());
        assert!(
            empty.midi_inputs.plays("Port A", &[]),
            "every port plays until a choice is made"
        );
        let none: Settings =
            serde_json::from_str(r#"{"midi_inputs":[],"midi_inputs_none":true}"#).expect("reads");
        assert!(
            !none.midi_inputs.plays("Port A", &[]),
            "an empty list: none"
        );
    }

    // A settings file that never held a choice of MIDI inputs (no "midi_inputs" key, or no file
    // at all) plays every port found, those found later too, and saving it writes no choice. The
    // first tick changed writes the list as a change from "all" does: every port shown ticked but
    // that one. From then on only the ticked ports play; an empty list written plays none. "All
    // ports" is off until chosen, and choosing it from there is "all".
    #[test]
    fn every_port_plays_until_the_first_tick_changes() {
        let listed = ["Port A".to_owned(), "Port B".to_owned()];
        let (dir, file) = settings_file_with("settings-first-run", r#"{"theme":"dark"}"#);
        let mut settings = Settings::load(Some(&file));
        for port in ["Port A", "Port B", "Port C"] {
            assert!(settings.midi_inputs.plays(port, &listed), "{port} plays");
        }
        assert_eq!(settings.midi_inputs, MidiInputs::default());
        assert!(!settings.midi_inputs.is_all(), "All ports unticked");
        settings.save(&file).expect("saves");
        assert_eq!(
            fs::read_to_string(&file).expect("reads"),
            "{\n  \"theme\": \"dark\"\n}\n",
            "no choice written"
        );
        settings.midi_inputs.toggle("Port A", &listed);
        assert_eq!(settings.midi_inputs, names(&["Port B"]));
        settings.save(&file).expect("saves");
        let read = Settings::load(Some(&file));
        assert_eq!(read.midi_inputs, names(&["Port B"]));
        assert!(read.midi_inputs.plays("Port B", &listed));
        assert!(!read.midi_inputs.plays("Port A", &listed));
        assert!(
            !read.midi_inputs.plays("Port C", &listed),
            "nor one found later"
        );
        fs::write(&file, r#"{"midi_inputs":[],"midi_inputs_none":true}"#).expect("written");
        let none = Settings::load(Some(&file));
        assert!(listed
            .iter()
            .all(|port| !none.midi_inputs.plays(port, &listed)));
        let missing = dir.join("dawsome/none.json");
        let fresh = Settings::load(Some(&missing));
        assert!(listed
            .iter()
            .all(|port| fresh.midi_inputs.plays(port, &listed)));
        let mut all = fresh.midi_inputs.clone();
        all.toggle_all();
        assert_eq!(all, MidiInputs::All, "All ports ticked from the first run");
        fs::remove_dir_all(&dir).expect("removed");
    }

    // The empty list every earlier build wrote on any save ("midi_inputs": []) is no choice:
    // it plays every port, as no key does. Unticking every port is a choice of none, kept as
    // the empty list with "midi_inputs_none": true beside it (written only while so), and
    // survives a reload; ticking one again writes the list without the flag. A list with a
    // name in it reads as it always has. Ports A and B are found throughout.
    #[test]
    fn an_empty_list_is_no_choice_and_unticking_every_port_is_kept_as_none() {
        let listed = ["A".to_owned(), "B".to_owned()];
        let (dir, file) = settings_file_with("settings-none-flag", r#"{"midi_inputs": []}"#);
        let saved = |settings: &Settings| -> Value {
            settings.save(&file).expect("saves");
            serde_json::from_str(&fs::read_to_string(&file).expect("reads")).expect("parses")
        };
        let plays = |settings: &Settings| -> Vec<bool> {
            listed
                .iter()
                .map(|port| settings.midi_inputs.plays(port, &listed))
                .collect()
        };
        // (1) the empty list: both play and are ticked, "All ports" is not.
        let mut settings = Settings::load(Some(&file));
        assert_eq!(plays(&settings), [true, true], "case 1");
        assert!(!settings.midi_inputs.is_all(), "case 1: All ports unticked");
        // (2) A unticked: the list holds B, no flag.
        settings.midi_inputs.toggle("A", &listed);
        let file_now = saved(&settings);
        assert_eq!(file_now["midi_inputs"], serde_json::json!(["B"]), "case 2");
        assert!(
            file_now.get("midi_inputs_none").is_none(),
            "case 2: no flag"
        );
        // (3) B unticked too: the empty list and the flag; reloaded, nothing plays or is ticked.
        let mut settings = Settings::load(Some(&file));
        settings.midi_inputs.toggle("B", &listed);
        let file_now = saved(&settings);
        assert_eq!(file_now["midi_inputs"], serde_json::json!([]), "case 3");
        assert_eq!(
            file_now["midi_inputs_none"],
            serde_json::json!(true),
            "case 3"
        );
        let mut settings = Settings::load(Some(&file));
        assert_eq!(
            plays(&settings),
            [false, false],
            "case 3: none after the reload"
        );
        assert!(!settings.midi_inputs.is_all());
        // (4) A ticked: the list holds A, the flag gone.
        settings.midi_inputs.toggle("A", &listed);
        let file_now = saved(&settings);
        assert_eq!(file_now["midi_inputs"], serde_json::json!(["A"]), "case 4");
        assert!(
            file_now.get("midi_inputs_none").is_none(),
            "case 4: flag gone"
        );
        assert_eq!(plays(&Settings::load(Some(&file))), [true, false], "case 4");
        // (5) a list with a name: only that port, as before.
        fs::write(&file, r#"{"midi_inputs": ["A"]}"#).expect("written");
        let settings = Settings::load(Some(&file));
        assert_eq!(plays(&settings), [true, false], "case 5");
        assert!(
            !settings.midi_inputs.plays("C", &listed),
            "case 5: nor one found later"
        );
        // (6) no key: as case 1, and nothing written back.
        fs::write(&file, "{}").expect("written");
        let settings = Settings::load(Some(&file));
        assert_eq!(plays(&settings), [true, true], "case 6");
        assert!(!settings.midi_inputs.is_all(), "case 6: All ports unticked");
        assert_eq!(
            saved(&settings),
            serde_json::json!({}),
            "case 6: no MIDI key written"
        );
        fs::remove_dir_all(&dir).expect("removed");
    }

    // Windows names a second instance of a device "2- Name" (a number, a hyphen, a space, the
    // name), so a port chosen as "Keys" comes back as "2- Keys" in another USB socket, and the
    // reverse. Either matches the other while no port of the chosen name itself is found; when it
    // is, only that one plays. Switching the renamed port off forgets the choice it matched.
    // Anything only close ("2-Keys", "x- Keys", "- Keys", "2- Keys 2") is another port.
    #[test]
    fn a_port_renamed_with_an_instance_number_still_plays() {
        let moved = ["2- Keys".to_owned(), "Pads".to_owned()];
        let keys = names(&["Keys"]);
        assert!(keys.plays("2- Keys", &moved));
        assert!(!keys.plays("Pads", &moved));
        let both = ["Keys".to_owned(), "2- Keys".to_owned()];
        assert!(keys.plays("Keys", &both));
        assert!(
            !keys.plays("2- Keys", &both),
            "the exact name found plays alone"
        );
        let back = ["Keys".to_owned()];
        assert!(names(&["3- Keys"]).plays("Keys", &back), "and the reverse");
        let three = ["Keys".to_owned(), "3- Keys".to_owned()];
        assert!(!names(&["3- Keys"]).plays("Keys", &three));
        for close in [
            "2-Keys",
            "x- Keys",
            "- Keys",
            "2- Keys 2",
            "2- keys",
            "12 - Keys",
        ] {
            let found = [close.to_owned()];
            assert!(!keys.plays(close, &found), "{close:?} is another port");
        }
        let mut chosen = keys.clone();
        chosen.toggle("2- Keys", &moved);
        assert_eq!(chosen, MidiInputs::none(), "switched off");
        chosen.toggle("2- Keys", &moved);
        assert_eq!(
            chosen,
            names(&["2- Keys"]),
            "switched on under its new name"
        );
    }

    #[test]
    fn switching_one_port_from_all_keeps_the_others() {
        let listed = ["Port A".to_owned(), "Port B".to_owned()];
        let mut inputs = MidiInputs::All;
        inputs.toggle("Port A", &listed);
        assert_eq!(inputs, names(&["Port B"]));
        inputs.toggle("Port A", &listed);
        assert_eq!(inputs, names(&["Port A", "Port B"]));
        inputs.toggle_all();
        assert_eq!(inputs, MidiInputs::All);
        inputs.toggle_all();
        assert_eq!(inputs, names(&[]));
    }

    /// A settings file in a temp folder of `test`'s own, holding `text`.
    fn settings_file_with(test: &str, text: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("dawsome-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("dawsome/settings.json");
        fs::create_dir_all(file.parent().expect("a folder")).expect("folder made");
        fs::write(&file, text).expect("written");
        (dir, file)
    }

    // A file this build cannot read whole, as a newer build may write it: its `midi_inputs` is
    // the default, and the keys this build does not know survive the next save.
    #[test]
    fn a_value_this_build_cannot_read_keeps_the_other_keys() {
        let (dir, file) =
            settings_file_with("settings-newer", r#"{"midi_inputs":"some","theme":"dark"}"#);
        let mut settings = Settings::load(Some(&file));
        assert_eq!(
            settings.midi_inputs,
            MidiInputs::none(),
            "a choice was held: none plays, as before the first-run rule"
        );
        settings.midi_inputs = MidiInputs::All;
        settings.save(&file).expect("saves");
        let saved: Value =
            serde_json::from_str(&fs::read_to_string(&file).expect("reads")).expect("parses");
        assert_eq!(
            saved,
            serde_json::json!({"midi_inputs": "all", "theme": "dark"})
        );
        fs::remove_dir_all(&dir).expect("removed");
    }

    // A file that is no JSON object (a hand edit gone wrong) is not overwritten: a save moves
    // it to settings.json.bak first, and while that is taken it saves nothing.
    #[test]
    fn a_file_that_is_no_json_object_is_kept_aside_before_a_save() {
        let broken = r#"{"midi_inputs": ["Port A",}"#;
        let (dir, file) = settings_file_with("settings-broken", broken);
        let backup = dir.join("dawsome/settings.json.bak");
        let mut settings = Settings::load(Some(&file));
        assert_eq!(settings, Settings::default());
        settings.midi_inputs = MidiInputs::All;
        settings.save(&file).expect("saves");
        assert_eq!(fs::read_to_string(&backup).expect("kept aside"), broken);
        assert_eq!(Settings::load(Some(&file)).midi_inputs, MidiInputs::All);
        fs::write(&file, "not json").expect("written");
        assert!(settings.save(&file).is_err(), "the copy's name is taken");
        assert_eq!(fs::read_to_string(&file).expect("reads"), "not json");
        assert_eq!(fs::read_to_string(&backup).expect("reads"), broken);
        fs::remove_dir_all(&dir).expect("removed");
    }

    // A first start (nothing saved) opens the Library, the rack, the playlist and the mixer,
    // maximized over a 1280 x 800 window; a saved layout opens as it closed; one naming no panel
    // this build knows opens the rack, and one too small to use opens 1280 x 800. And
    // the Settings window is kept out of the layout, and "settings" an earlier build saved
    // opens nothing.
    #[test]
    fn the_window_opens_as_it_closed_or_as_a_first_start() {
        let first = start_window(None, crate::zoom::Zoom::DEFAULT);
        assert_eq!(
            first,
            StartWindow {
                panels: Panels::FIRST_START,
                size: Size::new(1280.0, 800.0),
                maximized: true,
            }
        );
        let mut mixer = Panels::NONE;
        mixer.set(Panel::Mixer, true);
        mixer.set(Panel::PianoRoll, true);
        let saved = WindowLayout::of(mixer, Size::new(1100.0, 700.0), false);
        assert_eq!(saved.panels, ["piano-roll", "mixer"]);
        assert_eq!(
            start_window(Some(&saved), crate::zoom::Zoom::DEFAULT),
            StartWindow {
                panels: mixer,
                size: Size::new(1100.0, 700.0),
                maximized: false,
            }
        );
        let unknown = WindowLayout {
            panels: vec!["timeline".to_owned()],
            width: 10.0,
            height: f32::NAN,
            maximized: true,
            popped: Vec::new(),
        };
        assert_eq!(
            start_window(Some(&unknown), crate::zoom::Zoom::DEFAULT),
            StartWindow {
                panels: Panels::default(),
                size: FIRST_START_SIZE,
                maximized: true,
            }
        );
        let mut with_settings = mixer;
        with_settings.set(Panel::Settings, true);
        let saved = WindowLayout::of(with_settings, Size::new(1100.0, 700.0), false);
        assert_eq!(saved.panels, ["piano-roll", "mixer"]);
        let earlier = WindowLayout {
            panels: vec!["rack".to_owned(), "settings".to_owned()],
            ..saved
        };
        let opened = start_window(Some(&earlier), crate::zoom::Zoom::DEFAULT).panels;
        assert!(opened.rack && !opened.settings, "{opened:?}");
        let alone = WindowLayout {
            panels: vec!["settings".to_owned()],
            ..earlier
        };
        assert_eq!(
            start_window(Some(&alone), crate::zoom::Zoom::DEFAULT).panels,
            Panels::default()
        );
    }

    // A popped panel: the layout names it under "popped" and its window's place is kept under
    // "panel_windows" by its name, each written only once there is one, so a file without
    // them (an earlier build's) reads as before and is written as it was; read back, the
    // layout opens the panel popped and its window where it was. A popped name of a panel not
    // open, or of no stacked panel, pops nothing; a "panel_windows" this build cannot read
    // keeps no place, and the keys beside it still read. A place too small for the panel's
    // window (under the roll's 608 px wide, the other panels' 480, or under the roll's least
    // height) opens at the first size: the roll at 470 or 607 px, not at 608; the playlist at 607
    // as kept. (Pins moved: the roll's least width was 480, the other panels', then 604 until
    // the player's box.)
    #[test]
    fn popped_panels_and_their_windows_read_and_write_beside_the_layout() {
        let mut panels = Panels::NONE;
        panels.set(Panel::Playlist, true);
        panels.set(Panel::PianoRoll, true);
        panels.pop_out(Panel::PianoRoll);
        let place = WindowPlace::of(Size::new(1200.0, 420.0), Some(Point::new(2000.0, 150.0)));
        let mut settings = Settings {
            midi_inputs: MidiInputs::All,
            window: Some(WindowLayout::of(panels, Size::new(1280.0, 800.0), false)),
            ..Settings::default()
        };
        settings.set_panel_window(Panel::PianoRoll, place);
        let text = serde_json::to_string(&settings).expect("writes");
        assert_eq!(
            text,
            r#"{"midi_inputs":"all","window":{"panels":["playlist","piano-roll"],"width":1280.0,"height":800.0,"maximized":false,"popped":["piano-roll"]},"panel_windows":{"piano-roll":{"width":1200.0,"height":420.0,"position":[2000.0,150.0]}}}"#
        );
        let read: Settings = serde_json::from_str(&text).expect("reads");
        assert_eq!(read, settings);
        assert_eq!(read.panel_window(Panel::PianoRoll), Some(place));
        assert_eq!(read.panel_window(Panel::Mixer), None);
        let opened = start_window(read.window.as_ref(), crate::zoom::Zoom::DEFAULT).panels;
        assert_eq!(opened, panels);
        assert_eq!(opened.stacked().collect::<Vec<_>>(), [Panel::Playlist]);
        let earlier = r#"{"midi_inputs":"all","window":{"panels":["playlist","piano-roll"],"width":1280.0,"height":800.0,"maximized":false}}"#;
        let read: Settings = serde_json::from_str(earlier).expect("reads");
        assert_eq!(
            start_window(read.window.as_ref(), crate::zoom::Zoom::DEFAULT)
                .panels
                .popped,
            crate::ui::panels::Popped::NONE
        );
        assert_eq!(serde_json::to_string(&read).expect("writes"), earlier);
        let stray = WindowLayout {
            panels: vec!["playlist".to_owned()],
            popped: vec![
                "mixer".to_owned(),
                "browser".to_owned(),
                "playlist".to_owned(),
            ],
            ..WindowLayout::of(Panels::NONE, Size::new(1280.0, 800.0), false)
        };
        let opened = start_window(Some(&stray), crate::zoom::Zoom::DEFAULT).panels;
        assert!(!opened.mixer && !opened.browser);
        assert_eq!(
            opened.popped.panels().collect::<Vec<_>>(),
            [Panel::Playlist]
        );
        let bad: Settings =
            serde_json::from_str(r#"{"midi_inputs":"all","panel_windows":"wide"}"#).expect("reads");
        assert_eq!(bad.midi_inputs, MidiInputs::All);
        assert_eq!(bad.panel_window(Panel::PianoRoll), None);
        let roll = PopOut::Panel(Panel::PianoRoll);
        for narrow in [470.0, 607.0] {
            assert_eq!(
                WindowPlace::of(Size::new(narrow, 420.0), None).size(roll),
                Size::new(1000.0, 480.0),
                "{narrow}"
            );
        }
        assert_eq!(
            WindowPlace::of(Size::new(608.0, 420.0), None).size(roll),
            Size::new(608.0, 420.0)
        );
        assert_eq!(
            WindowPlace::of(Size::new(607.0, 420.0), None).size(PopOut::Panel(Panel::Playlist)),
            Size::new(607.0, 420.0)
        );
        assert_eq!(
            WindowPlace::of(Size::new(900.0, 223.0), None).size(roll),
            Size::new(1000.0, 480.0)
        );
        assert_eq!(
            WindowPlace::of(Size::new(900.0, 224.0), None).size(roll),
            Size::new(900.0, 224.0)
        );
    }

    // The layout reads and writes beside the inputs; one this build cannot read is none, and
    // the inputs beside it still read.
    #[test]
    fn the_window_layout_reads_and_writes_beside_the_inputs() {
        let text = r#"{"midi_inputs":"all","window":{"panels":["browser","rack"],"width":1280.0,"height":800.0,"maximized":true}}"#;
        let read: Settings = serde_json::from_str(text).expect("reads");
        assert_eq!(read.midi_inputs, MidiInputs::All);
        assert_eq!(
            read.window,
            Some(WindowLayout {
                panels: vec!["browser".to_owned(), "rack".to_owned()],
                width: 1280.0,
                height: 800.0,
                maximized: true,
                popped: Vec::new(),
            })
        );
        assert_eq!(serde_json::to_string(&read).expect("writes"), text);
        let bad: Settings =
            serde_json::from_str(r#"{"midi_inputs":"all","window":"wide"}"#).expect("reads");
        assert_eq!((bad.midi_inputs, bad.window), (MidiInputs::All, None));
    }

    // The piano roll's note preview is on unless the file says false, and is written only off.
    #[test]
    fn the_note_preview_is_on_unless_switched_off() {
        let mut settings = Settings::default();
        assert!(settings.preview_notes());
        settings.set_preview_notes(false);
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"preview_notes":false}"#
        );
        settings.set_preview_notes(true);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let odd: Settings = serde_json::from_str(r#"{"preview_notes":"yes"}"#).expect("reads");
        assert!(odd.preview_notes(), "a value it cannot read is the default");
    }

    // The piano roll's zoom under "piano_roll" as "zoom", pixels per step, written only off the
    // default 16; it reads back held to 4..64 (900 is 64, 2 is 4), and a value that is no number
    // is the default, the piano roll's keys this build does not know staying as they were. A
    // file this build cannot read whole still gives its zoom.
    #[test]
    fn the_roll_zoom_is_kept_only_off_its_default() {
        let mut settings = Settings::default();
        assert_eq!(settings.roll_zoom(), 16.0);
        settings.set_roll_zoom(19.5);
        let written = serde_json::to_string(&settings).expect("writes");
        assert_eq!(written, r#"{"piano_roll":{"zoom":19.5}}"#);
        let read: Settings = serde_json::from_str(&written).expect("reads");
        assert_eq!(read.roll_zoom(), 19.5);
        settings.set_roll_zoom(16.0);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let far: Settings = serde_json::from_str(r#"{"piano_roll":{"zoom":900}}"#).expect("reads");
        let near: Settings = serde_json::from_str(r#"{"piano_roll":{"zoom":2}}"#).expect("reads");
        assert_eq!((far.roll_zoom(), near.roll_zoom()), (64.0, 4.0));
        let odd: Settings =
            serde_json::from_str(r#"{"piano_roll":{"zoom":"close","width":3}}"#).expect("reads");
        assert_eq!(odd.roll_zoom(), 16.0);
        assert_eq!(
            serde_json::to_string(&odd).expect("writes"),
            r#"{"piano_roll":{"width":3}}"#
        );
        let (dir, file) = settings_file_with(
            "roll_zoom",
            r#"{"midi_inputs":"some","piano_roll":{"zoom":40.0}}"#,
        );
        let beside = Settings::load(Some(&file));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(
            beside.roll_zoom(),
            40.0,
            "kept beside a value it cannot read"
        );
    }

    // The velocity lane's height an earlier build kept under "piano_roll" (its handle dragged
    // it to 94; or no number) is read and ignored: not written again, the piano roll's other
    // keys kept, so a section holding nothing else goes.
    #[test]
    fn a_kept_lane_height_is_read_and_not_written_again() {
        for old in [
            r#"{"piano_roll":{"lane_height":94.0}}"#,
            r#"{"piano_roll":{"lane_height":"tall"}}"#,
        ] {
            let read: Settings = serde_json::from_str(old).expect("reads");
            assert_eq!(
                serde_json::to_string(&read).expect("writes"),
                r#"{}"#,
                "{old}"
            );
        }
        let beside: Settings =
            serde_json::from_str(r#"{"piano_roll":{"lane_height":40.0,"follow":false}}"#)
                .expect("reads");
        assert!(!beside.follows(Panel::PianoRoll));
        assert_eq!(
            serde_json::to_string(&beside).expect("writes"),
            r#"{"piano_roll":{"follow":false}}"#
        );
    }

    // The Library's folded groups are written under "library" as a
    // list of names, only while one is folded; read back as a set; a value that is no list
    // folds nothing, and the Library's keys this build does not know stay.
    #[test]
    fn the_library_folds_are_kept_only_while_one_is() {
        let mut settings = Settings::default();
        assert!(settings.library_folded().is_empty());
        let folded = std::collections::BTreeSet::from([
            "Plugins".to_owned(),
            "Instrument sets/Drums".to_owned(),
        ]);
        settings.set_library_folded(&folded);
        let written = serde_json::to_string(&settings).expect("writes");
        assert_eq!(
            written,
            r#"{"library":{"folded":["Instrument sets/Drums","Plugins"]}}"#
        );
        let read: Settings = serde_json::from_str(&written).expect("reads");
        assert_eq!(read.library_folded(), folded);
        settings.set_library_folded(&std::collections::BTreeSet::new());
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let mut odd: Settings =
            serde_json::from_str(r#"{"library":{"folded":"Plugins","width":300}}"#).expect("reads");
        assert!(odd.library_folded().is_empty());
        odd.set_library_folded(&std::collections::BTreeSet::from(
            ["Starter kit".to_owned()],
        ));
        assert_eq!(
            serde_json::to_string(&odd).expect("writes"),
            r#"{"library":{"folded":["Starter kit"],"width":300}}"#
        );
    }

    // The playlist's zoom under "playlist" as "zoom", pixels per bar, written only off the
    // default 64 and beside the playlist's other keys; it reads back held to 16..256 (900 is 256,
    // 2 is 16), and a value that is no number is the default, the other keys keeping theirs.
    #[test]
    fn the_playlist_zoom_is_kept_only_off_its_default() {
        let mut settings = Settings::default();
        assert_eq!(settings.playlist_zoom(), 64.0);
        settings.set_playlist_zoom(90.5);
        settings.set_playlist_lanes(Lanes::Fixed(48.0));
        let written = serde_json::to_string(&settings).expect("writes");
        assert_eq!(written, r#"{"playlist":{"lane_height":48.0,"zoom":90.5}}"#);
        let read: Settings = serde_json::from_str(&written).expect("reads");
        assert_eq!(read.playlist_zoom(), 90.5);
        settings.set_playlist_zoom(64.0);
        settings.set_playlist_lanes(Lanes::Fit);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let read = |text: &str| -> Settings { serde_json::from_str(text).expect("reads") };
        assert_eq!(read(r#"{"playlist":{"zoom":900}}"#).playlist_zoom(), 256.0);
        assert_eq!(read(r#"{"playlist":{"zoom":2}}"#).playlist_zoom(), 16.0);
        let odd = read(r#"{"playlist":{"zoom":"close","follow":false}}"#);
        assert_eq!(odd.playlist_zoom(), 64.0);
        assert!(!odd.follows(Panel::Playlist));
    }

    // The mixer's height is written under "mixer" only when its handle left it
    // off the default (235, its compact strip's least; 225 until its route button grew to a
    // 24 px target, 310 and 400 before that); it reads back no lower than its least (235: the
    // 12 here, and the 182 a
    // divider left under the old least of 180), a value that is no number is the
    // default, and the mixer's keys this build does not know stay. The old default, 310, is a
    // kept height now, written as one. The
    // playlist's lanes fit the panel unless a height was chosen, written only then and read back
    // kept to 32..106 (32..96 until the lanes grew a tenth: 900 read back as 96); a choice
    // that is no number fits. (Resizable dividers: the mixer's height is
    // one of the kept heights, read and written through them under the same key.)
    #[test]
    fn the_mixer_height_and_the_playlist_lanes_are_kept_only_off_their_defaults() {
        let mixer = |height: f32| Kept {
            mixer: Some(height),
            ..Kept::default()
        };
        let mut settings = Settings::default();
        assert_eq!(settings.kept_heights().mixer_height(), 235.0);
        assert_eq!(settings.playlist_lanes(), Lanes::Fit);
        settings.set_kept_heights(&mixer(312.0));
        settings.set_playlist_lanes(Lanes::Fixed(64.0));
        let written = serde_json::to_string(&settings).expect("writes");
        assert_eq!(
            written,
            r#"{"playlist":{"lane_height":64.0},"mixer":{"height":312.0}}"#
        );
        let read: Settings = serde_json::from_str(&written).expect("reads");
        assert_eq!(read.kept_heights().mixer_height(), 312.0);
        assert_eq!(read.playlist_lanes(), Lanes::Fixed(64.0));
        settings.set_kept_heights(&mixer(310.0));
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"playlist":{"lane_height":64.0},"mixer":{"height":310.0}}"#
        );
        settings.set_kept_heights(&mixer(235.0));
        settings.set_playlist_lanes(Lanes::Fit);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let odd: Settings = serde_json::from_str(
            r#"{"mixer":{"height":12,"skin":"dark"},"playlist":{"lane_height":900}}"#,
        )
        .expect("reads");
        assert_eq!(odd.kept_heights().mixer_height(), 235.0);
        assert_eq!(odd.playlist_lanes(), Lanes::Fixed(106.0));
        let owners: Settings =
            serde_json::from_str(r#"{"mixer":{"height":182.07361}}"#).expect("reads");
        assert_eq!(owners.kept_heights().mixer_height(), 235.0);
        let between: Settings =
            serde_json::from_str(r#"{"mixer":{"height":260.5}}"#).expect("reads");
        assert_eq!(between.kept_heights().mixer_height(), 260.5);
        let mut odd: Settings = serde_json::from_str(
            r#"{"mixer":{"height":"tall","skin":"dark"},"playlist":{"lane_height":"x"}}"#,
        )
        .expect("reads");
        assert_eq!(odd.kept_heights().mixer_height(), 235.0);
        assert_eq!(odd.playlist_lanes(), Lanes::Fit);
        odd.set_kept_heights(&mixer(350.0));
        assert_eq!(
            serde_json::to_string(&odd).expect("writes"),
            r#"{"mixer":{"height":350.0,"skin":"dark"}}"#
        );
    }

    // Resizable dividers: the heights the dividers left are written in each panel's own
    // section, the rack's under "rack", the piano roll's under "piano_roll", the mixer's as
    // before, only once kept (none is written as nothing), and read back as written; a value
    // that is no number, or under nothing, keeps none or none less than nothing, and the
    // sections' keys this build does not know stay. (Pin moved: the lane height an earlier
    // build wrote beside the roll's height is read and no longer written back.)
    #[test]
    fn the_kept_panel_heights_round_trip_and_only_once_kept() {
        let kept = Kept {
            rack: Some(150.0),
            piano_roll: Some(264.0),
            mixer: Some(420.0),
        };
        let mut settings = Settings::default();
        assert_eq!(settings.kept_heights(), Kept::default());
        settings.set_kept_heights(&kept);
        let written = serde_json::to_string(&settings).expect("writes");
        assert_eq!(
            written,
            r#"{"rack":{"height":150.0},"piano_roll":{"height":264.0},"mixer":{"height":420.0}}"#
        );
        let read: Settings = serde_json::from_str(&written).expect("reads");
        assert_eq!(read.kept_heights(), kept);
        settings.set_kept_heights(&Kept::default());
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let mut odd: Settings = serde_json::from_str(
            r#"{"rack":{"height":"tall","rows":3},"piano_roll":{"height":-5,"lane_height":96}}"#,
        )
        .expect("reads");
        assert_eq!(
            odd.kept_heights(),
            Kept {
                piano_roll: Some(0.0),
                ..Kept::default()
            }
        );
        odd.set_kept_heights(&Kept {
            rack: Some(100.0),
            ..Kept::default()
        });
        assert_eq!(
            serde_json::to_string(&odd).expect("writes"),
            r#"{"rack":{"height":100.0,"rows":3}}"#
        );
    }

    // The roll player's Loop: on unless switched off, written only off, under "piano_roll"
    // beside Follow; a value that is no switch reads as on.
    #[test]
    fn the_roll_player_loops_unless_switched_off() {
        let mut settings = Settings::default();
        assert!(settings.loops_roll_player());
        settings.set_loops_roll_player(false);
        settings.set_follows(Panel::PianoRoll, false);
        let written = serde_json::to_string(&settings).expect("writes");
        assert_eq!(
            written,
            r#"{"piano_roll":{"follow":false,"loop_player":false}}"#
        );
        let read: Settings = serde_json::from_str(&written).expect("reads");
        assert!(!read.loops_roll_player());
        settings.set_loops_roll_player(true);
        settings.set_follows(Panel::PianoRoll, true);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let odd: Settings =
            serde_json::from_str(r#"{"piano_roll":{"loop_player":"often"}}"#).expect("reads");
        assert!(odd.loops_roll_player());
    }

    // The piano roll follows the playhead unless switched off, written only off, beside
    // its zoom. (Pin moved: the playlist has a switch of its own since; the mixer
    // has none. Pin moved: beside the zoom, the lane's height no longer being kept.)
    #[test]
    fn the_piano_roll_follows_unless_switched_off() {
        let mut settings = Settings::default();
        assert!(settings.follows(Panel::PianoRoll));
        settings.set_follows(Panel::PianoRoll, false);
        settings.set_roll_zoom(32.0);
        let written = serde_json::to_string(&settings).expect("writes");
        assert_eq!(written, r#"{"piano_roll":{"zoom":32.0,"follow":false}}"#);
        let read: Settings = serde_json::from_str(&written).expect("reads");
        assert!(!read.follows(Panel::PianoRoll));
        settings.set_follows(Panel::PianoRoll, true);
        settings.set_roll_zoom(16.0);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        assert!(!settings.follows(Panel::Mixer));
        // The playlist's switch, apart from the roll's.
        settings.set_follows(Panel::Playlist, false);
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"playlist":{"follow":false}}"#
        );
        assert!(settings.follows(Panel::PianoRoll) && !settings.follows(Panel::Playlist));
    }

    // The output device chosen is written by name, only when one is; the system default
    // writes nothing; it loads back from a saved file, survives a value of another key this
    // build cannot read, and a value it cannot read itself is the default.
    #[test]
    fn the_audio_output_reads_and_writes_by_name() {
        let mut settings = Settings::default();
        assert_eq!(settings.audio_output(), None);
        settings.set_audio_output(Some("USB Audio Analog Stereo".to_owned()));
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"audio_output":"USB Audio Analog Stereo"}"#
        );
        let (dir, file) = settings_file_with("settings-audio", "{}");
        settings.save(&file).expect("saves");
        assert_eq!(Settings::load(Some(&file)), settings);
        fs::write(
            &file,
            r#"{"midi_inputs":"some","audio_output":"USB Audio Analog Stereo"}"#,
        )
        .expect("written");
        assert_eq!(
            Settings::load(Some(&file)).audio_output(),
            Some("USB Audio Analog Stereo")
        );
        fs::remove_dir_all(&dir).expect("removed");
        settings.set_audio_output(None);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let odd: Settings = serde_json::from_str(r#"{"audio_output":3}"#).expect("reads");
        assert_eq!(
            odd.audio_output(),
            None,
            "a value it cannot read is the default"
        );
    }

    // A sound server's sink is kept by "sink:" and its node name, with the name it was shown
    // by beside it; both load back, through the lenient reader too; a device kept by its name
    // writes no second name; the system default writes neither.
    #[test]
    fn a_sink_is_kept_by_its_node_and_named_as_it_was_shown() {
        let node = "sink:alsa_output.usb-SteelSeries_Arctis_Nova_7-00.analog-stereo";
        let mut settings = Settings::default();
        settings.choose_audio_output(
            Some(node.to_owned()),
            Some("Arctis Nova 7 Analog Stereo".to_owned()),
        );
        let written = concat!(
            r#"{"audio_output":"sink:alsa_output.usb-SteelSeries_Arctis_Nova_7-00"#,
            r#".analog-stereo","audio_output_name":"Arctis Nova 7 Analog Stereo"}"#
        );
        assert_eq!(serde_json::to_string(&settings).expect("writes"), written);
        let (dir, file) = settings_file_with("settings-sink", "{}");
        settings.save(&file).expect("saves");
        assert_eq!(Settings::load(Some(&file)), settings);
        let lenient = written.replacen('{', r#"{"midi_inputs":"some","#, 1);
        fs::write(&file, lenient).expect("written");
        let loaded = Settings::load(Some(&file));
        assert_eq!(
            (loaded.audio_output(), loaded.audio_output_name()),
            (Some(node), Some("Arctis Nova 7 Analog Stereo"))
        );
        fs::remove_dir_all(&dir).expect("removed");
        settings.choose_audio_output(Some("Speakers".to_owned()), Some("Speakers".to_owned()));
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"audio_output":"Speakers"}"#
        );
        settings.choose_audio_output(None, Some("System default".to_owned()));
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
    }

    // The input device new input channels take: by name, written only when chosen, read back,
    // and a value it cannot read is the default (the system's input).
    #[test]
    fn the_audio_input_reads_and_writes_by_name() {
        let mut settings = Settings::default();
        assert_eq!(settings.audio_input(), None);
        settings.set_audio_input(Some("USB Audio Line Input".to_owned()));
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"audio_input":"USB Audio Line Input"}"#
        );
        let (dir, file) = settings_file_with("settings-audio-input", "{}");
        settings.save(&file).expect("saves");
        assert_eq!(Settings::load(Some(&file)), settings);
        fs::write(
            &file,
            r#"{"midi_inputs":"some","audio_input":"USB Audio Line Input"}"#,
        )
        .expect("written");
        assert_eq!(
            Settings::load(Some(&file)).audio_input(),
            Some("USB Audio Line Input"),
            "kept beside a value it cannot read"
        );
        fs::remove_dir_all(&dir).expect("removed");
        let odd: Settings = serde_json::from_str(r#"{"audio_input":[1]}"#).expect("reads");
        assert_eq!(odd.audio_input(), None);
    }

    // A saved size past any screen (a hand edit, a corrupt file) opens
    // within the largest a window takes, 7680 × 4320, each side on its own; a size that fits
    // is kept. Once open, a window larger than its monitor is fitted to it.
    #[test]
    fn a_saved_size_past_any_screen_is_bounded_and_fitted_to_the_monitor() {
        let huge = WindowLayout {
            panels: vec!["rack".to_owned()],
            width: 1e9,
            height: 900.0,
            maximized: false,
            popped: Vec::new(),
        };
        assert_eq!(
            start_window(Some(&huge), crate::zoom::Zoom::DEFAULT).size,
            Size::new(7680.0, 900.0)
        );
        let tall = WindowLayout {
            height: f32::MAX,
            ..huge.clone()
        };
        assert_eq!(
            start_window(Some(&tall), crate::zoom::Zoom::DEFAULT).size,
            Size::new(7680.0, 4320.0)
        );
        let monitor = Size::new(1920.0, 1080.0);
        assert_eq!(
            fit_to_monitor(Size::new(7680.0, 900.0), monitor),
            Some(Size::new(1920.0, 900.0))
        );
        assert_eq!(fit_to_monitor(Size::new(1280.0, 800.0), monitor), None);
        assert_eq!(fit_to_monitor(Size::new(1920.0, 1080.0), monitor), None);
    }

    // The instrument window opens where it last closed: its size and position read back, the
    // position none where the system gives a window none (Wayland). A size smaller than the
    // window's least (420 x 300) or not a number opens at its first size, 560 x 420; one past
    // any screen within 7680 x 4320, each side on its own; a position not a number is the
    // system's choice. A first start has no place saved and opens at the first size.
    #[test]
    fn the_instrument_windows_place_reads_back_and_is_bounded() {
        let saved: Settings = serde_json::from_str(
            r#"{"midi_inputs":[],"instrument_window":{"width":640.0,"height":480.0,"position":[100.0,-20.0]}}"#,
        )
        .expect("reads");
        let place = saved.instrument_window.expect("a place");
        assert_eq!(place.size(PopOut::Instrument), Size::new(640.0, 480.0));
        assert_eq!(place.position(), Some(Point::new(100.0, -20.0)));
        assert_eq!(
            serde_json::to_string(&saved).expect("writes"),
            // The empty list an earlier build wrote is no choice of inputs, so it is not
            // written back.
            r#"{"instrument_window":{"width":640.0,"height":480.0,"position":[100.0,-20.0]}}"#
        );
        let wayland = WindowPlace::of(Size::new(600.0, 400.0), None);
        assert_eq!(
            serde_json::to_string(&wayland).expect("writes"),
            r#"{"width":600.0,"height":400.0}"#
        );
        assert_eq!(wayland.position(), None);
        let small = WindowPlace::of(Size::new(419.0, 400.0), None);
        assert_eq!(small.size(PopOut::Instrument), Size::new(560.0, 420.0));
        let odd = WindowPlace {
            width: f32::NAN,
            height: 400.0,
            position: Some((f32::INFINITY, 0.0)),
        };
        assert_eq!(odd.size(PopOut::Instrument), Size::new(560.0, 420.0));
        assert_eq!(odd.position(), None);
        let huge = WindowPlace::of(Size::new(1e9, 500.0), Some(Point::new(0.0, 0.0)));
        assert_eq!(huge.size(PopOut::Instrument), Size::new(7680.0, 500.0));
        let first = WindowPlace::first(PopOut::Instrument);
        assert_eq!(first.size(PopOut::Instrument), Size::new(560.0, 420.0));
        assert_eq!(first.position(), None);
        let unreadable: Settings =
            serde_json::from_str(r#"{"instrument_window":"left"}"#).expect("reads");
        assert_eq!(
            unreadable.instrument_window, None,
            "a value it cannot read is the default"
        );
    }

    // The keyboard plays notes unless the file says false, and plays the piano row
    // unless it names the two rows; each is written back as read, the switch only off, an id this
    // build does not know plays the piano row and is written back, and a value it cannot read
    // is the default without the other keys losing theirs.
    #[test]
    fn the_keyboard_plays_the_piano_row_unless_the_file_says_otherwise() {
        let mut settings = Settings::default();
        assert!(settings.keyboard_plays_notes());
        assert_eq!(settings.note_layout(), NoteLayout::Piano);
        settings.set_keyboard_plays_notes(false);
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"keyboard_plays_notes":false}"#
        );
        settings.set_keyboard_plays_notes(true);
        assert_eq!(serde_json::to_string(&settings).expect("writes"), r#"{}"#);
        let text = r#"{"keyboard_plays_notes":false,"note_layout":"two-rows"}"#;
        let read: Settings = serde_json::from_str(text).expect("reads");
        assert!(!read.keyboard_plays_notes());
        assert_eq!(read.note_layout(), NoteLayout::TwoRows);
        assert_eq!(serde_json::to_string(&read).expect("writes"), text);
        let newer: Settings =
            serde_json::from_str(r#"{"note_layout":"isomorphic"}"#).expect("reads");
        assert_eq!(newer.note_layout(), NoteLayout::Piano);
        assert_eq!(
            serde_json::to_string(&newer).expect("writes"),
            r#"{"note_layout":"isomorphic"}"#
        );
        let (dir, file) = settings_file_with(
            "settings-keyboard",
            r#"{"midi_inputs":"some","keyboard_plays_notes":false,"note_layout":"two-rows"}"#,
        );
        let loaded = Settings::load(Some(&file));
        assert!(!loaded.keyboard_plays_notes());
        assert_eq!(loaded.note_layout(), NoteLayout::TwoRows);
        let odd: Settings =
            serde_json::from_str(r#"{"keyboard_plays_notes":"yes","note_layout":3}"#)
                .expect("reads");
        assert!(odd.keyboard_plays_notes());
        assert_eq!(odd.note_layout(), NoteLayout::Piano);
        fs::remove_dir_all(&dir).expect("removed");
    }

    // The shortcuts bound otherwise are written under `keys` by action name; the
    // defaults write nothing; a name this build does not know is kept through a rebind and a
    // reset; a value that is no map is the default, the other keys keeping theirs; the layout
    // chosen is written only when not the piano row.
    #[test]
    fn rebound_keys_are_kept_by_name_and_unknown_names_survive() {
        use crate::keys::{Action, Chord};
        let mut settings: Settings =
            serde_json::from_str(r#"{"keys":{"teleport":"Ctrl+K"}}"#).expect("reads");
        assert_eq!(
            settings.keys(),
            Keys::default(),
            "an unknown name does nothing"
        );
        let mut keys = settings.keys();
        keys.bind(Action::ToggleMode, Chord::parse("Ctrl+M").expect("a chord"));
        settings.set_keys(&keys);
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"keys":{"mode":"Ctrl+M","teleport":"Ctrl+K"}}"#
        );
        let read: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).expect("writes"))
                .expect("reads");
        assert_eq!(read.keys(), keys);
        settings.set_keys(&Keys::default());
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"keys":{"teleport":"Ctrl+K"}}"#
        );
        let (dir, file) = settings_file_with(
            "settings-keys",
            r#"{"midi_inputs":"some","keys":{"mode":"Ctrl+M"}}"#,
        );
        assert_eq!(
            Settings::load(Some(&file)).keys().first(Action::ToggleMode),
            "Ctrl+M"
        );
        let odd: Settings = serde_json::from_str(r#"{"keys":"all"}"#).expect("reads");
        assert_eq!(odd.keys(), Keys::default());
        settings.set_note_layout(NoteLayout::TwoRows);
        assert_eq!(settings.note_layout(), NoteLayout::TwoRows);
        settings.set_note_layout(NoteLayout::Piano);
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"keys":{"teleport":"Ctrl+K"}}"#
        );
        fs::remove_dir_all(&dir).expect("removed");
    }

    /// What `file` holds, read as JSON.
    fn written(file: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(file).expect("written")).expect("JSON")
    }

    // A value under `keys` that is no string (a list, as a later build might
    // write one) costs that entry alone: the others bind, and the file is written back with it
    // as it was. A rebind replaces the names this build knows and keeps the rest.
    #[test]
    fn a_keys_value_that_is_no_string_costs_that_entry_alone() {
        use crate::keys::{Action, Chord};
        let text = r#"{"keys":{"later":["Ctrl+K"],"mode":"Ctrl+M","undo":42}}"#;
        let (dir, file) = settings_file_with("settings-keys-odd", text);
        let mut settings = Settings::load(Some(&file));
        let mut keys = settings.keys();
        assert_eq!(keys.first(Action::ToggleMode), "Ctrl+M");
        assert_eq!(keys.first(Action::Undo), "Ctrl+Z", "a number binds nothing");
        settings.save(&file).expect("saves");
        assert_eq!(
            written(&file),
            serde_json::json!({"keys": {"later": ["Ctrl+K"], "mode": "Ctrl+M", "undo": 42}})
        );
        keys.bind(Action::Save, Chord::parse("Ctrl+W").expect("a chord"));
        settings.set_keys(&keys);
        assert_eq!(
            serde_json::to_string(&settings).expect("writes"),
            r#"{"keys":{"later":["Ctrl+K"],"mode":"Ctrl+M","save":"Ctrl+W"}}"#
        );
        fs::remove_dir_all(&dir).expect("removed");
    }

    // A chord on a key that types a letter outside ASCII is written as typed and
    // loads back unchanged: Ctrl+ß (a German keyboard's key right of 0) is still Save's after
    // the file is saved and read again.
    #[test]
    fn a_chord_on_a_key_outside_ascii_loads_back_unchanged() {
        use crate::keys::{Action, Chord};
        use iced::keyboard::{Key, Modifiers};
        let (dir, file) = settings_file_with("settings-keys-sharp-s", "{}");
        let mut settings = Settings::load(Some(&file));
        let mut keys = settings.keys();
        let sharp = Chord::of(Key::Character("ß"), Modifiers::CTRL).expect("a chord");
        keys.bind(Action::Save, sharp);
        settings.set_keys(&keys);
        settings.save(&file).expect("saves");
        assert_eq!(
            written(&file),
            serde_json::json!({"keys": {"save": "Ctrl+ß"}})
        );
        let read = Settings::load(Some(&file)).keys();
        assert_eq!(read, keys);
        assert_eq!(
            read.action_of(Key::Character("ß"), Modifiers::CTRL, false),
            Some(Action::Save)
        );
        fs::remove_dir_all(&dir).expect("removed");
    }

    // The keyboard's first-run note, once put away, is written so and read back; the
    // notes this build does not know stay; nothing is written before.
    #[test]
    fn the_keyboard_note_put_away_is_kept() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"callouts":{"later":true}}"#).expect("reads");
        assert!(!settings.keyboard_callout_shown());
        settings.put_away_keyboard_callout();
        let text = serde_json::to_string(&settings).expect("writes");
        assert_eq!(text, r#"{"callouts":{"keyboard_shown":true,"later":true}}"#);
        let read: Settings = serde_json::from_str(&text).expect("reads");
        assert!(read.keyboard_callout_shown());
        assert_eq!(
            serde_json::to_string(&Settings::default()).expect("writes"),
            r#"{}"#
        );
        let odd: Settings = serde_json::from_str(r#"{"callouts":"seen"}"#).expect("reads");
        assert!(!odd.keyboard_callout_shown());
    }

    #[test]
    fn a_saved_file_loads_back_and_a_missing_one_is_the_default() {
        let dir = std::env::temp_dir().join(format!("dawsome-settings-{}", std::process::id()));
        let file = dir.join("dawsome/settings.json");
        let mut settings = Settings::load(Some(&file));
        assert_eq!(settings, Settings::default());
        settings.midi_inputs = MidiInputs::All;
        settings.save(&file).expect("saves");
        assert_eq!(Settings::load(Some(&file)), settings);
        fs::remove_dir_all(&dir).expect("removed");
    }

    // A missing file is a first start's settings; a file with the window kept, as every install
    // whose window has closed once holds, is not, and its Library folds what it says: nothing.
    #[test]
    fn a_missing_file_is_a_first_start_and_a_kept_window_is_not() {
        let dir = std::env::temp_dir().join(format!("dawsome-first-start-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("dawsome/settings.json");
        assert!(Settings::load(Some(&file)).first_start());
        let closed_once = Settings {
            window: Some(WindowLayout::of(
                Panels::FIRST_START,
                FIRST_START_SIZE,
                true,
            )),
            ..Settings::default()
        };
        closed_once.save(&file).expect("saves");
        let existing = Settings::load(Some(&file));
        assert!(!existing.first_start());
        assert!(existing.library_folded().is_empty());
        fs::remove_dir_all(&dir).expect("removed");
    }
}
