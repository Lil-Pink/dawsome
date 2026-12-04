//! Command-line flags.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::time::Duration;

use dawsome_engine::project::{ChannelId, EffectId, ProcessorOwner, SAMPLE_RATE_RANGE};
use dawsome_host_clap::catalogue::PluginKind;
use dawsome_media::BitDepth;
use iced::{Point, Size};
use thiserror::Error;

use crate::headless::{ScreenshotRequest, Script, ShotWindow};
use crate::play_to::{PlayTo, RecordSource};
use crate::ui::layout::DEFAULT_WINDOW_SIZE;
use crate::ui::palette::{Rgb, ThemeId};
use crate::ui::panels::{Panel, Panels, Popped};
use crate::ui::scale::ScaleMode;
use crate::zoom::Zoom;

/// Shown after any flag error.
pub const USAGE: &str = "usage: dawsome-app [[--load] <project.dawsome|project.json>]
                   [--window-size <W>x<H>] [--window-position <X>,<Y>]
                   [--panels <list>] [--pop-out <list>] [--song] [--device-rate <Hz>]
                   [--plugin-path <dir>].. [--cache <file>] [--stream-threshold <frames>]
                   [--browser-root <dir>] [--cache-dir <dir>] [--vst3-preset-path <dir>]...
                   [--midi-ports none|<names>]
                   [--midi-out-ports none|<names>]
                   [--screenshot <out.png> --screenshot-after <ms>
                   [--screenshot-window main|instrument|settings|help|meters|params
                                        |sample-editor|jam|rack|playlist|piano-roll|mixer]
                   [--screenshot-every <ms>] [--dump-layout <file.json>]]
                   [--quit-after <ms>] [--null-output] [--rehearse <events.json>]
                   [--zoom <percent>] [--theme graphite|slate|gilt|garnet|fjord]
                   [--accent <#RRGGBB>] [--note-color <#RRGGBB>] [--roll-scale <scale>]
                   [--chord-window] [--arpeggiate-window] [--strum-window] [--notes-menu]
                   [--open-picker instrument|effect] [--dump-picker <file>]
                   [--open-plugin channel:<id>|effect:<id>]
                   [--open-params channel:<id>|effect:<id>] [--dump-params <file>]
                   [--open-presets channel:<id>|effect:<id> [--preset-filter <text>]]
                   [--load-preset <slot>:<category>/<name>] [--dump-presets <file>]
                   [--play | --play-roll] [--stats]
                   [--open-adder] [--hints on|off] [--open-instrument channel:<id>]
                   [--library-preview <set.sfz>] [--show export|export-report|edit-menu
                          |help[:<n>]|jam|jam-window|meters]
                   [--settings-page general|keys|theme|music] [--callouts on|off] [--scroll end]
                   [--time-signature <beats>/<note>]
                   [--pattern-time-signature <id>:<beats>/<note>]
                   [--signature-change <tick>:<beats>/<note>]...
                   [--drag-over channel:<id>] [--channel-menu channel:<id>] [--select-clip clip:<id>]
                   [--clip-properties clip:<id>]
                   [--curve-menu automation:<id>] [--slot-menu insert:<id>,slot:<n>]
                   [--library-menu device:<port>] [--midi-monitor <port>] [--drop-monitor]
                   [--key-monitor]
                   [--open-sample-editor channel:<id>|clip:<id>
                   [--sample-editor-select <from>-<to>] [--sample-editor-size <W>x<H>]]
       dawsome-app --list-instruments
       dawsome-app --list-plugin-folders
       dawsome-app --list-help
       dawsome-app --list-outputs
       dawsome-app --version
       dawsome-app --help
       dawsome-app --load <project> --play-to <out.wav|out.mp3> [--song] [--bars N]
                   [--bits 16|24|32f] [--plugin-path <dir>].. [--cache <file>]
                   [--stream-threshold <frames>] [--record master [--count-in 0|1]]
                   [--midi-events <file.json> [--open-instrument channel:<id>]
                   [--library-preview <set.sfz>]]
                   [--record notes [--count-in 0|1] [--quantize on|off]]
                   [--dump-notes-at <call>] [--cache-dir <dir>] [--save-to <project.json>]
                   [--midi-out-log <file.json>]
  --panels       the panels open at start, comma-separated: rack, playlist, piano-roll,
                 mixer, browser (the Library), settings (the Settings window), meters (the
                 Meters window) (default rack)
  --pop-out      these of the stacked panels (rack, playlist, piano-roll, mixer),
                 comma-separated, open at start popped out of the main window, each in a
                 window of its own
  --load         the project to open, as when it is given alone
  --window-size  the main window's size at start, in logical pixels (default 1000x560); in a
                 scripted run the Settings window's size too, over the share of the main
                 window's it opens at otherwise (0.47 of its width, 0.67 of its height)
  --window-position  where the main window opens, its top-left corner in the desktop's
                 logical pixels, e.g. 3264,0 for a screen right of others; X11 only (and
                 Windows): Wayland lets no app choose its monitor, so there it is ignored with
                 a line on stderr
  --screenshot   (a scripted window) save a PNG of the main window, or of the one
                 --screenshot-window names, --screenshot-after <ms> after start; with
                 --screenshot-every <ms>, again that often, each to <stem>-NNN.png beside it
  --dump-layout  with --screenshot: as the shot is taken, write where the shot window's text
                 and controls lie, in its logical pixels, as JSON (each text's box and its
                 measured width, each control's rect), which tests/scripts/layout_bounds.py
                 checks
  --zoom         (a scripted window) every window at this zoom, a percentage on the Settings
                 stepper's stops (50 to 200 in tens, and 75, 125, 175), for the run alone: the
                 settings file is never written; --window-size stays the window's own size,
                 which the system's pixels are this zoom times
  --theme        (a scripted window) every window in this theme, as Settings → Theme offers
                 them, for the run alone: the settings file is never written; the accent is
                 the theme's own unless the settings' Lock keeps the user's (or --accent)
  --accent       (a scripted window) every window's accent this colour, #RRGGBB (the # may be
                 left off), as Settings → Theme → Accent sets it, for the run alone: the
                 settings file is never written
  --note-color   (a scripted window) the piano roll's notes and their velocity stems this
                 colour, #RRGGBB, as Settings → Theme → Piano roll notes sets it, for the run
                 alone: the settings file is never written
  --roll-scale   (a scripted window) the piano roll's scale at start, as its Scale chooser
                 chooses it: its name, a hyphen for each space (minor-pentatonic), or off
  --chord-window (a scripted window) the piano roll's Chord window open at start, on the
                 selected channel's notes, with its first choice (in the key, a triad)
  --arpeggiate-window (a scripted window) the piano roll's Arpeggiate window open at
                 start, on the selected channel's notes, with its first choice (Up, 1/16, 50 %)
  --strum-window (a scripted window) the piano roll's Strum window open at start, on the
                 selected channel's notes, with its first choice (Low to high, 4 ticks)
  --notes-menu   (a scripted window) the piano roll's notes menu open at start, under its
                 strip's Notes button
  --quit-after   (a scripted window) close the window this many milliseconds after start
  --midi-ports   list these MIDI input ports, comma-separated, or none, in place of the
                 system's, and connect nothing (a headless check)
  --midi-out-ports  list these MIDI output ports, comma-separated, or none, in place of the
                 system's for the MIDI outs, and open none: what they are sent is kept in
                 memory (a headless check)
  --browser-root the one folder the Library lists, open (instead of the project folder,
                 Music and the folders added)
  --stream-threshold  audio clip files longer than this many frames stream from disk
                 (default 30 seconds of frames)
  --record       with --play-to: record the master into samples/rec-NNNN.wav beside the
                 project while it plays (input has no device offline), after one bar of
                 count-in unless --count-in 0; the recording becomes a clip. `notes` records
                 the notes --midi-events plays into the first pattern instead, quantized to
                 a step unless --quantize off
  --midi-events  with --play-to: play these MIDI messages, each before the 512-frame call
                 the file times it for, as a device's would arrive, from the port it names
                 when it names one (projects without plugins)
  --midi-out-log  with --play-to: write the messages the input channels' MIDI outs send, as
                 JSON (dawsome render's log): each with its output frame, rack channel and
                 bytes, then the note ons dropped and note offs lost; the render ends with
                 Stop. No MIDI port is opened (projects without plugins)
  --dump-notes-at  with --play-to: once this many 512-frame calls have played, print the
                 pattern's notes (the take's, else the one played) as one JSON line,
                 {\"call\":N,\"notes\":[...]}: what a take of notes has written by then
  --null-output  (a scripted window) play through no device: a thread calls the player in
                 real time and drops what it plays
  --rehearse     (a scripted window) Record armed, no count-in, Play from the file's \"from\" tick
                 (song mode, with --song), the file's MIDI messages (--midi-events' format) played
                 by the wall clock: a take filmed with --screenshot-every <ms> (each shot
                 <stem>-NNN.png)
  --cache-dir    keep stretched audio clips here (default: dawsome/stretch in the user's cache
                 folder for the window and --play-to, as dawsome render; in memory only for
                 scripted runs)
  --vst3-preset-path  list VST3 preset files from this folder (which holds
                 <vendor>/<plugin name>/) instead of the standard ones; repeatable
  --save-to      with --play-to: write the project, with what the render added, there
  --load-preset  load a preset into a plugin as the window does (one undo step), a CLAP
                 plugin's own or a VST3 .vstpreset file, given as channel:<id>:<category>/<name>
                 or effect:<id>:<category>/<name>, the category as the preset list heads it
                 with / for ›: with --play-to before
                 playing (warning and failing when the plugin did not take it), else in the
                 window once the plugin's preset list is open
  --song         start in song mode: play the playlist instead of the first pattern
  --device-rate  open the audio device at this rate, resampling when it is not the project's
  --play-to      play the project into a WAV file instead of the audio device, with no window
  --bars N       bars to play, counted as played: loop and song-end wraps count (default 1);
                 bars of the project's time signature
  --bits         the WAV sample format of --play-to (default 32f); an .mp3 output is 320 kbps
  --plugin-path  look for CLAP and VST3 plugins here instead of the standard folders
                 (~/.clap and /usr/lib/clap, ~/.vst3 and /usr/lib/vst3 among others;
                 %COMMONPROGRAMFILES%\\CLAP, %COMMONPROGRAMFILES%\\VST3 and their
                 %LOCALAPPDATA%\\Programs\\Common folders on Windows), $CLAP_PATH,
                 $VST3_PATH and the plugins bundled with the program (plugins/ beside it, or
                 lib/dawsome/clap under its install prefix) (repeatable)
  --cache        the plugin catalogue (default: dawsome/clap-catalogue.json in the user's
                 cache folder)
  --open-picker  open the plugin picker at start (a headless check)
  --dump-picker  write the picker's rows, in the order drawn, to a file (a headless check)
  --open-plugin  open a plugin channel's or effect's window at start (a headless check); one
                 without a window of its own opens the parameter window
  --open-params  open a plugin channel's or effect's parameter window at start, as its menu's
                 Parameters… does (a headless check)
  --open-presets  open a plugin channel's or effect's parameter window at start on its
                 Presets page, as its menu's Presets… does (a headless check)
  --preset-filter  with --open-presets: type this in the Presets page's filter box
  --dump-presets  with --quit-after: as the run quits, write the Presets page of the parameter
                 window's plugin (or --load-preset's) to a file: its list as shown (or what
                 it says in place of one), its footer, the marked preset, the undo steps and
                 the notice (a headless check)
  --dump-params  write the parameter window --open-plugin or --open-params opens to a file: its
                 title, then each row's name, a tab and its value's text (a headless check)
  --play         start playing at start (a headless check)
  --play-roll    play the piano roll's channel of its pattern at start, as the roll's Play
                 does (a headless check)
  --list-instruments  print the instrument sets and shipped folders of sounds the Library
                 finds, a line each, and open no window (a headless check of an install)
  --list-help    print the folder the Help window reads its pictures from, then each picture
                 its guide names, found there or missing, and open no window (a headless check
                 of an install)
  --list-plugin-folders  print the folders plugins are looked for in without --plugin-path,
                 a line each, and open no window (a headless check of an install)
  --list-outputs print the output devices Settings offers, a line each (the chosen one
                 marked *, then a tab and what the settings keep for it), and open no window
                 and no device
  --stats        when the window closes, print how long the audio callbacks took, how many
                 frames the window drew and which renderer drew them (wgpu or tiny-skia)
  --open-adder   open the + Instrument picker at start; with --dump-picker, write its
                 rows once the instrument sets are found (a headless check)
  --hints        on: show the hint bar in a scripted run, which hides it otherwise; off: hide
                 it in any run
  --open-instrument  open this channel's instrument window at start (a headless check); with
                 --play-to, the MIDI notes of ports linked to no channel play it, as while its
                 window is open
  --screenshot-window  the window the screenshot is of: the main window (the default), the
                 instrument window --open-instrument opens, the Settings window --panels
                 settings opens, the Help window --show help opens, the Meters window
                 --panels meters or --show meters opens, the parameter window
                 --open-plugin opens (params), the sample editor --open-sample-editor opens, the
                 Jam window --show jam-window opens (jam), or a panel's own window --pop-out
                 opens (rack, playlist, piano-roll, mixer)
  --open-sample-editor  open this channel's sample editor at start (a headless check), or the
                 one an audio clip's double-click opens (its channel's, the clip bracketed)
  --sample-editor-size  with --open-sample-editor: its window's size, <W>x<H> (560x320 at least)
  --sample-editor-select  with --open-sample-editor: select frames <from> to <to> of the sound
                 and show them across the window (opened on a clip, its window shows), once it
                 is loaded
  --library-preview  preview this instrument set as a click on its Library row does (a
                 headless check): the notes no link routes play it; with --play-to, the
                 MIDI notes of ports linked to no channel, as in the window
  --show         show the export dialog (export), the Edit menu (edit-menu), the Help window
                 on its first section (help) or on section n (help:n), the Jam's prompt (jam)
                 or the Jam window opened from it, its seeds from 1 (jam-window), at start (a
                 headless check); or, measured from an offline render of what the export
                 dialog plays first (native sounds only, no file written, no device read), the
                 report a WAV export of it ends on (export-report) or the Meters window
                 (meters), which then takes nothing played live
  --settings-page  the Settings window's page at start: general, keys, theme or music (a
                 headless check)
  --time-signature  the opened project's time signature, such as 3/4 or 6/8 (1 to 24 beats
                 over 4, 8 or 16), set as the run starts, as the toolbar sets it (a headless
                 check)
  --pattern-time-signature  pattern <id>'s own time signature, set as the run starts, as its
                 name's menu sets it (a headless check)
  --signature-change  a change of the song's time signature from the bar line at or before
                 <tick>, set as the run starts, as the ruler's menu sets it; repeatable (a
                 headless check)
  --callouts     on: show the first-run notes not yet put away (a scripted run hides them);
                 off: hide them
  --first-start  open the Library as a first start does: every group folded as it first
                 shows (a headless check)
  --scroll       end: the views that scroll along time start scrolled to their bar's end (a
                 headless check)
  --drag-over    the starter kit's first sound held from the Library over this channel's
                 header, where letting go would replace its sound (a headless check: the
                 run never lets go)
  --channel-menu  open this channel's menu, as a right press on its name does (a headless
                 check)
  --select-clip  select this playlist clip, as a click on it does (a headless check: the Help
                 guide's picture of the link control)
  --clip-properties  open this audio clip's settings strip, as a double-click on it does
                 (a headless check: the strip's tempo readout)
  --curve-menu   open the playlist's curve menu on this automation's first segment handle in
                 view, as a right press there does (a headless check)
  --slot-menu    select this mixer insert and open the menu of its effect n in the chain (0
                 the first), or with n past its last effect its add menu, as a press there
                 does (a headless check)
  --library-menu  open the menu of this MIDI device's Library row, as a right press on it does
                 (a headless check; a device a channel plays has one)
  --midi-monitor  connect the system MIDI ports whose names start with this, and no other,
                 and print each message they deliver, where its note goes and what the player
                 plays of it (a check of the real MIDI path; writes no settings)
  --drop-monitor  print where each file dropped on the window lands: the pointer the window
                 system gives, the cursor the window saw, the track and tick (a check of the
                 real drop path; writes no settings)
  --key-monitor  print each key a plugin window passes on and each note the player starts and
                 ends (a check of the typing keyboard in plugin windows; writes no settings)
The user's cache folder is $DAWSOME_CACHE_HOME, else $XDG_CACHE_HOME or ~/.cache on Linux and
%LOCALAPPDATA% on Windows.";

/// The window's flags beside [`Args`]: those added with the hint bar and the "+ Instrument…"
/// picker. Each run takes them out of the command line before [`Args::parse`] reads the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extras {
    /// Open the "+ Instrument…" picker at start (a headless check).
    pub open_adder: bool,
    /// Whether the hint bar shows: `--hints on` or `off`; none leaves it to the settings (and
    /// hidden in a scripted run).
    pub hints: Option<bool>,
    /// Open this channel's instrument window at start (a headless check).
    pub open_instrument: Option<u32>,
}

impl Extras {
    /// Takes the flags it reads out of `raw`, leaving the rest in their order.
    pub fn take(raw: &mut Vec<String>) -> Result<Self, ArgsError> {
        let mut extras = Self::default();
        let mut rest = Vec::with_capacity(raw.len());
        let mut words = std::mem::take(raw).into_iter();
        while let Some(word) = words.next() {
            match word.as_str() {
                "--open-adder" if !extras.open_adder => extras.open_adder = true,
                "--open-adder" => return Err(ArgsError::Repeated(word)),
                "--open-instrument" => {
                    let value = words
                        .next()
                        .ok_or_else(|| ArgsError::MissingValue(word.clone()))?;
                    let id = value
                        .strip_prefix("channel:")
                        .and_then(|id| id.parse().ok())
                        .ok_or_else(|| bad_value(&word, "channel:<id>", value.clone()))?;
                    if extras.open_instrument.replace(id).is_some() {
                        return Err(ArgsError::Repeated(word));
                    }
                }
                "--hints" => {
                    let value = words
                        .next()
                        .ok_or_else(|| ArgsError::MissingValue(word.clone()))?;
                    let shown = match value.as_str() {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad_value(&word, "on or off", value)),
                    };
                    if extras.hints.replace(shown).is_some() {
                        return Err(ArgsError::Repeated(word));
                    }
                }
                _ => rest.push(word),
            }
        }
        *raw = rest;
        Ok(extras)
    }

    /// Whether they make the run a scripted one, as the picker's own flags do.
    pub fn scripted(&self) -> bool {
        self.open_adder || self.open_instrument.is_some()
    }
}

/// What a scripted run shows over the window at start, for its screenshot (`--show`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The export dialog (WAV).
    Export,
    /// The report a WAV export ends on, measured from an offline render (`export-report`).
    ExportReport,
    /// The Edit menu.
    EditMenu,
    /// The Help window, on this section (0 the first; `help:<n>` names n from 1).
    Help(usize),
    /// The Jam's prompt over the main window (`jam`), or the Jam window opened from it
    /// (`jam-window`).
    Jam { window: bool },
    /// The Meters window, fed from an offline render instead of the player (`meters`).
    Meters,
}

impl Shown {
    /// Takes `--show <what>` out of `raw`, leaving the rest in their order. Why apart from
    /// [`Extras`]: a test pins that struct field by field.
    pub fn take(raw: &mut Vec<String>) -> Result<Option<Self>, ArgsError> {
        let Some(at) = raw.iter().position(|word| word == "--show") else {
            return Ok(None);
        };
        let flag = raw.remove(at);
        if at >= raw.len() {
            return Err(ArgsError::MissingValue(flag));
        }
        let value = raw.remove(at);
        let shown =
            match value.as_str() {
                "export" => Self::Export,
                "export-report" => Self::ExportReport,
                "edit-menu" => Self::EditMenu,
                "help" => Self::Help(0),
                "jam" => Self::Jam { window: false },
                "jam-window" => Self::Jam { window: true },
                "meters" => Self::Meters,
                _ => match value
                    .strip_prefix("help:")
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|&n| n >= 1)
                {
                    Some(n) => Self::Help(n - 1),
                    None => return Err(bad_value(
                        &flag,
                        "export, export-report, edit-menu, help[:<n>], jam, jam-window or meters",
                        value,
                    )),
                },
            };
        if raw.iter().any(|word| word == "--show") {
            return Err(ArgsError::Repeated(flag));
        }
        Ok(Some(shown))
    }
}

/// Takes `--screenshot-window main|instrument|settings|help|meters|params|sample-editor|<panel>` out of
/// `raw` (a panel: a stacked one's own window), leaving the rest in their order.
/// Why apart from [`Args`]: tests pin its screenshot request field by field.
pub fn take_shot_window(raw: &mut Vec<String>) -> Result<Option<ShotWindow>, ArgsError> {
    const FLAG: &str = "--screenshot-window";
    let Some(at) = raw.iter().position(|word| word == FLAG) else {
        return Ok(None);
    };
    let flag = raw.remove(at);
    if at >= raw.len() {
        return Err(ArgsError::MissingValue(flag));
    }
    let value = raw.remove(at);
    let window = match value.as_str() {
        "main" => ShotWindow::Main,
        "instrument" => ShotWindow::Instrument,
        "settings" => ShotWindow::Settings,
        "help" => ShotWindow::Help,
        "meters" => ShotWindow::Meters,
        "params" => ShotWindow::Params,
        "sample-editor" => ShotWindow::SampleEditor,
        "jam" => ShotWindow::Jam,
        name => match Panel::from_name(name).filter(|panel| panel.stacked_index().is_some()) {
            Some(panel) => ShotWindow::Panel(panel),
            None => {
                return Err(bad_value(
                    &flag,
                    "main, instrument, settings, help, meters, params, sample-editor, jam, \
                     rack, playlist, piano-roll or mixer",
                    value,
                ))
            }
        },
    };
    if raw.iter().any(|word| word == FLAG) {
        return Err(ArgsError::Repeated(flag));
    }
    Ok(Some(window))
}

/// Takes `<flag> <value>` out of `raw` once, leaving the rest in their order: the value as
/// `parse` reads it, or why not (`expected` names what it takes).
fn take_choice<T>(
    raw: &mut Vec<String>,
    flag: &str,
    expected: &'static str,
    parse: impl Fn(&str) -> Option<T>,
) -> Result<Option<T>, ArgsError> {
    let Some(at) = raw.iter().position(|word| word == flag) else {
        return Ok(None);
    };
    let flag = raw.remove(at);
    if at >= raw.len() {
        return Err(ArgsError::MissingValue(flag));
    }
    let value = raw.remove(at);
    let Some(chosen) = parse(&value) else {
        return Err(bad_value(&flag, expected, value));
    };
    if raw.contains(&flag) {
        return Err(ArgsError::Repeated(flag));
    }
    Ok(Some(chosen))
}

/// Takes `--settings-page general|keys|theme|music` out of `raw`: the Settings window's page a
/// scripted run opens on (with `--panels settings`, which opens the window, for its screenshot).
pub fn take_settings_page(
    raw: &mut Vec<String>,
) -> Result<Option<crate::ui::settings_layout::SettingsPage>, ArgsError> {
    take_choice(
        raw,
        "--settings-page",
        "general, keys, theme or music",
        crate::ui::settings_layout::SettingsPage::from_name,
    )
}

/// Takes `--time-signature <beats>/<note>` out of `raw`: the time signature a scripted run sets
/// on the project it opens (for screenshots and checks of a meter other than 4/4).
pub fn take_time_signature(
    raw: &mut Vec<String>,
) -> Result<Option<dawsome_engine::time::TimeSignature>, ArgsError> {
    take_choice(
        raw,
        "--time-signature",
        "a time signature such as 3/4 or 6/8 (1 to 24 beats over 4, 8 or 16)",
        |value| value.parse().ok(),
    )
}

/// Takes `--pattern-time-signature <id>:<beats>/<note>` out of `raw`: a pattern's own time
/// signature a scripted run sets (for screenshots of a pattern in its own meter).
pub fn take_pattern_time_signature(
    raw: &mut Vec<String>,
) -> Result<Option<(u32, dawsome_engine::time::TimeSignature)>, ArgsError> {
    take_choice(
        raw,
        "--pattern-time-signature",
        "a pattern and a time signature such as 2:3/4",
        |value| {
            let (id, signature) = value.split_once(':')?;
            Some((
                id.parse().ok().filter(|&id| id > 0)?,
                signature.parse().ok()?,
            ))
        },
    )
}

/// Takes every `--signature-change <tick>:<beats>/<note>` out of `raw`, in order: the changes
/// of the song's time signature a scripted run sets (for screenshots of the ruler's flags).
pub fn take_signature_changes(
    raw: &mut Vec<String>,
) -> Result<Vec<(i64, dawsome_engine::time::TimeSignature)>, ArgsError> {
    let mut changes = Vec::new();
    while let Some(at) = raw.iter().position(|word| word == "--signature-change") {
        let flag = raw.remove(at);
        if at >= raw.len() {
            return Err(ArgsError::MissingValue(flag));
        }
        let value = raw.remove(at);
        let parsed = value.split_once(':').and_then(|(tick, signature)| {
            Some((
                tick.parse().ok().filter(|&tick| tick > 0)?,
                signature.parse().ok()?,
            ))
        });
        let Some(change) = parsed else {
            return Err(bad_value(
                &flag,
                "a tick after 0 and a time signature such as 768:3/4",
                value,
            ));
        };
        changes.push(change);
    }
    Ok(changes)
}

/// Takes `--callouts on|off` out of `raw`: whether the first-run notes show, which a scripted
/// run leaves hidden otherwise.
pub fn take_callouts(raw: &mut Vec<String>) -> Result<Option<bool>, ArgsError> {
    take_choice(raw, "--callouts", "on or off", |value| match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    })
}

/// Takes `--scroll end` out of `raw`: whether the views that scroll along time start at their
/// bar's end (for a screenshot of them scrolled).
pub fn take_scroll(raw: &mut Vec<String>) -> Result<bool, ArgsError> {
    let at_end = take_choice(raw, "--scroll", "end", |value| {
        (value == "end").then_some(())
    })?;
    Ok(at_end.is_some())
}

/// Takes `--drag-over channel:<id>` out of `raw`: the channel whose header a scripted run shows a
/// Library sound held over (for a screenshot of the drop target).
pub fn take_drag_over(raw: &mut Vec<String>) -> Result<Option<u32>, ArgsError> {
    take_choice(raw, "--drag-over", "channel:<id>", |value| {
        value.strip_prefix("channel:")?.parse().ok()
    })
}

/// Takes `--channel-menu channel:<id>` out of `raw`: the channel whose menu a scripted run opens
/// (for a screenshot of a menu over the panel below its panel).
pub fn take_channel_menu(raw: &mut Vec<String>) -> Result<Option<u32>, ArgsError> {
    take_choice(raw, "--channel-menu", "channel:<id>", |value| {
        value.strip_prefix("channel:")?.parse().ok()
    })
}

/// Takes `--select-clip clip:<id>` out of `raw`: the playlist clip a scripted run selects (for
/// the Help guide's picture of the link control, which shows for a selected clip).
pub fn take_select_clip(raw: &mut Vec<String>) -> Result<Option<u32>, ArgsError> {
    take_choice(raw, "--select-clip", "clip:<id>", |value| {
        value.strip_prefix("clip:")?.parse().ok()
    })
}

/// Takes `--clip-properties clip:<id>` out of `raw`: the audio clip whose settings strip a
/// scripted run opens, as a double-click on it does (for screenshots of the strip's tempo).
pub fn take_clip_properties(raw: &mut Vec<String>) -> Result<Option<u32>, ArgsError> {
    take_choice(raw, "--clip-properties", "clip:<id>", |value| {
        value.strip_prefix("clip:")?.parse().ok()
    })
}

/// Takes `--curve-menu automation:<id>` out of `raw`: the automation whose segment's curve menu
/// a scripted run opens (for a screenshot of that menu at the tracks' edge).
pub fn take_curve_menu(raw: &mut Vec<String>) -> Result<Option<u32>, ArgsError> {
    take_choice(raw, "--curve-menu", "automation:<id>", |value| {
        value.strip_prefix("automation:")?.parse().ok()
    })
}

/// Takes `--slot-menu insert:<id>,slot:<n>` out of `raw`: the mixer insert a scripted run
/// selects and the place in its chain whose menu it opens, past the last effect the add menu
/// (for a screenshot of that menu at the window's foot).
pub fn take_slot_menu(raw: &mut Vec<String>) -> Result<Option<(u16, u8)>, ArgsError> {
    take_choice(raw, "--slot-menu", "insert:<id>,slot:<n>", |value| {
        let (insert, slot) = value.strip_prefix("insert:")?.split_once(",slot:")?;
        Some((insert.parse().ok()?, slot.parse().ok()?))
    })
}

/// Takes `--library-menu device:<port>` out of `raw`: the MIDI device whose Library row's menu
/// a scripted run opens (for a screenshot of that menu at the panel's foot).
pub fn take_library_menu(raw: &mut Vec<String>) -> Result<Option<String>, ArgsError> {
    take_choice(raw, "--library-menu", "device:<port>", |value| {
        let port = value.strip_prefix("device:")?;
        (!port.is_empty()).then(|| port.to_owned())
    })
}

/// Takes `--open-sample-editor channel:<id>|clip:<id>` and `--sample-editor-select
/// <from>-<to>` out of `raw`: the channel whose sound a scripted run opens the sample editor on
/// (or the audio clip whose double-click it opens as), and the frames it selects there and
/// shows across the window (for the editor's screenshots). A selection without the editor is
/// refused.
pub fn take_sample_editor(raw: &mut Vec<String>) -> Result<Option<EditorAtStart>, ArgsError> {
    let on = take_choice(
        raw,
        "--open-sample-editor",
        "channel:<id>|clip:<id>",
        |value| match value.split_once(':')? {
            ("channel", id) => Some(EditorOn::Channel(id.parse().ok()?)),
            ("clip", id) => Some(EditorOn::Clip(id.parse().ok()?)),
            _ => None,
        },
    )?;
    let select = take_choice(raw, "--sample-editor-select", "<from>-<to>", |value| {
        let (from, to) = value.split_once('-')?;
        Some((from.parse().ok()?, to.parse().ok()?))
    })?;
    let size = take_choice(raw, "--sample-editor-size", "<W>x<H>", |value| {
        parse_size("--sample-editor-size", value.to_owned()).ok()
    })?;
    match (on, select, size) {
        (None, Some(_), _) => Err(ArgsError::MissingValue(
            "--open-sample-editor (--sample-editor-select selects in it)".to_owned(),
        )),
        (None, _, Some(_)) => Err(ArgsError::MissingValue(
            "--open-sample-editor (--sample-editor-size sizes its window)".to_owned(),
        )),
        (on, select, size) => Ok(on.map(|on| EditorAtStart { on, select, size })),
    }
}

/// The sample editor a scripted run opens at start: on a channel or as a clip's double-click
/// opens it, frames `select` selected and shown across it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorAtStart {
    pub on: EditorOn,
    pub select: Option<(u64, u64)>,
    /// The window's size, in logical pixels (`--sample-editor-size`; the least it can be
    /// made, 560x320, and up), else the size it opens at.
    pub size: Option<Size>,
}

/// What `--open-sample-editor` opens the editor on, by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorOn {
    Channel(u32),
    Clip(u32),
}

/// Takes `--drop-monitor` out of `raw`: whether the run prints where each file dropped on its
/// window lands (a check of the real drop path; such a run writes no settings).
pub fn take_drop_monitor(raw: &mut Vec<String>) -> bool {
    take_flag(raw, "--drop-monitor")
}

/// Takes `--key-monitor` out of `raw`: whether the run prints each key a plugin window passes
/// on and the player's live notes (a check of the real key path; such a run writes no settings).
pub fn take_key_monitor(raw: &mut Vec<String>) -> bool {
    take_flag(raw, "--key-monitor")
}

/// Takes `--first-start` out of `raw`: whether a scripted run's Library opens as a first
/// start's does, every group folded as it first shows (a headless check; a scripted run is
/// otherwise never a first start, opening as its flags say).
pub fn take_first_start(raw: &mut Vec<String>) -> bool {
    take_flag(raw, "--first-start")
}

/// Takes every `flag` out of `raw`: whether there was one.
fn take_flag(raw: &mut Vec<String>, flag: &str) -> bool {
    let before = raw.len();
    raw.retain(|word| word != flag);
    raw.len() != before
}

/// Takes `--midi-monitor <port>` out of `raw`: the start of the name of the system MIDI port a
/// run connects to (and no other), printing what it delivers and what the player plays of it.
pub fn take_midi_monitor(raw: &mut Vec<String>) -> Result<Option<String>, ArgsError> {
    take_choice(
        raw,
        "--midi-monitor",
        "the start of a MIDI port's name",
        |value| (!value.trim().is_empty()).then(|| value.to_owned()),
    )
}

/// Takes `--chord-window` out of `raw`, leaving the rest in their order: whether it was there.
/// Why apart from [`Extras`] and [`Shown`]: tests pin that struct field by field and `--show`'s
/// list of values word by word.
pub fn take_chord_window(raw: &mut Vec<String>) -> bool {
    take_switch(raw, "--chord-window")
}

/// Takes `--arpeggiate-window` out of `raw` as [`take_chord_window`] takes its switch.
pub fn take_arpeggiate_window(raw: &mut Vec<String>) -> bool {
    take_switch(raw, "--arpeggiate-window")
}

/// Takes `--strum-window` out of `raw` as [`take_chord_window`] takes its switch.
pub fn take_strum_window(raw: &mut Vec<String>) -> bool {
    take_switch(raw, "--strum-window")
}

/// Takes `--notes-menu` (the piano roll's notes menu open at start, under its strip's Notes
/// button) out of `raw` as [`take_chord_window`] takes its switch.
pub fn take_notes_menu(raw: &mut Vec<String>) -> bool {
    take_switch(raw, "--notes-menu")
}

/// Takes the switch `flag` out of `raw`, leaving the rest in their order: whether it was there.
fn take_switch(raw: &mut Vec<String>, flag: &str) -> bool {
    let Some(at) = raw.iter().position(|word| word == flag) else {
        return false;
    };
    raw.remove(at);
    true
}

/// Takes `--library-preview <set.sfz>` out of `raw`, leaving the rest in their order. Why apart
/// from [`Extras`]: a test pins that struct field by field.
pub fn take_library_preview(raw: &mut Vec<String>) -> Result<Option<PathBuf>, ArgsError> {
    const FLAG: &str = "--library-preview";
    let Some(at) = raw.iter().position(|word| word == FLAG) else {
        return Ok(None);
    };
    let flag = raw.remove(at);
    if at >= raw.len() {
        return Err(ArgsError::MissingValue(flag));
    }
    let value = PathBuf::from(raw.remove(at));
    if value.extension().is_none_or(|extension| extension != "sfz") {
        return Err(bad_value(
            &flag,
            "an instrument set's .sfz file",
            value.display().to_string(),
        ));
    }
    if raw.iter().any(|word| word == FLAG) {
        return Err(ArgsError::Repeated(flag));
    }
    Ok(Some(value))
}

/// Whether the command line `raw` gives the window's layout itself (`--panels` or
/// `--window-size`), so no saved layout and no first start's apply. Why a scan of the words
/// rather than a field of [`Args`]: the flags keep the defaults they had, which the parsed
/// arguments cannot tell from values given.
pub fn layout_given(raw: &[String]) -> bool {
    raw.iter()
        .any(|word| word == "--panels" || word == "--pop-out" || word == "--window-size")
}

/// Everything the command line can ask for.
#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    /// Project to open; an empty document when absent.
    pub project: Option<PathBuf>,
    /// Initial window size in logical pixels.
    pub window_size: Size,
    /// Where the main window opens (`--window-position`), its top-left corner in the desktop's
    /// logical pixels; the window system's choice when none.
    pub window_position: Option<Point>,
    /// The panels open at start.
    pub panels: Panels,
    /// The rate to open the audio device at, instead of the project's.
    pub device_rate: Option<u32>,
    /// Audio clip files longer than this many frames stream; `None` is 30 s of frames.
    pub stream_threshold: Option<u64>,
    /// The one folder the browser lists, open.
    pub browser_root: Option<PathBuf>,
    /// Where stretched clips are kept, instead of the user's cache.
    pub cache_dir: Option<PathBuf>,
    /// `--vst3-preset-path`, each given: the folders VST3 preset files are listed from; none
    /// means the standard ones.
    pub vst3_presets: Vec<PathBuf>,
    /// MIDI input port names to list in place of the system's ports, which then are never
    /// opened.
    pub midi_ports: Option<Vec<String>>,
    /// MIDI output port names to list in place of the system's ports, which then are never
    /// opened.
    pub midi_out_ports: Option<Vec<String>>,
    /// Start in song mode.
    pub song: bool,
    /// Print the audio callbacks' timings and the window's updates and frames when it closes.
    pub stats: bool,
    pub script: Script,
    /// Render to a WAV file instead of opening the window.
    pub play_to: Option<PlayTo>,
    pub plugins: PluginFlags,
}

/// Where plugins are looked for and the catalogue is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginFlags {
    /// `--plugin-path`, each given; none means CLAP's standard places.
    pub dirs: Vec<PathBuf>,
    /// `--cache`; none means the user's cache dir.
    pub cache: Option<PathBuf>,
}

/// A command line that cannot be run.
#[derive(Debug, PartialEq, Error)]
pub enum ArgsError {
    #[error("unknown argument {0:?}")]
    Unknown(String),
    #[error("{0} needs {1}")]
    Without(&'static str, &'static str),
    #[error("{0} needs a value")]
    MissingValue(String),
    #[error("{0} was given twice")]
    Repeated(String),
    #[error("{flag} expects {expected}, got {value:?}")]
    BadValue {
        flag: String,
        expected: &'static str,
        value: String,
    },
    #[error(
        "--screenshot and --screenshot-after go together (and --screenshot-every and \
         --dump-layout with them)"
    )]
    IncompleteScreenshot,
    #[error("--quit-after ({quit} ms) must be later than --screenshot-after ({shot} ms)")]
    QuitBeforeScreenshot { quit: u128, shot: u128 },
    #[error("--bars goes with --play-to")]
    BarsWithoutPlayTo,
    #[error("--bits goes with --play-to to a WAV file")]
    BitsWithoutWavPlayTo,
    #[error("--play-to needs --load")]
    PlayToWithoutProject,
    #[error("--play-to opens no window, so {0} does not apply")]
    PlayToWithWindowFlag(&'static str),
    #[error("--play-to plays no audio device, so --device-rate does not apply")]
    PlayToWithDeviceRate,
    #[error("{0} goes with --play-to")]
    WithoutPlayTo(&'static str),
    #[error("--count-in goes with --record")]
    CountInWithoutRecord,
    #[error("--record input needs an input device, and --play-to has none: record the master")]
    RecordInputOffline,
    #[error("--quantize goes with --record notes")]
    QuantizeWithoutNotes,
    #[error("--record notes records into the pattern as it loops, so --song does not apply")]
    NotesInSong,
}

/// What `--record` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecordFlag {
    Audio(RecordSource),
    Notes,
}

impl Args {
    /// Parses the flags after the program name.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, ArgsError> {
        let mut args = args.into_iter();
        let mut project = None;
        let mut window_size = None;
        let mut window_position = None;
        let mut screenshot_path = None;
        let mut screenshot_after = None;
        let mut quit_after = None;
        let mut play_to = None;
        let mut bars = None;
        let mut panels = None;
        let mut pop_out = None;
        let mut device_rate = None;
        let mut song = None;
        let mut bits = None;
        let mut plugins = PluginFlags::default();
        let mut open_picker = None;
        let mut dump_picker = None;
        let mut open_plugin = None;
        let mut open_params = None;
        let mut dump_params = None;
        let mut open_presets = None;
        let mut preset_filter = None;
        let mut dump_presets = None;
        let mut stream_threshold = None;
        let mut browser_root = None;
        let mut record = None;
        let mut count_in = None;
        let mut save_to = None;
        let mut load_preset = None;
        let mut quantize = None;
        let mut midi_events = None;
        let mut dump_notes_at = None;
        let mut cache_dir = None;
        let mut vst3_presets = Vec::new();
        let mut midi_ports = None;
        let mut midi_out_ports = None;
        let mut midi_out_log = None;
        let mut play = None;
        let mut play_roll = None;
        let mut stats = None;
        let mut null_output = None;
        let mut rehearse = None;
        let mut screenshot_every = None;
        let mut zoom = None;
        let mut theme = None;
        let mut accent = None;
        let mut note_color = None;
        let mut roll_scale = None;
        let mut dump_layout = None;
        while let Some(flag) = args.next() {
            let switch = match flag.as_str() {
                "--song" => Some(&mut song),
                "--play" => Some(&mut play),
                "--play-roll" => Some(&mut play_roll),
                "--stats" => Some(&mut stats),
                "--null-output" => Some(&mut null_output),
                _ => None,
            };
            if let Some(switch) = switch {
                set(switch, &flag, true)?;
                continue;
            }
            // A bare path is the project to open, as a desktop entry passes a file.
            if !flag.starts_with('-') {
                set(&mut project, "--load", PathBuf::from(flag))?;
                continue;
            }
            let value = args
                .next()
                .ok_or_else(|| ArgsError::MissingValue(flag.clone()));
            match flag.as_str() {
                "--load" => set(&mut project, &flag, PathBuf::from(value?))?,
                "--window-size" => set(&mut window_size, &flag, parse_size(&flag, value?)?)?,
                "--window-position" => {
                    set(&mut window_position, &flag, parse_position(&flag, value?)?)?;
                }
                "--screenshot" => set(&mut screenshot_path, &flag, PathBuf::from(value?))?,
                "--screenshot-after" => {
                    set(&mut screenshot_after, &flag, parse_millis(&flag, value?)?)?;
                }
                "--quit-after" => set(&mut quit_after, &flag, parse_millis(&flag, value?)?)?,
                "--screenshot-every" => {
                    set(&mut screenshot_every, &flag, parse_millis(&flag, value?)?)?;
                }
                "--rehearse" => set(&mut rehearse, &flag, PathBuf::from(value?))?,
                "--zoom" => set(&mut zoom, &flag, parse_zoom(&flag, value?)?)?,
                "--theme" => set(&mut theme, &flag, parse_theme(&flag, value?)?)?,
                "--accent" => set(&mut accent, &flag, parse_color(&flag, value?)?)?,
                "--note-color" => set(&mut note_color, &flag, parse_color(&flag, value?)?)?,
                "--roll-scale" => set(&mut roll_scale, &flag, parse_scale(&flag, value?)?)?,
                "--dump-layout" => set(&mut dump_layout, &flag, PathBuf::from(value?))?,
                "--play-to" => set(&mut play_to, &flag, PathBuf::from(value?))?,
                "--bars" => set(&mut bars, &flag, parse_bars(&flag, value?)?)?,
                "--panels" => set(&mut panels, &flag, parse_panels(&flag, value?)?)?,
                "--pop-out" => set(&mut pop_out, &flag, parse_pop_out(&flag, value?)?)?,
                "--device-rate" => set(&mut device_rate, &flag, parse_rate(&flag, value?)?)?,
                "--bits" => set(&mut bits, &flag, parse_bits(&flag, value?)?)?,
                "--plugin-path" => plugins.dirs.push(PathBuf::from(value?)),
                "--cache" => set(&mut plugins.cache, &flag, PathBuf::from(value?))?,
                "--open-picker" => set(&mut open_picker, &flag, parse_kind(&flag, value?)?)?,
                "--dump-picker" => set(&mut dump_picker, &flag, PathBuf::from(value?))?,
                "--open-plugin" => set(&mut open_plugin, &flag, parse_owner(&flag, value?)?)?,
                "--open-params" => set(&mut open_params, &flag, parse_owner(&flag, value?)?)?,
                "--open-presets" => {
                    set(&mut open_presets, &flag, parse_owner(&flag, value?)?)?;
                }
                "--preset-filter" => set(&mut preset_filter, &flag, value?)?,
                "--dump-presets" => set(&mut dump_presets, &flag, PathBuf::from(value?))?,
                "--dump-params" => set(&mut dump_params, &flag, PathBuf::from(value?))?,
                "--stream-threshold" => {
                    set(&mut stream_threshold, &flag, parse_frames(&flag, value?)?)?;
                }
                "--browser-root" => set(&mut browser_root, &flag, PathBuf::from(value?))?,
                "--record" => set(&mut record, &flag, parse_record(&flag, value?)?)?,
                "--count-in" => set(&mut count_in, &flag, parse_count_in(&flag, value?)?)?,
                "--save-to" => set(&mut save_to, &flag, PathBuf::from(value?))?,
                "--load-preset" => set(&mut load_preset, &flag, parse_preset(&flag, value?)?)?,
                "--quantize" => set(&mut quantize, &flag, parse_switch(&flag, value?)?)?,
                "--midi-events" => set(&mut midi_events, &flag, PathBuf::from(value?))?,
                "--dump-notes-at" => set(&mut dump_notes_at, &flag, parse_call(&flag, value?)?)?,
                "--cache-dir" => set(&mut cache_dir, &flag, PathBuf::from(value?))?,
                "--vst3-preset-path" => vst3_presets.push(PathBuf::from(value?)),
                "--midi-ports" => set(&mut midi_ports, &flag, parse_ports(&flag, value?)?)?,
                "--midi-out-ports" => {
                    set(&mut midi_out_ports, &flag, parse_ports(&flag, value?)?)?;
                }
                "--midi-out-log" => set(&mut midi_out_log, &flag, PathBuf::from(value?))?,
                _ => return Err(ArgsError::Unknown(flag)),
            }
        }
        let screenshot = match (screenshot_path, screenshot_after) {
            (Some(path), Some(after)) => Some(ScreenshotRequest {
                path,
                after,
                every: screenshot_every,
            }),
            (None, None) => None,
            _ => return Err(ArgsError::IncompleteScreenshot),
        };
        if screenshot.is_none() && (screenshot_every.is_some() || dump_layout.is_some()) {
            return Err(ArgsError::IncompleteScreenshot);
        }
        if let (Some(shot), Some(quit)) = (&screenshot, quit_after) {
            if quit <= shot.after {
                return Err(ArgsError::QuitBeforeScreenshot {
                    quit: quit.as_millis(),
                    shot: shot.after.as_millis(),
                });
            }
        }
        if play_to.is_none() {
            let offline_only = [
                (record.is_some(), "--record"),
                (count_in.is_some(), "--count-in"),
                (save_to.is_some(), "--save-to"),
                (quantize.is_some(), "--quantize"),
                (midi_events.is_some(), "--midi-events"),
                (dump_notes_at.is_some(), "--dump-notes-at"),
                (midi_out_log.is_some(), "--midi-out-log"),
            ];
            if let Some((_, flag)) = offline_only.into_iter().find(|(given, _)| *given) {
                return Err(ArgsError::WithoutPlayTo(flag));
            }
        }
        if preset_filter.is_some() && open_presets.is_none() {
            return Err(ArgsError::Without("--preset-filter", "--open-presets"));
        }
        if dump_presets.is_some() && quit_after.is_none() {
            return Err(ArgsError::Without("--dump-presets", "--quit-after"));
        }
        // A preset loaded before an offline render, or in the window.
        let (load_preset, window_preset) = match play_to {
            Some(_) => (load_preset, None),
            None => (None, load_preset),
        };
        let play_to = match (play_to, bars) {
            (Some(out), bars) => {
                let window_flag = [
                    (window_size.is_some(), "--window-size"),
                    (window_position.is_some(), "--window-position"),
                    (panels.is_some(), "--panels"),
                    (pop_out.is_some(), "--pop-out"),
                    (screenshot.is_some(), "--screenshot"),
                    (quit_after.is_some(), "--quit-after"),
                    (open_picker.is_some(), "--open-picker"),
                    (dump_picker.is_some(), "--dump-picker"),
                    (open_plugin.is_some(), "--open-plugin"),
                    (open_params.is_some(), "--open-params"),
                    (dump_params.is_some(), "--dump-params"),
                    (open_presets.is_some(), "--open-presets"),
                    (preset_filter.is_some(), "--preset-filter"),
                    (dump_presets.is_some(), "--dump-presets"),
                    (browser_root.is_some(), "--browser-root"),
                    (midi_ports.is_some(), "--midi-ports"),
                    (midi_out_ports.is_some(), "--midi-out-ports"),
                    (play.is_some(), "--play"),
                    (play_roll.is_some(), "--play-roll"),
                    (stats.is_some(), "--stats"),
                    (null_output.is_some(), "--null-output"),
                    (rehearse.is_some(), "--rehearse"),
                    (zoom.is_some(), "--zoom"),
                    (theme.is_some(), "--theme"),
                    (accent.is_some(), "--accent"),
                    (note_color.is_some(), "--note-color"),
                    (roll_scale.is_some(), "--roll-scale"),
                ]
                .into_iter()
                .find_map(|(given, flag)| given.then_some(flag));
                if let Some(flag) = window_flag {
                    return Err(ArgsError::PlayToWithWindowFlag(flag));
                }
                if device_rate.is_some() {
                    return Err(ArgsError::PlayToWithDeviceRate);
                }
                if project.is_none() {
                    return Err(ArgsError::PlayToWithoutProject);
                }
                let bars = bars.map_or(1, NonZeroU32::get);
                let song = song.unwrap_or(false);
                let mp3 = out
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("mp3"));
                if mp3 && bits.is_some() {
                    return Err(ArgsError::BitsWithoutWavPlayTo);
                }
                if record == Some(RecordFlag::Audio(RecordSource::Input)) {
                    return Err(ArgsError::RecordInputOffline);
                }
                if count_in.is_some() && record.is_none() {
                    return Err(ArgsError::CountInWithoutRecord);
                }
                let record_notes = record == Some(RecordFlag::Notes);
                if quantize.is_some() && !record_notes {
                    return Err(ArgsError::QuantizeWithoutNotes);
                }
                if record_notes && song {
                    return Err(ArgsError::NotesInSong);
                }
                Some(PlayTo {
                    out,
                    bars,
                    song,
                    bits,
                    record: match record {
                        Some(RecordFlag::Audio(source)) => Some(source),
                        Some(RecordFlag::Notes) | None => None,
                    },
                    record_notes,
                    quantize: quantize.unwrap_or(true),
                    count_in: count_in.unwrap_or(true),
                    save_to,
                    load_preset,
                    stream_threshold,
                    midi_events,
                    cache_dir: cache_dir.clone(),
                    vst3_presets: vst3_presets.clone(),
                    dump_notes_at,
                    midi_out_log,
                })
            }
            (None, Some(_)) => return Err(ArgsError::BarsWithoutPlayTo),
            (None, None) => None,
        };
        if play_to.is_none() && bits.is_some() {
            return Err(ArgsError::BitsWithoutWavPlayTo);
        }
        Ok(Self {
            project,
            window_size: window_size.unwrap_or(DEFAULT_WINDOW_SIZE),
            window_position,
            panels: popped_out(panels.unwrap_or_default(), pop_out.unwrap_or_default()),
            device_rate,
            stream_threshold,
            browser_root,
            cache_dir,
            vst3_presets,
            midi_ports,
            midi_out_ports,
            song: song.unwrap_or(false),
            stats: stats.unwrap_or(false),
            script: Script {
                screenshot,
                quit_after,
                open_picker,
                dump_picker,
                open_plugin,
                open_params,
                dump_params,
                open_presets,
                preset_filter,
                load_preset: window_preset,
                dump_presets,
                play: play.unwrap_or(false),
                play_roll: play_roll.unwrap_or(false),
                rehearse,
                null_output: null_output.unwrap_or(false),
                zoom,
                theme,
                accent,
                note_color,
                roll_scale,
                dump_layout,
                // Set by main once the run is known to be scripted.
                settings_size: None,
            },
            play_to,
            plugins,
        })
    }
}

/// `channel:<id>` or `effect:<id>`.
fn parse_owner(flag: &str, value: String) -> Result<ProcessorOwner, ArgsError> {
    let owner = value.split_once(':').and_then(|(kind, id)| {
        let id = id.parse().ok()?;
        match kind {
            "channel" => Some(ProcessorOwner::Channel(ChannelId(id))),
            "effect" => Some(ProcessorOwner::Effect(EffectId(id))),
            _ => None,
        }
    });
    owner.ok_or_else(|| bad_value(flag, "channel:<id> or effect:<id>", value))
}

/// `channel:<id>:<category>/<name>` or `effect:<id>:<category>/<name>`.
fn parse_preset(flag: &str, value: String) -> Result<crate::play_to::PresetPick, ArgsError> {
    let wanted = "channel:<id>:<category>/<name> or effect:<id>:<category>/<name>";
    let split = value
        .match_indices(':')
        .nth(1)
        .map(|(at, _)| value.split_at(at));
    let Some((owner, preset)) = split else {
        return Err(bad_value(flag, wanted, value));
    };
    let (Ok(owner), Some((category, name))) = (
        parse_owner(flag, owner.to_owned()),
        preset[1..].rsplit_once('/'),
    ) else {
        return Err(bad_value(flag, wanted, value));
    };
    Ok(crate::play_to::PresetPick {
        owner,
        category: category.to_owned(),
        name: name.to_owned(),
    })
}

/// `instrument` or `effect`.
fn parse_kind(flag: &str, value: String) -> Result<PluginKind, ArgsError> {
    match value.as_str() {
        "instrument" => Ok(PluginKind::Instrument),
        "effect" => Ok(PluginKind::Effect),
        _ => Err(bad_value(flag, "instrument or effect", value)),
    }
}

/// Fills an empty slot, refusing a flag that was already given.
fn set<T>(slot: &mut Option<T>, flag: &str, value: T) -> Result<(), ArgsError> {
    match slot.replace(value) {
        Some(_) => Err(ArgsError::Repeated(flag.to_owned())),
        None => Ok(()),
    }
}

/// `"1000x560"` → 1000 by 560 logical pixels.
fn parse_size(flag: &str, value: String) -> Result<Size, ArgsError> {
    let dimension = |text: &str| text.parse::<u16>().ok().filter(|&pixels| pixels > 0);
    let size = value
        .split_once('x')
        .and_then(|(width, height)| Some((dimension(width)?, dimension(height)?)));
    match size {
        Some((width, height)) => Ok(Size::new(f32::from(width), f32::from(height))),
        None => Err(bad_value(
            flag,
            "<width>x<height> in pixels, e.g. 1000x560",
            value,
        )),
    }
}

/// `"3264,0"` → the point (3264, 0), in the desktop's logical pixels: whole numbers, either
/// below 0 for a screen left of or over the first.
fn parse_position(flag: &str, value: String) -> Result<Point, ArgsError> {
    let coordinate = |text: &str| text.trim().parse::<i32>().ok();
    let point = value
        .split_once(',')
        .and_then(|(x, y)| Some((coordinate(x)?, coordinate(y)?)));
    match point {
        Some((x, y)) => Ok(Point::new(x as f32, y as f32)),
        None => Err(bad_value(
            flag,
            "<x>,<y> in the desktop's pixels, e.g. 3264,0",
            value,
        )),
    }
}

/// A delay in whole milliseconds. Zero is refused: a timer needs a period.
fn parse_millis(flag: &str, value: String) -> Result<Duration, ArgsError> {
    match value.parse::<u64>() {
        Ok(millis) if millis > 0 => Ok(Duration::from_millis(millis)),
        _ => Err(bad_value(
            flag,
            "a whole number of milliseconds above 0",
            value,
        )),
    }
}

/// A count of frames, 0 included.
fn parse_frames(flag: &str, value: String) -> Result<u64, ArgsError> {
    value
        .parse()
        .map_err(|_| bad_value(flag, "a whole number of frames", value))
}

/// `master`, `input` or `notes`.
fn parse_record(flag: &str, value: String) -> Result<RecordFlag, ArgsError> {
    match value.as_str() {
        "master" => Ok(RecordFlag::Audio(RecordSource::Master)),
        "input" => Ok(RecordFlag::Audio(RecordSource::Input)),
        "notes" => Ok(RecordFlag::Notes),
        _ => Err(bad_value(flag, "master, input or notes", value)),
    }
}

/// `on` or `off`.
fn parse_switch(flag: &str, value: String) -> Result<bool, ArgsError> {
    match value.as_str() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(bad_value(flag, "on or off", value)),
    }
}

/// `0` or `1`.
fn parse_count_in(flag: &str, value: String) -> Result<bool, ArgsError> {
    match value.as_str() {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(bad_value(flag, "0 or 1", value)),
    }
}

/// A call of the player: a whole number, 0 included.
fn parse_call(flag: &str, value: String) -> Result<u64, ArgsError> {
    value
        .parse()
        .map_err(|_| bad_value(flag, "a whole number of calls", value))
}

/// `none` → no port; `"Port A,Port B"` → those two, in that order. A name is not empty.
fn parse_ports(flag: &str, value: String) -> Result<Vec<String>, ArgsError> {
    if value == "none" {
        return Ok(Vec::new());
    }
    let names: Vec<String> = value.split(',').map(str::to_owned).collect();
    if names.iter().any(|name| name.trim().is_empty()) {
        return Err(bad_value(
            flag,
            "none, or port names separated by commas",
            value,
        ));
    }
    Ok(names)
}

/// `"rack,piano-roll"` → both panels open. Each name at most once; at least one.
fn parse_panels(flag: &str, value: String) -> Result<Panels, ArgsError> {
    let expected = "a comma-separated list of rack, playlist, piano-roll, mixer, browser, settings and meters, each at most once";
    let mut panels = Panels::NONE;
    for name in value.split(',') {
        match Panel::from_name(name) {
            Some(panel) if !panels.is_open(panel) => panels.set(panel, true),
            _ => return Err(bad_value(flag, expected, value)),
        }
    }
    Ok(panels)
}

/// `"piano-roll,mixer"` → both popped. Each a stacked panel's name, at most once; at least one.
fn parse_pop_out(flag: &str, value: String) -> Result<Popped, ArgsError> {
    let expected =
        "a comma-separated list of rack, playlist, piano-roll and mixer, each at most once";
    let mut popped = Popped::NONE;
    for name in value.split(',') {
        match Panel::from_name(name) {
            Some(panel) if panel.stacked_index().is_some() && !popped.has(panel) => {
                popped.set(panel, true);
            }
            _ => return Err(bad_value(flag, expected, value)),
        }
    }
    Ok(popped)
}

/// `panels` with the panels `popped` names open and popped out of the stack.
fn popped_out(mut panels: Panels, popped: Popped) -> Panels {
    for panel in popped.panels() {
        panels.set(panel, true);
        panels.pop_out(panel);
    }
    panels
}

/// A sample rate in whole Hz, one the engine accepts (8000 to 384000).
fn parse_rate(flag: &str, value: String) -> Result<u32, ArgsError> {
    match value.parse::<u32>() {
        Ok(rate) if SAMPLE_RATE_RANGE.contains(&rate) => Ok(rate),
        _ => Err(bad_value(
            flag,
            "a sample rate from 8000 to 384000 Hz",
            value,
        )),
    }
}

/// `16`, `24` or `32f`.
fn parse_bits(flag: &str, value: String) -> Result<BitDepth, ArgsError> {
    BitDepth::parse(&value).ok_or_else(|| bad_value(flag, "16, 24 or 32f", value))
}

/// A whole number of bars above 0.
fn parse_bars(flag: &str, value: String) -> Result<NonZeroU32, ArgsError> {
    value
        .parse()
        .map_err(|_| bad_value(flag, "a whole number of bars above 0", value))
}

/// A zoom on one of the stops ([`Zoom::exact`]): a scripted run asks for one exactly, so a typo
/// (123, or 1.25 for 125) is refused rather than rounded.
fn parse_zoom(flag: &str, value: String) -> Result<Zoom, ArgsError> {
    value.parse().ok().and_then(Zoom::exact).ok_or_else(|| {
        bad_value(
            flag,
            "a zoom in percent: 50 to 200 in tens, or 75, 125 or 175",
            value,
        )
    })
}

/// A theme by its name, in any case ([`ThemeId::from_name`]); a name no theme has is refused.
fn parse_theme(flag: &str, value: String) -> Result<ThemeId, ArgsError> {
    ThemeId::from_name(&value).ok_or_else(|| {
        bad_value(
            flag,
            "a theme: graphite, slate, gilt, garnet or fjord",
            value,
        )
    })
}

/// A scale of the piano roll's by its name ([`ScaleMode::from_name`]); anything else is refused.
fn parse_scale(flag: &str, value: String) -> Result<ScaleMode, ArgsError> {
    ScaleMode::from_name(&value).ok_or_else(|| {
        bad_value(
            flag,
            "a scale as the piano roll names it, a hyphen for each space (minor-pentatonic), or off",
            value,
        )
    })
}

/// A colour as `#RRGGBB` ([`Rgb::parse`]); anything else is refused.
fn parse_color(flag: &str, value: String) -> Result<Rgb, ArgsError> {
    Rgb::parse(&value).ok_or_else(|| bad_value(flag, "a colour as #RRGGBB", value))
}

fn bad_value(flag: &str, expected: &'static str, value: String) -> ArgsError {
    ArgsError::BadValue {
        flag: flag.to_owned(),
        expected,
        value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Args, ArgsError> {
        Args::parse(line.split_whitespace().map(String::from))
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    // --zoom takes a stop of the Settings stepper, exactly (a typo is refused, not rounded),
    // for a window's run, which it makes scripted; --dump-layout goes with --screenshot.
    #[test]
    fn a_scripted_zoom_is_one_of_the_stops_and_the_layout_goes_with_a_shot() {
        let shot = "--screenshot z.png --screenshot-after 800";
        let args = parse(&format!("--zoom 125 {shot} --dump-layout z.json")).expect("valid");
        assert_eq!(args.script.zoom.map(Zoom::percent), Some(125));
        assert_eq!(args.script.dump_layout, Some(PathBuf::from("z.json")));
        assert_ne!(args.script, Script::default(), "a scripted run");
        for refused in ["123", "1.25", "250", "40", "x", "-100"] {
            assert!(
                matches!(
                    parse(&format!("--zoom {refused}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{refused}"
            );
        }
        assert_eq!(
            parse("--dump-layout z.json"),
            Err(ArgsError::IncompleteScreenshot)
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --zoom 150"),
            Err(ArgsError::PlayToWithWindowFlag("--zoom"))
        );
    }

    // --theme names one of the five themes, in any case, for a window's run, which it makes
    // scripted; a name no theme has is refused, and a render to a file takes none.
    #[test]
    fn a_scripted_theme_is_one_of_the_five() {
        for theme in ThemeId::ALL {
            let args = parse(&format!("--theme {}", theme.name())).expect("valid");
            assert_eq!(args.script.theme, Some(theme));
        }
        let args = parse("--theme Garnet").expect("valid");
        assert_eq!(args.script.theme, Some(ThemeId::Garnet));
        assert_ne!(args.script, Script::default(), "a scripted run");
        let slate = parse("--theme Slate").expect("valid");
        assert_eq!(slate.script.theme, Some(ThemeId::Slate));
        assert!(matches!(
            parse("--theme oak"),
            Err(ArgsError::BadValue { .. })
        ));
        assert_eq!(
            parse("--load a.json --play-to a.wav --theme slate"),
            Err(ArgsError::PlayToWithWindowFlag("--theme"))
        );
    }

    // --accent takes a colour as #RRGGBB, in any case and the # optional, for a window's run,
    // which it makes scripted; anything else (a name, three digits, seven) is refused, and a
    // render to a file takes none.
    #[test]
    fn a_scripted_accent_is_a_hex_colour() {
        let blue = Some(Rgb([0x3F, 0xA7, 0xD6]));
        let args = parse("--accent #3FA7D6").expect("valid");
        assert_eq!(args.script.accent, blue);
        assert_ne!(args.script, Script::default(), "a scripted run");
        assert_eq!(parse("--accent 3fa7d6").expect("valid").script.accent, blue);
        for refused in ["blue", "#36D", "#3FA7D6F", "#3FA7DG", "+3FA7D6"] {
            assert!(
                matches!(
                    parse(&format!("--accent {refused}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{refused}"
            );
        }
        assert_eq!(
            parse("--load a.json --play-to a.wav --accent #3FA7D6"),
            Err(ArgsError::PlayToWithWindowFlag("--accent"))
        );
    }

    // --note-color takes a colour as --accent does, beside it and apart from it, for a window's
    // run; anything else is refused, and a render to a file takes none.
    #[test]
    fn a_scripted_note_colour_is_a_hex_colour() {
        let args = parse("--note-color 6cc24a --accent #3FA7D6").expect("valid");
        assert_eq!(args.script.note_color, Some(Rgb([0x6C, 0xC2, 0x4A])));
        assert_eq!(args.script.accent, Some(Rgb([0x3F, 0xA7, 0xD6])));
        assert!(matches!(
            parse("--note-color green"),
            Err(ArgsError::BadValue { .. })
        ));
        assert_eq!(
            parse("--load a.json --play-to a.wav --note-color #3FA7D6"),
            Err(ArgsError::PlayToWithWindowFlag("--note-color"))
        );
    }

    // --roll-scale names a scale as the roll's chooser does, a hyphen for each space, any case,
    // or off; a name the chooser has not is refused, and a render to a file takes none.
    #[test]
    fn a_scripted_roll_scale_is_named_as_the_chooser_names_it() {
        use crate::ui::scale::ScaleMode;
        for (name, mode) in [
            ("minor-pentatonic", ScaleMode::MinorPentatonic),
            ("Harmonic-Minor", ScaleMode::HarmonicMinor),
            ("blues", ScaleMode::Blues),
            ("off", ScaleMode::Off),
        ] {
            let args = parse(&format!("--roll-scale {name}")).expect("valid");
            assert_eq!(args.script.roll_scale, Some(mode), "{name}");
        }
        for refused in ["minor_pentatonic", "pentatonic", "scale-of"] {
            assert!(
                matches!(
                    parse(&format!("--roll-scale {refused}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{refused}"
            );
        }
        assert_eq!(
            parse("--load a.json --play-to a.wav --roll-scale blues"),
            Err(ArgsError::PlayToWithWindowFlag("--roll-scale"))
        );
    }

    // The window's extra flags come out of the line, the rest stays for Args in its order; a
    // flag given twice or a value other than on/off is refused.
    #[test]
    fn the_extra_flags_come_out_and_leave_the_rest() {
        let mut line = words(
            "--load a.json --open-adder --hints on --open-instrument channel:3 --panels rack",
        );
        let extras = Extras::take(&mut line).expect("valid");
        assert_eq!(
            extras,
            Extras {
                open_adder: true,
                hints: Some(true),
                open_instrument: Some(3),
            }
        );
        assert!(Extras::take(&mut words("--open-instrument effect:1")).is_err());
        assert!(extras.scripted());
        assert_eq!(line, words("--load a.json --panels rack"));
        assert_eq!(
            Extras::take(&mut words("")).expect("valid"),
            Extras::default()
        );
        assert_eq!(
            Extras::take(&mut words("--hints maybe")),
            Err(bad_value("--hints", "on or off", "maybe".to_owned()))
        );
        assert_eq!(
            Extras::take(&mut words("--hints")),
            Err(ArgsError::MissingValue("--hints".to_owned()))
        );
        assert_eq!(
            Extras::take(&mut words("--open-adder --open-adder")),
            Err(ArgsError::Repeated("--open-adder".to_owned()))
        );
    }

    // `--show export`, `export-report`, `edit-menu`, `help`, `jam`, `jam-window` and `meters`
    // come out of the line; a missing, unknown or repeated value is refused.
    #[test]
    fn show_comes_out_of_the_line() {
        let mut line = words("--load a.json --show export --panels rack");
        assert_eq!(Shown::take(&mut line), Ok(Some(Shown::Export)));
        assert_eq!(line, words("--load a.json --panels rack"));
        assert_eq!(
            Shown::take(&mut words("--show edit-menu")),
            Ok(Some(Shown::EditMenu))
        );
        assert_eq!(
            Shown::take(&mut words("--show help")),
            Ok(Some(Shown::Help(0)))
        );
        assert_eq!(
            Shown::take(&mut words("--show help:5")),
            Ok(Some(Shown::Help(4)))
        );
        assert_eq!(
            Shown::take(&mut words("--show help:0")),
            Err(bad_value(
                "--show",
                "export, export-report, edit-menu, help[:<n>], jam, jam-window or meters",
                "help:0".to_owned()
            ))
        );
        assert_eq!(Shown::take(&mut words("--load a.json")), Ok(None));
        assert_eq!(
            Shown::take(&mut words("--show")),
            Err(ArgsError::MissingValue("--show".to_owned()))
        );
        assert_eq!(
            Shown::take(&mut words("--show jam")),
            Ok(Some(Shown::Jam { window: false }))
        );
        assert_eq!(
            Shown::take(&mut words("--show jam-window")),
            Ok(Some(Shown::Jam { window: true }))
        );
        assert_eq!(
            Shown::take(&mut words("--show export-report")),
            Ok(Some(Shown::ExportReport))
        );
        assert_eq!(
            Shown::take(&mut words("--show meters")),
            Ok(Some(Shown::Meters))
        );
        assert_eq!(
            Shown::take(&mut words("--show menu")),
            Err(bad_value(
                "--show",
                "export, export-report, edit-menu, help[:<n>], jam, jam-window or meters",
                "menu".to_owned()
            ))
        );
        assert_eq!(
            Shown::take(&mut words("--show export --show export")),
            Err(ArgsError::Repeated("--show".to_owned()))
        );
    }

    // `--scroll end` comes out of the line; another value, a missing one and a repeat are
    // refused.
    #[test]
    fn scroll_end_comes_out_of_the_line() {
        let mut line = words("--load a.json --scroll end --panels piano-roll");
        assert_eq!(take_scroll(&mut line), Ok(true));
        assert_eq!(line, words("--load a.json --panels piano-roll"));
        assert_eq!(take_scroll(&mut words("--load a.json")), Ok(false));
        assert_eq!(
            take_scroll(&mut words("--scroll start")),
            Err(bad_value("--scroll", "end", "start".to_owned()))
        );
        assert_eq!(
            take_scroll(&mut words("--scroll")),
            Err(ArgsError::MissingValue("--scroll".to_owned()))
        );
        assert_eq!(
            take_scroll(&mut words("--scroll end --scroll end")),
            Err(ArgsError::Repeated("--scroll".to_owned()))
        );
    }

    // `--drag-over channel:<id>` comes out of the line; a value that names no channel id is
    // refused.
    #[test]
    fn drag_over_comes_out_of_the_line() {
        let mut line = words("--load a.json --drag-over channel:2 --panels rack");
        assert_eq!(take_drag_over(&mut line), Ok(Some(2)));
        assert_eq!(line, words("--load a.json --panels rack"));
        assert_eq!(take_drag_over(&mut words("--panels rack")), Ok(None));
        assert_eq!(
            take_drag_over(&mut words("--drag-over 2")),
            Err(bad_value("--drag-over", "channel:<id>", "2".to_owned()))
        );
        let mut line = words("--channel-menu channel:5 --panels rack");
        assert_eq!(take_channel_menu(&mut line), Ok(Some(5)));
        assert_eq!(line, words("--panels rack"));
        assert_eq!(
            take_channel_menu(&mut words("--channel-menu channel:x")),
            Err(bad_value(
                "--channel-menu",
                "channel:<id>",
                "channel:x".to_owned()
            ))
        );
        // Help guide: `--select-clip clip:<id>` likewise.
        let mut line = words("--select-clip clip:3 --panels playlist");
        assert_eq!(take_select_clip(&mut line), Ok(Some(3)));
        assert_eq!(line, words("--panels playlist"));
        assert_eq!(
            take_select_clip(&mut words("--select-clip 3")),
            Err(bad_value("--select-clip", "clip:<id>", "3".to_owned()))
        );
    }

    // `--curve-menu automation:<id>` comes out of the line, the rest kept in
    // order; a value that names no automation is refused.
    #[test]
    fn curve_menu_comes_out_of_the_line() {
        let mut line = words("--load a.json --curve-menu automation:1 --panels playlist");
        assert_eq!(take_curve_menu(&mut line), Ok(Some(1)));
        assert_eq!(line, words("--load a.json --panels playlist"));
        assert_eq!(take_curve_menu(&mut words("--panels playlist")), Ok(None));
        assert_eq!(
            take_curve_menu(&mut words("--curve-menu channel:1")),
            Err(bad_value(
                "--curve-menu",
                "automation:<id>",
                "channel:1".to_owned()
            ))
        );
    }

    // `--slot-menu insert:<id>,slot:<n>` comes out of the line, the rest kept in order; a value
    // missing its insert or its slot, or with a slot past 255, is refused.
    #[test]
    fn slot_menu_comes_out_of_the_line() {
        let mut line = words("--load a.json --slot-menu insert:12,slot:9 --panels mixer");
        assert_eq!(take_slot_menu(&mut line), Ok(Some((12, 9))));
        assert_eq!(line, words("--load a.json --panels mixer"));
        assert_eq!(take_slot_menu(&mut words("--panels mixer")), Ok(None));
        for value in [
            "insert:12",
            "slot:9",
            "insert:12,slot:256",
            "insert:x,slot:1",
        ] {
            assert_eq!(
                take_slot_menu(&mut words(&format!("--slot-menu {value}"))),
                Err(bad_value(
                    "--slot-menu",
                    "insert:<id>,slot:<n>",
                    value.to_owned()
                ))
            );
        }
    }

    // `--library-menu device:<port>` comes out of the line whole, a port name with a space in
    // it too, the rest kept in order; a value that names no device is refused.
    #[test]
    fn library_menu_comes_out_of_the_line() {
        let mut line = vec![
            "--panels".to_owned(),
            "browser".to_owned(),
            "--library-menu".to_owned(),
            "device:Port A".to_owned(),
        ];
        assert_eq!(take_library_menu(&mut line), Ok(Some("Port A".to_owned())));
        assert_eq!(line, words("--panels browser"));
        assert_eq!(take_library_menu(&mut words("--panels browser")), Ok(None));
        for value in ["device:", "channel:1"] {
            assert_eq!(
                take_library_menu(&mut words(&format!("--library-menu {value}"))),
                Err(bad_value(
                    "--library-menu",
                    "device:<port>",
                    value.to_owned()
                ))
            );
        }
    }

    // `--library-preview <set.sfz>` comes out of the line; a missing value, a file that is no
    // set's .sfz and a repeat are refused.
    #[test]
    fn the_library_preview_comes_out_of_the_line() {
        let mut line = words("--load a.json --library-preview sets/pad/pad.sfz --play-to b.wav");
        assert_eq!(
            take_library_preview(&mut line),
            Ok(Some(PathBuf::from("sets/pad/pad.sfz")))
        );
        assert_eq!(line, words("--load a.json --play-to b.wav"));
        assert_eq!(take_library_preview(&mut words("--load a.json")), Ok(None));
        assert_eq!(
            take_library_preview(&mut words("--library-preview")),
            Err(ArgsError::MissingValue("--library-preview".to_owned()))
        );
        assert_eq!(
            take_library_preview(&mut words("--library-preview kick.wav")),
            Err(bad_value(
                "--library-preview",
                "an instrument set's .sfz file",
                "kick.wav".to_owned()
            ))
        );
        assert_eq!(
            take_library_preview(&mut words(
                "--library-preview a.sfz --library-preview b.sfz"
            )),
            Err(ArgsError::Repeated("--library-preview".to_owned()))
        );
    }

    // `--screenshot-window main|instrument|settings|help|params|<panel>` comes out of the line; a
    // missing, unknown or repeated value is refused; without it the screenshot is of the main
    // window.
    #[test]
    fn the_screenshot_window_comes_out_of_the_line() {
        let mut line = words("--load a.json --screenshot-window instrument --screenshot b.png");
        assert_eq!(
            take_shot_window(&mut line),
            Ok(Some(ShotWindow::Instrument))
        );
        assert_eq!(line, words("--load a.json --screenshot b.png"));
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window main")),
            Ok(Some(ShotWindow::Main))
        );
        assert_eq!(take_shot_window(&mut words("--load a.json")), Ok(None));
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window settings")),
            Ok(Some(ShotWindow::Settings))
        );
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window help")),
            Ok(Some(ShotWindow::Help))
        );
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window params")),
            Ok(Some(ShotWindow::Params))
        );
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window jam")),
            Ok(Some(ShotWindow::Jam))
        );
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window meters")),
            Ok(Some(ShotWindow::Meters))
        );
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window")),
            Err(ArgsError::MissingValue("--screenshot-window".to_owned()))
        );
        // A stacked panel names its own window, popped out; the Library, no stacked panel,
        // has none. (Pins moved: "mixer" was the refused value before panels popped out;
        // "meters" joined the list with the Meters window.)
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window mixer")),
            Ok(Some(ShotWindow::Panel(Panel::Mixer)))
        );
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window piano-roll")),
            Ok(Some(ShotWindow::Panel(Panel::PianoRoll)))
        );
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window browser")),
            Err(bad_value(
                "--screenshot-window",
                "main, instrument, settings, help, meters, params, sample-editor, jam, \
                 rack, playlist, piano-roll or mixer",
                "browser".to_owned()
            ))
        );
        // `--open-sample-editor channel:<id>` or `clip:<id>` with its selection, `<from>-<to>`;
        // another target, a selection alone, or one not two numbers, is refused.
        assert_eq!(
            take_sample_editor(&mut words(
                "--open-sample-editor channel:2 --sample-editor-select 1000-2000"
            )),
            Ok(Some(EditorAtStart {
                on: EditorOn::Channel(2),
                select: Some((1000, 2000)),
                size: None
            }))
        );
        assert_eq!(
            take_sample_editor(&mut words("--open-sample-editor channel:1")),
            Ok(Some(EditorAtStart {
                on: EditorOn::Channel(1),
                select: None,
                size: None
            }))
        );
        assert_eq!(
            take_sample_editor(&mut words("--open-sample-editor clip:3")),
            Ok(Some(EditorAtStart {
                on: EditorOn::Clip(3),
                select: None,
                size: None
            }))
        );
        assert!(take_sample_editor(&mut words("--open-sample-editor track:1")).is_err());
        assert!(take_sample_editor(&mut words("--sample-editor-select 1-2")).is_err());
        // Its window's size, `<W>x<H>`, beside it; alone refused.
        assert_eq!(
            take_sample_editor(&mut words(
                "--open-sample-editor channel:1 --sample-editor-size 560x320"
            )),
            Ok(Some(EditorAtStart {
                on: EditorOn::Channel(1),
                select: None,
                size: Some(Size::new(560.0, 320.0))
            }))
        );
        assert!(take_sample_editor(&mut words("--sample-editor-size 560x320")).is_err());
        assert!(take_sample_editor(&mut words(
            "--open-sample-editor channel:1 --sample-editor-select 1"
        ))
        .is_err());
        assert_eq!(take_sample_editor(&mut words("--load a.json")), Ok(None));
        assert_eq!(
            take_shot_window(&mut words(
                "--screenshot-window main --screenshot-window instrument"
            )),
            Err(ArgsError::Repeated("--screenshot-window".to_owned()))
        );
        assert_eq!(ShotWindow::default(), ShotWindow::Main);
        assert_eq!(
            take_shot_window(&mut words("--screenshot-window sample-editor")),
            Ok(Some(ShotWindow::SampleEditor))
        );
    }

    #[test]
    fn the_headless_screenshot_command_parses() {
        let args = parse(
            "--load tests/fixtures/f1_four_on_floor.json --screenshot /tmp/f1.png \
             --screenshot-after 800 --quit-after 1500",
        )
        .expect("valid");
        assert_eq!(
            args,
            Args {
                project: Some(PathBuf::from("tests/fixtures/f1_four_on_floor.json")),
                window_size: Size::new(1000.0, 560.0),
                window_position: None,
                panels: Panels::default(),
                device_rate: None,
                stream_threshold: None,
                browser_root: None,
                cache_dir: None,
                vst3_presets: Vec::new(),
                midi_ports: None,
                midi_out_ports: None,
                song: false,
                stats: false,
                script: Script {
                    screenshot: Some(ScreenshotRequest {
                        path: PathBuf::from("/tmp/f1.png"),
                        after: Duration::from_millis(800),
                        every: None,
                    }),
                    quit_after: Some(Duration::from_millis(1500)),
                    open_picker: None,
                    dump_picker: None,
                    open_plugin: None,
                    open_params: None,
                    dump_params: None,
                    open_presets: None,
                    preset_filter: None,
                    load_preset: None,
                    dump_presets: None,
                    play: false,
                    play_roll: false,
                    rehearse: None,
                    null_output: false,
                    zoom: None,
                    theme: None,
                    accent: None,
                    note_color: None,
                    roll_scale: None,
                    dump_layout: None,
                    settings_size: None,
                },
                play_to: None,
                plugins: PluginFlags::default(),
            }
        );
    }

    // The picker screenshot command, and plugin places for --play-to.
    #[test]
    fn the_picker_flags_parse_and_plugin_places_go_with_play_to() {
        let args = parse(
            "--cache tests/fixtures/p7_catalogue.json --open-picker instrument              --screenshot /tmp/pick.png --screenshot-after 1500 --quit-after 2500              --dump-picker /tmp/pick.txt",
        )
        .expect("valid");
        assert_eq!(args.script.open_picker, Some(PluginKind::Instrument));
        assert_eq!(
            args.script.dump_picker,
            Some(PathBuf::from("/tmp/pick.txt"))
        );
        assert_eq!(
            args.plugins.cache,
            Some(PathBuf::from("tests/fixtures/p7_catalogue.json"))
        );
        let play = parse("--load a.json --play-to a.wav --plugin-path /a --plugin-path /b")
            .expect("valid");
        assert_eq!(
            play.plugins.dirs,
            [PathBuf::from("/a"), PathBuf::from("/b")]
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --open-picker effect"),
            Err(ArgsError::PlayToWithWindowFlag("--open-picker"))
        );
        assert!(matches!(
            parse("--open-picker synth"),
            Err(ArgsError::BadValue { .. })
        ));
        assert_eq!(
            parse("--open-plugin effect:3")
                .expect("valid")
                .script
                .open_plugin,
            Some(ProcessorOwner::Effect(EffectId(3)))
        );
        assert!(matches!(
            parse("--open-plugin insert:3"),
            Err(ArgsError::BadValue { .. })
        ));
        assert_eq!(
            parse("--open-plugin effect:1 --dump-params /tmp/params.txt")
                .expect("valid")
                .script
                .dump_params,
            Some(PathBuf::from("/tmp/params.txt"))
        );
        assert_eq!(
            parse("--open-params channel:2")
                .expect("valid")
                .script
                .open_params,
            Some(ProcessorOwner::Channel(ChannelId(2)))
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --open-params channel:1"),
            Err(ArgsError::PlayToWithWindowFlag("--open-params"))
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --dump-params p.txt"),
            Err(ArgsError::PlayToWithWindowFlag("--dump-params"))
        );
        assert_eq!(
            parse("--cache a --cache b"),
            Err(ArgsError::Repeated("--cache".into()))
        );
    }

    #[test]
    fn the_play_to_command_parses() {
        let args =
            parse("--load tests/fixtures/f1_four_on_floor.json --play-to /tmp/f1.wav --bars 2")
                .expect("valid");
        assert_eq!(
            args.play_to,
            Some(PlayTo {
                out: PathBuf::from("/tmp/f1.wav"),
                bars: 2,
                song: false,
                bits: None,
                record: None,
                record_notes: false,
                quantize: true,
                count_in: true,
                save_to: None,
                load_preset: None,
                stream_threshold: None,
                midi_events: None,
                cache_dir: None,
                vst3_presets: Vec::new(),
                dump_notes_at: None,
                midi_out_log: None,
            })
        );
        let one_bar = parse("--load f1.json --play-to f1.wav").expect("valid");
        assert_eq!(one_bar.play_to.map(|request| request.bars), Some(1));
    }

    #[test]
    fn bits_pick_the_play_to_wav_format() {
        let args = parse("--load f1.json --play-to f1.wav --bits 24").expect("valid");
        assert_eq!(
            args.play_to.and_then(|request| request.bits),
            Some(BitDepth::Int24)
        );
        assert_eq!(
            parse("--load f1.json --bits 16"),
            Err(ArgsError::BitsWithoutWavPlayTo)
        );
        assert_eq!(
            parse("--load f1.json --play-to f1.mp3 --bits 16"),
            Err(ArgsError::BitsWithoutWavPlayTo)
        );
        assert!(matches!(
            parse("--load f1.json --play-to f1.wav --bits 20"),
            Err(ArgsError::BadValue { .. })
        ));
    }

    #[test]
    fn play_to_runs_without_a_window_and_needs_a_project() {
        assert_eq!(
            parse("--play-to a.wav"),
            Err(ArgsError::PlayToWithoutProject)
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --quit-after 5"),
            Err(ArgsError::PlayToWithWindowFlag("--quit-after"))
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --window-size 800x600"),
            Err(ArgsError::PlayToWithWindowFlag("--window-size"))
        );
        assert_eq!(
            parse("--load a.json --bars 2"),
            Err(ArgsError::BarsWithoutPlayTo)
        );
        for bad in ["0", "-1", "two"] {
            assert!(
                matches!(
                    parse(&format!("--load a.json --play-to a.wav --bars {bad}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn no_flags_opens_an_empty_window_of_the_default_size() {
        let args = parse("").expect("valid");
        assert_eq!(args.project, None);
        assert_eq!(args.window_size, Size::new(1000.0, 560.0));
        assert_eq!(args.script, Script::default());
    }

    // The piano-roll screenshot command.
    #[test]
    fn panels_are_a_list_of_names_each_at_most_once() {
        let both = parse("--panels rack,piano-roll").expect("valid");
        assert_eq!(
            both.panels,
            Panels {
                rack: true,
                playlist: false,
                piano_roll: true,
                mixer: false,
                browser: false,
                settings: false,
                meters: false,
                popped: Popped::NONE,
            }
        );
        let roll =
            parse("--load p3_roll.json --panels piano-roll --window-size 1000x560").expect("valid");
        assert_eq!(
            roll.panels,
            Panels {
                rack: false,
                playlist: false,
                piano_roll: true,
                mixer: false,
                browser: false,
                settings: false,
                meters: false,
                popped: Popped::NONE,
            }
        );
        assert_eq!(parse("").expect("valid").panels, Panels::default());
        // "mixers" stands in as a name no panel has.
        for bad in [
            "",
            "rack,rack",
            "mixers",
            "mixer,mixer",
            "rack,",
            "piano-roll,rack,piano-roll",
        ] {
            assert!(
                matches!(
                    Args::parse(["--panels".to_owned(), bad.to_owned()]),
                    Err(ArgsError::BadValue { .. })
                ),
                "{bad:?}"
            );
        }
        assert_eq!(
            parse("--load a.json --play-to a.wav --panels rack"),
            Err(ArgsError::PlayToWithWindowFlag("--panels"))
        );
    }

    // --song starts the window in song mode and picks the mode --play-to renders; --panels playlist
    // shows the playlist alone for the screenshot.
    #[test]
    fn song_is_a_flag_without_a_value_that_also_sets_the_play_to_mode() {
        let args = parse("--load p4_loop.json --song --play-to a.wav --bars 3").expect("valid");
        assert!(args.song);
        assert_eq!(
            args.play_to,
            Some(PlayTo {
                out: PathBuf::from("a.wav"),
                bars: 3,
                song: true,
                bits: None,
                record: None,
                record_notes: false,
                quantize: true,
                count_in: true,
                save_to: None,
                load_preset: None,
                stream_threshold: None,
                midi_events: None,
                cache_dir: None,
                vst3_presets: Vec::new(),
                dump_notes_at: None,
                midi_out_log: None,
            })
        );
        assert!(!parse("").expect("valid").song);
        assert_eq!(
            parse("--song --load a.json").expect("valid").project,
            Some(PathBuf::from("a.json")),
            "the word after --song is a flag again"
        );
        assert_eq!(
            parse("--song --song"),
            Err(ArgsError::Repeated("--song".into()))
        );
        let shot = parse("--load p4_two_clips.json --panels playlist --window-size 1000x560")
            .expect("valid");
        assert_eq!(
            shot.panels,
            Panels {
                rack: false,
                playlist: true,
                piano_roll: false,
                mixer: false,
                browser: false,
                settings: false,
                meters: false,
                popped: Popped::NONE,
            }
        );
        assert!(matches!(
            parse("--panels playlist,playlist"),
            Err(ArgsError::BadValue { .. })
        ));
    }

    // The mixer screenshot command.
    #[test]
    fn panels_mixer_shows_the_mixer_alone() {
        let args =
            parse("--load p5_gain.json --panels mixer --window-size 1000x560").expect("valid");
        assert_eq!(
            args.panels,
            Panels {
                rack: false,
                playlist: false,
                piano_roll: false,
                mixer: true,
                browser: false,
                settings: false,
                meters: false,
                popped: Popped::NONE,
            }
        );
        assert!(parse("--panels rack,mixer").expect("valid").panels.mixer);
    }

    // `--pop-out` opens the stacked panels it names popped out of the stack, beside the panels
    // `--panels` opens (the rack by default): the stack keeps the rest. A name that is no
    // stacked panel (the Library, Settings, a typo) or one named twice is refused, it goes with
    // the window, not --play-to, and like --panels it gives the layout itself.
    #[test]
    fn pop_out_opens_stacked_panels_in_their_own_windows() {
        let args = parse("--load p3_roll.json --panels playlist --pop-out piano-roll,mixer")
            .expect("valid");
        let mut popped = Popped::NONE;
        popped.set(Panel::PianoRoll, true);
        popped.set(Panel::Mixer, true);
        assert_eq!(
            args.panels,
            Panels {
                rack: false,
                playlist: true,
                piano_roll: true,
                mixer: true,
                browser: false,
                settings: false,
                meters: false,
                popped,
            }
        );
        assert_eq!(args.panels.stacked().collect::<Vec<_>>(), [Panel::Playlist]);
        let alone = parse("--pop-out mixer").expect("valid").panels;
        assert!(alone.rack && alone.mixer && alone.popped.has(Panel::Mixer));
        assert_eq!(alone.stacked().collect::<Vec<_>>(), [Panel::Rack]);
        for refused in ["browser", "settings", "roll", "mixer,mixer", "mixer,"] {
            assert!(
                matches!(
                    parse(&format!("--pop-out {refused}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{refused:?}"
            );
        }
        assert_eq!(
            parse("--load a.json --play-to a.wav --pop-out mixer"),
            Err(ArgsError::PlayToWithWindowFlag("--pop-out"))
        );
        assert!(layout_given(&words("--load a.json --pop-out mixer")));
    }

    // Recording the master through --play-to (input has no device offline), the count-in switch,
    // the project written after, the stream threshold and the browser root.
    #[test]
    fn recording_flags_go_with_play_to() {
        let args = parse(
            "--load p8_rec.json --song --play-to a.wav --bars 2 --record master --save-to out.json",
        )
        .expect("valid");
        let play = args.play_to.expect("a render");
        assert_eq!(
            (play.record, play.count_in, play.save_to),
            (
                Some(RecordSource::Master),
                true,
                Some(PathBuf::from("out.json"))
            )
        );
        let quiet =
            parse("--load a.json --play-to a.wav --record master --count-in 0").expect("valid");
        assert!(!quiet.play_to.expect("a render").count_in);
        assert_eq!(
            parse("--load a.json --play-to a.wav --record input"),
            Err(ArgsError::RecordInputOffline)
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --count-in 1"),
            Err(ArgsError::CountInWithoutRecord)
        );
        assert_eq!(
            parse("--load a.json --record master"),
            Err(ArgsError::WithoutPlayTo("--record"))
        );
        assert!(matches!(
            parse("--load a.json --play-to a.wav --record both"),
            Err(ArgsError::BadValue { .. })
        ));
        let window = parse(
            "--panels browser,playlist --browser-root tests/fixtures/browser --stream-threshold 0",
        )
        .expect("valid");
        assert!(window.panels.browser && window.panels.playlist);
        assert_eq!(
            window.browser_root,
            Some(PathBuf::from("tests/fixtures/browser"))
        );
        assert_eq!(window.stream_threshold, Some(0));
        assert_eq!(
            parse("--load a.json --play-to a.wav --browser-root x"),
            Err(ArgsError::PlayToWithWindowFlag("--browser-root"))
        );
    }

    // MIDI events, note recording and its quantize switch go with --play-to; the stretch cache goes
    // with both.
    #[test]
    fn midi_and_note_recording_flags_go_with_play_to() {
        let args = parse(
            "--load p9_record.json --play-to a.wav --bars 2 --midi-events ev.json \
             --record notes --count-in 0 --quantize off --save-to s.json --cache-dir /c",
        )
        .expect("valid");
        let play = args.play_to.expect("a render");
        assert_eq!(
            (
                play.record,
                play.record_notes,
                play.quantize,
                play.count_in,
                play.midi_events,
                play.cache_dir
            ),
            (
                None,
                true,
                false,
                false,
                Some(PathBuf::from("ev.json")),
                Some(PathBuf::from("/c"))
            )
        );
        // The song-take film: a scripted window with no device, a rehearsed take, shots taken
        // again; none goes with --play-to, and --screenshot-every needs --screenshot.
        let film = parse(
            "--load a.json --null-output --rehearse ev.json --screenshot s.png \
             --screenshot-after 400 --screenshot-every 300 --quit-after 9000",
        )
        .expect("valid");
        assert!(film.script.null_output);
        assert_eq!(film.script.rehearse, Some(PathBuf::from("ev.json")));
        assert_eq!(
            film.script.screenshot.and_then(|shot| shot.every),
            Some(Duration::from_millis(300))
        );
        for flag in ["--null-output", "--rehearse ev.json"] {
            assert!(matches!(
                parse(&format!("--load a.json --play-to a.wav {flag}")),
                Err(ArgsError::PlayToWithWindowFlag(_))
            ));
        }
        assert_eq!(
            parse("--load a.json --screenshot-every 300").map(|args| args.play_to),
            Err(ArgsError::IncompleteScreenshot)
        );
        // Recording v2: the read-only dump of the pattern's notes after a call.
        let dumped = parse("--load a.json --play-to a.wav --record notes --dump-notes-at 210")
            .expect("valid");
        assert_eq!(dumped.play_to.expect("a render").dump_notes_at, Some(210));
        assert_eq!(
            parse("--load a.json --dump-notes-at 3").map(|args| args.play_to),
            Err(ArgsError::WithoutPlayTo("--dump-notes-at"))
        );
        assert!(matches!(
            parse("--load a.json --play-to a.wav --dump-notes-at soon"),
            Err(ArgsError::BadValue { .. })
        ));
        let quantized = parse("--load a.json --play-to a.wav --record notes").expect("valid");
        assert!(
            quantized.play_to.expect("a render").quantize,
            "on by default"
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --quantize on"),
            Err(ArgsError::QuantizeWithoutNotes)
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --record master --quantize on"),
            Err(ArgsError::QuantizeWithoutNotes)
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --song --record notes"),
            Err(ArgsError::NotesInSong)
        );
        assert_eq!(
            parse("--load a.json --midi-events ev.json"),
            Err(ArgsError::WithoutPlayTo("--midi-events"))
        );
        assert_eq!(
            parse("--load a.json --quantize off"),
            Err(ArgsError::WithoutPlayTo("--quantize"))
        );
        assert!(matches!(
            parse("--load a.json --play-to a.wav --record notes --quantize maybe"),
            Err(ArgsError::BadValue { .. })
        ));
        let window = parse("--load a.json --cache-dir /c").expect("valid");
        assert_eq!(window.cache_dir, Some(PathBuf::from("/c")));
    }

    // The Settings window alone (it was the settings panel before), with given port
    // names or none.
    #[test]
    fn midi_ports_stand_in_for_the_systems_and_settings_is_a_panel() {
        let none = parse("--panels settings --midi-ports none").expect("valid");
        assert!(none.panels.settings && !none.panels.rack);
        assert_eq!(none.midi_ports, Some(Vec::new()));
        let two =
            Args::parse(["--midi-ports".to_owned(), "Port A,Port B".to_owned()]).expect("valid");
        assert_eq!(
            two.midi_ports,
            Some(vec!["Port A".to_owned(), "Port B".to_owned()])
        );
        assert_eq!(parse("").expect("valid").midi_ports, None);
        assert!(matches!(
            Args::parse(["--midi-ports".to_owned(), "A,,B".to_owned()]),
            Err(ArgsError::BadValue { .. })
        ));
        assert_eq!(
            parse("--load a.json --play-to a.wav --midi-ports none"),
            Err(ArgsError::PlayToWithWindowFlag("--midi-ports"))
        );
    }

    // A measured run starts playing by itself and prints what it timed and counted as it
    // closes; neither has a meaning without a window.
    #[test]
    fn play_and_stats_are_window_flags_without_a_value() {
        let args = parse("--load f1.json --play --stats --quit-after 25000").expect("valid");
        assert!(args.script.play && args.stats);
        assert_ne!(args.script, Script::default(), "a playing run is scripted");
        let quiet = parse("--load f1.json").expect("valid");
        assert!(!quiet.script.play && !quiet.stats);
        assert_eq!(
            parse("--stats").expect("valid").script,
            Script::default(),
            "printing timings alone leaves the run unscripted"
        );
        assert_eq!(
            parse("--play --play"),
            Err(ArgsError::Repeated("--play".into()))
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --play"),
            Err(ArgsError::PlayToWithWindowFlag("--play"))
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --stats"),
            Err(ArgsError::PlayToWithWindowFlag("--stats"))
        );
    }

    #[test]
    fn the_device_rate_is_a_sample_rate_and_not_for_play_to() {
        let args = parse("--load f1.json --device-rate 48000").expect("valid");
        assert_eq!(args.device_rate, Some(48_000));
        assert_eq!(parse("").expect("valid").device_rate, None);
        for bad in ["0", "7999", "384001", "48k", "-1"] {
            assert!(
                matches!(
                    parse(&format!("--device-rate {bad}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{bad}"
            );
        }
        assert_eq!(
            parse("--load a.json --play-to a.wav --device-rate 48000"),
            Err(ArgsError::PlayToWithDeviceRate)
        );
    }

    #[test]
    fn window_size_is_width_x_height() {
        let args = parse("--window-size 1280x720").expect("valid");
        assert_eq!(args.window_size, Size::new(1280.0, 720.0));
        for bad in ["1280", "0x720", "1280x", "x720", "-5x5", "1280x720x2"] {
            assert!(
                matches!(
                    parse(&format!("--window-size {bad}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{bad}"
            );
        }
    }

    // --window-position: x,y whole desktop pixels, either below 0 (a screen left of or over the
    // first); none by default; given twice or with --play-to, refused; anything else is a bad
    // value.
    #[test]
    fn window_position_is_x_comma_y() {
        let at = |line: &str| parse(line).expect("valid").window_position;
        assert_eq!(
            at("--window-position 3264,0"),
            Some(Point::new(3264.0, 0.0))
        );
        assert_eq!(
            at("--window-position -1920,40"),
            Some(Point::new(-1920.0, 40.0))
        );
        assert_eq!(at(""), None);
        for bad in ["3264", "3264x0", "a,b", "1.5,2", ",0", "0,"] {
            assert!(
                matches!(
                    parse(&format!("--window-position {bad}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{bad}"
            );
        }
        assert_eq!(
            parse("--window-position 0,0 --window-position 1,1"),
            Err(ArgsError::Repeated("--window-position".into()))
        );
        assert_eq!(
            parse("--load a.json --play-to a.wav --window-position 0,0"),
            Err(ArgsError::PlayToWithWindowFlag("--window-position"))
        );
    }

    #[test]
    fn delays_are_positive_whole_milliseconds() {
        for bad in ["0", "-1", "1.5", "soon"] {
            assert!(
                matches!(
                    parse(&format!("--quit-after {bad}")),
                    Err(ArgsError::BadValue { .. })
                ),
                "{bad}"
            );
        }
    }

    // `dawsome-app song.dawsome`, as the desktop entry starts it with a file (a double-click on
    // one in a file manager), is `--load song.dawsome`; a `.json` project is taken the same way.
    #[test]
    fn a_bare_path_is_the_project_to_open() {
        assert_eq!(parse("song.json"), parse("--load song.json"));
        let own = parse("song.dawsome").expect("parses");
        assert_eq!(own.project, Some(PathBuf::from("song.dawsome")));
        assert_eq!(Ok(own), parse("--load song.dawsome"));
        let args = parse("--song song.json --panels mixer").expect("parses");
        assert_eq!(args.project, Some(PathBuf::from("song.json")));
        assert!(args.song);
    }

    #[test]
    fn malformed_command_lines_are_named() {
        assert_eq!(
            parse("--load"),
            Err(ArgsError::MissingValue("--load".into()))
        );
        assert_eq!(parse("--fast 1"), Err(ArgsError::Unknown("--fast".into())));
        assert_eq!(
            parse("--load a.json --load b.json"),
            Err(ArgsError::Repeated("--load".into()))
        );
        assert_eq!(
            parse("a.json --load b.json"),
            Err(ArgsError::Repeated("--load".into()))
        );
        assert_eq!(parse("-x"), Err(ArgsError::Unknown("-x".into())));
        assert_eq!(
            parse("--screenshot a.png"),
            Err(ArgsError::IncompleteScreenshot)
        );
        assert_eq!(
            parse("--screenshot-after 800"),
            Err(ArgsError::IncompleteScreenshot)
        );
    }

    #[test]
    fn quitting_must_come_after_the_screenshot() {
        assert_eq!(
            parse("--screenshot a.png --screenshot-after 800 --quit-after 800"),
            Err(ArgsError::QuitBeforeScreenshot {
                quit: 800,
                shot: 800
            })
        );
        assert!(parse("--screenshot a.png --screenshot-after 800 --quit-after 801").is_ok());
        assert!(parse("--quit-after 5").is_ok());
    }

    // --callouts is on or off, once.
    #[test]
    fn the_callouts_flag_is_on_or_off() {
        assert_eq!(take_callouts(&mut words("--callouts on")), Ok(Some(true)));
        assert_eq!(take_callouts(&mut words("--callouts off")), Ok(Some(false)));
        assert_eq!(take_callouts(&mut words("--hints on")), Ok(None));
        assert_eq!(
            take_callouts(&mut words("--callouts yes")),
            Err(bad_value("--callouts", "on or off", "yes".to_owned()))
        );
    }

    // --time-signature names the signature a scripted run sets, once, as the toolbar reads it.
    #[test]
    fn the_time_signature_flag_names_a_signature() {
        use dawsome_engine::time::TimeSignature;
        let mut line = words("--load a.json --time-signature 6/8");
        assert_eq!(take_time_signature(&mut line), Ok(TimeSignature::new(6, 8)));
        assert_eq!(line, words("--load a.json"));
        assert_eq!(take_time_signature(&mut words("--load a.json")), Ok(None));
        let expected = "a time signature such as 3/4 or 6/8 (1 to 24 beats over 4, 8 or 16)";
        assert_eq!(
            take_time_signature(&mut words("--time-signature 3/2")),
            Err(bad_value("--time-signature", expected, "3/2".to_owned()))
        );
        assert_eq!(
            take_time_signature(&mut words("--time-signature 3/4 --time-signature 6/8")),
            Err(ArgsError::Repeated("--time-signature".to_owned()))
        );
    }

    // --pattern-time-signature names a pattern and its own signature, once;
    // --signature-change a tick after 0 and a signature, as often as wanted, in order.
    #[test]
    fn the_meter_flags_name_a_pattern_signature_and_changes() {
        use dawsome_engine::time::TimeSignature;
        let mut line = words(
            "--load a.json --signature-change 768:3/4 --pattern-time-signature 2:7/8 \
             --signature-change 1344:6/8",
        );
        assert_eq!(
            take_pattern_time_signature(&mut line),
            Ok(Some((2, TimeSignature::new(7, 8).expect("7/8"))))
        );
        assert_eq!(
            take_signature_changes(&mut line),
            Ok(vec![
                (768, TimeSignature::new(3, 4).expect("3/4")),
                (1344, TimeSignature::new(6, 8).expect("6/8"))
            ])
        );
        assert_eq!(line, words("--load a.json"));
        assert_eq!(
            take_signature_changes(&mut words("--load a.json")),
            Ok(vec![])
        );
        for bad in ["0:3/4", "768", "768:3/2", "x:3/4"] {
            assert_eq!(
                take_signature_changes(&mut words(&format!("--signature-change {bad}"))),
                Err(bad_value(
                    "--signature-change",
                    "a tick after 0 and a time signature such as 768:3/4",
                    bad.to_owned()
                )),
                "{bad}"
            );
        }
        assert!(take_pattern_time_signature(&mut words("--pattern-time-signature 0:3/4")).is_err());
    }

    // --settings-page names the settings panel's page a scripted run opens on, once.
    #[test]
    fn the_settings_page_flag_names_a_page() {
        use crate::ui::settings_layout::SettingsPage;
        let mut line = words("--panels settings --settings-page keys");
        assert_eq!(take_settings_page(&mut line), Ok(Some(SettingsPage::Keys)));
        assert_eq!(line, words("--panels settings"));
        assert_eq!(
            take_settings_page(&mut words("--settings-page theme")),
            Ok(Some(SettingsPage::Theme))
        );
        assert_eq!(
            take_settings_page(&mut words("--settings-page music")),
            Ok(Some(SettingsPage::Music))
        );
        assert_eq!(take_settings_page(&mut words("--load a.json")), Ok(None));
        assert_eq!(
            take_settings_page(&mut words("--settings-page audio")),
            Err(bad_value(
                "--settings-page",
                "general, keys, theme or music",
                "audio".to_owned()
            ))
        );
        assert_eq!(
            take_settings_page(&mut words("--settings-page")),
            Err(ArgsError::MissingValue("--settings-page".to_owned()))
        );
        assert_eq!(
            take_settings_page(&mut words("--settings-page keys --settings-page general")),
            Err(ArgsError::Repeated("--settings-page".to_owned()))
        );
    }
}
