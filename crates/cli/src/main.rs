//! `dawsome`, the command line.
//! - `dawsome render <project.json> <out.wav|out.mp3> [--song | --pattern <name>] [--channel
//!   <name> [--once]] [--block N] [--bars N] [--bits 16|24|32f] [--no-dither] [--input-feed <file>]
//!   [--midi-out-log <file>] [--report <file>]` renders pattern 1 (or the one `--pattern` names),
//!   or with `--song` the playlist, through `Player::process`, the same function live playback
//!   uses; `--channel` plays that channel's notes of the pattern alone, as the piano roll's Play
//!   does, `--once` a single pass; an input channel plays `--input-feed`'s frames (the file
//!   standing in for its device), else silence; `--midi-out-log` writes the messages the MIDI outs
//!   were sent, as JSON; `--report` the render's loudness and peaks (ITU-R BS.1770-5, EBU Tech 3341
//!   and 3342), as JSON.
//! - `dawsome scan [--plugin-path DIR].. [--cache FILE] [--force]` scans the CLAP and VST3
//!   plugin directories into the plugin catalogue, one child process (`dawsome scan --child
//!   <file>`) per plugin file or VST3 module.
//! - `dawsome presets --plugin clap:<id> [--plugin-path DIR].. [--cache FILE] [--cache-dir DIR]
//!   [--json]` lists the presets the plugin's file offers (CLAP's preset discovery), found by a
//!   child process (`dawsome scan --presets-child <file>`) and kept in an index file per plugin
//!   file, used again while the file and its preset folders are unchanged.
//! - `dawsome smf-import <project.json> <file.mid> <out.json> [--pattern P] [--channel C]` puts
//!   a MIDI file's notes on one channel of a pattern, as the app's Import MIDI does;
//!   `dawsome smf-export <project.json> <out.mid> [--pattern P] [--channel C]` writes them out.
//! - `dawsome export-midi <project.json> <out.mid>` writes the song (the playlist, its clips
//!   unrolled) as one MIDI file, a track per channel; `dawsome export-stems <project.json> <dir>
//!   [--bits 16|24|32f] [--no-dither]` renders it once per playlist track (the others' clips
//!   muted) and once
//!   whole into `<dir>/<project> stems/`; `dawsome export-dawproject <project.json>
//!   <out.dawproject>` packs it as a DAWproject file (Bitwig Studio, Studio One, Cubase). Each
//!   export writes a report beside what it wrote (`<file>.report.txt`, printed too) naming what
//!   did not carry over.
//! - `dawsome jam <project> <out> --genre G [--key K --scale S] [--bars 4|8] [--seed N] --role
//!   N=ROLE.. [--range N=LO-HI].. [--auto-tempo] [--print]` writes a Jam for the channels given
//!   roles into a new pattern (a ranged channel's part fitted to its keys) and saves the project
//!   with it (and the key, and with `--auto-tempo` a tempo in the genre's range); `--print`
//!   writes the pattern as JSON to stdout.
//! - `dawsome onsets <sound> [--sensitivity N] [--slice-markers] [--json]` prints the hits Find
//!   hits finds in a sound file at a sensitivity (0 to 100, 50 by default: the transient marks'
//!   own), one frame per line at the file's rate; `--slice-markers` the slice markers it would
//!   place there instead (each hit snapped to a rising zero crossing within 2 ms, at most 256);
//!   `dawsome onsets <project.json> --channel ID ...` reads that channel's sound through its
//!   edits at the project's rate, its hand-placed slice markers standing; `--json` prints one
//!   object with each hit's strength.
//! - `dawsome tempo <sound | project.json --channel ID> [--song-tempo BPM] [--json]` prints the
//!   tempo read from the sound's transient marks (the whole sound as a clip would play it, at
//!   the song's tempo: the project's, or 120 for a file) and how sure the reading is:
//!   `<milli-BPM or -> <level> <source> <ticks or ->`, or one object with `--json`.
// No unsafe code here, and none may come: the plugin hosts hold the unsafe boundary.
#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::iter;
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use dawsome_engine::compile::{CompileError, Compiler, MixerError};
use dawsome_engine::dsp::edits::{apply_in_place, marker_snap_reach};
use dawsome_engine::dsp::loudness::{Loudness, Summary};
use dawsome_engine::edit::{self, sound_edits, Edit, EditError, Touched};
use dawsome_engine::input::InputFeeds;
use dawsome_engine::jam::{
    self, Articulation, DrumMap, Genre, JamChannel, JamPattern, JamRequest, Role, Voice,
};
use dawsome_engine::midi_out;
use dawsome_engine::plan::PlayMode;
use dawsome_engine::processor::Registry;
use dawsome_engine::project::{
    ChannelId, ChannelKind, KeySignature, LoadError, PatternId, PitchClass, Project, Scale,
    DEFAULT_SENSITIVITY, MAX_KEY, MAX_SENSITIVITY, TEMPO_RANGE,
};
use dawsome_engine::realtime::{self, ControlRingFull, BLOCK_FRAMES};
use dawsome_engine::smf::{self, SmfError};
use dawsome_engine::time::MilliBpm;
use dawsome_engine::transport::Control;
use dawsome_host_clap::ClapHost;
use dawsome_host_common::catalogue::{FileStatus, PluginFormat};
use dawsome_host_common::presets::{self, PresetRequest};
use dawsome_host_common::scan::{self, ChildCommand, Scanned};
use dawsome_host_common::{PluginSetup, RenderPump};
use dawsome_host_vst3::Vst3Host;
use dawsome_media::decode::{self, DecodeError};
use dawsome_media::export::{self, Report};
use dawsome_media::record::monitor_ring;
use dawsome_media::{
    onsets, tempo, BitDepth, Dither, Encoding, MediaSounds, Playback, Sink, WriteError,
};
use thiserror::Error;

const USAGE: &str = "usage: dawsome render <project.json> <out.wav|out.mp3> [--song | --pattern NAME]
                      [--channel NAME [--once]] [--block N] [--bars N] [--bits 16|24|32f]
                      [--no-dither] [--stream-threshold FRAMES] [--plugin-path DIR].. [--cache FILE]
                      [--cache-dir DIR] [--input-feed FILE] [--midi-out-log FILE]
                      [--report FILE]
       dawsome scan [--plugin-path DIR].. [--cache FILE] [--force]
       dawsome presets --plugin clap:ID [--plugin-path DIR].. [--cache FILE] [--cache-dir DIR]
                       [--json]
       dawsome smf-import <project.json> <file.mid> <out.json> [--pattern P] [--channel C]
       dawsome smf-export <project.json> <out.mid> [--pattern P] [--channel C]
       dawsome export-midi <project.json> <out.mid>
       dawsome export-stems <project.json> <dir> [--bits 16|24|32f] [--no-dither]
                            [--plugin-path DIR].. [--cache FILE] [--cache-dir DIR]
       dawsome export-dawproject <project.json> <out.dawproject>
       dawsome jam <project.json> <out.json> --genre GENRE [--key ROOT --scale SCALE]
                   [--bars 4|8] [--seed N] --role N=ROLE.. [--range N=LO-HI]..
                   [--sustained N].. [--auto-tempo] [--print]
       dawsome onsets <sound | project.json --channel ID> [--sensitivity N]
                      [--slice-markers] [--json]
       dawsome tempo <sound | project.json --channel ID> [--song-tempo BPM] [--json]
       dawsome --version
  --song         play the playlist from tick 0 instead of looping pattern 1
  --pattern NAME  (render) loop the pattern of this name instead of pattern 1
  --channel NAME  (render) play only this channel's notes of the pattern, as the piano roll's
                 Play does: every other channel's notes and every other input channel left out,
                 the channel's sound through its insert and the mixer as ever
  --once         (render, with --channel) play the pattern once: the render is one pass long,
                 so --bars does not go with it
  --block N      frames per processing block (default 512)
  --bars N       bars to render, counted as played: loop and song-end wraps count (default 1);
                 bars of the meter that plays: the song's, with its changes, or the pattern's
                 own
  --bits         WAV sample format: 16 or 24-bit integer, or 32-bit float (default 32f); an .mp3
                 output is 320 kbps
  --no-dither    write 16 bits by plain rounding: without it a 16-bit WAV is dithered (TPDF
                 noise of one step at most, the same bytes every run); 24-bit, 32-bit float
                 and MP3 are never dithered
  --stream-threshold  audio clip files longer than this many frames (at the project's rate)
                 stream from disk (default 30 seconds of frames); 0 streams every one
  --input-feed   the sound file every input channel plays, standing in for its device (each
                 channel takes the file's channels it names), from the render's first frame;
                 at the project's rate. Without it an input channel renders silence
  --midi-out-log  write the messages input channels with a MIDI out send to FILE, as JSON:
                 each with its output frame, rack channel and bytes, then how many note ons
                 were dropped and note offs lost; the render ends with Stop, which ends the
                 notes still sounding. No MIDI port is opened. With it --block is at most
                 4096, the messages the log's ring holds between two reads
  --report       write the render's loudness and peaks to FILE, as one line of JSON: the
                 sample rate, frames and seconds, the integrated loudness (LUFS), the loudness
                 range (LU), the true peak (dBTP) and the sample peak (dBFS), measured as
                 ITU-R BS.1770-5 and EBU Tech 3341 and 3342 say, on the frames as rendered
                 (before a 16 or 24-bit or MP3 file rounds them); null where there is no value
                 (silence, or less than a gate needs); and how many samples were not numbers
                 (NaN or infinite: each measured as silence, with a warning)
  --plugin-path  look for CLAP and VST3 plugins here instead of the standard folders
                 (~/.clap and /usr/lib/clap, ~/.vst3, /usr/lib64/vst3, /usr/lib/vst3,
                 /usr/local/lib64/vst3 and /usr/local/lib/vst3; %COMMONPROGRAMFILES%\\CLAP,
                 %LOCALAPPDATA%\\Programs\\Common\\CLAP,
                 %LOCALAPPDATA%\\Programs\\Common\\VST3 and %COMMONPROGRAMFILES%\\VST3 on
                 Windows), $CLAP_PATH, $VST3_PATH and the plugins bundled with the program
                 (plugins/ beside it, or lib/dawsome/clap under its install prefix) (repeatable)
  --cache        the plugin catalogue file (default: dawsome/clap-catalogue.json in the user's
                 cache folder)
  --cache-dir    where stretched audio clips are kept (default: dawsome/stretch in the user's
                 cache folder); (presets) the preset index is kept in its presets folder
                 (default: dawsome/presets in the user's cache folder)
  --force        scan every plugin file again, also unchanged ones
  --pattern, --channel  (smf-import, smf-export) the pattern and channel a MIDI file is read
                 into or written from, by id (default: the first of each)
  --genre        (jam) lofi, boombap, trap, drill, house (or edm), phonk or afrobeats
  --key, --scale (jam) the key to write in, set on the project too: a root (C, F#, Bb) and
                 major, minor, dorian, mixolydian, harmonic-minor, pentatonic-major or
                 pentatonic-minor; both or neither (then the project's own key)
  --bars         (jam) 4 or 8 (default 4)
  --seed         (jam) the dice: the same seed writes the same pattern (default 1)
  --role N=ROLE  (jam) channel N (by id) plays ROLE: drums (General MIDI keys: kick 36, snare
                 38, clap 39, closed hat 42, open hat 46, perc 37), drums:VOICE=KEY,.. (only
                 those voices, on those keys), one voice alone on key 60 (kick, snare, clap,
                 chat, ohat, perc: a sample channel), bass, chords or melody (repeatable;
                 channels play in rack order)
  --sustained N  (jam) channel N's instrument holds its notes (keys, pads, strings): its
                 melody's notes last to the next one; without it a channel plays the melody as
                 written, for leads, plucks and bells (repeatable)
  --range N=LO-HI  (jam) the keys channel N's instrument plays, LO to HI (0 to 127): its
                 chords, bass or melody move by octaves into them, a note no octave fits left
                 out; drums never move (repeatable)
  --auto-tempo   (jam) set the project's tempo to one the seed draws inside the genre's range
  --print        (jam) write the pattern as JSON to stdout
  --plugin       (presets) the plugin whose presets to list, clap:ID (CLAP only so far)
  --json         (presets) print one JSON object: the index's status, counts and errors, and
                 the presets in the order listed
render writes pattern 1 (with --song, the playlist; with --channel, that channel's notes
alone) as a WAV or MP3 file, the same audio the app plays; scan finds the CLAP and VST3 plugins and writes the plugin catalogue; smf-import
puts a MIDI file's notes on one channel of a pattern, and smf-export writes them out as a MIDI
file.
export-midi writes the song as one MIDI file, a track per channel; export-stems writes
<dir>/<project> stems/: NN <track>.wav for each playlist track (the song with the other tracks'
clips muted) and master.wav, every one the song's whole bars; export-dawproject packs the
project as a DAWproject file, a track per channel. Each export writes a report beside what it
wrote (<file>.report.txt) naming what did not carry over, and prints it.
jam writes a pattern for the channels given roles, from the genre, the key and the seed, into a
new pattern \"Jam N\" (the project must be in 4/4, its PPQ a multiple of 8), and saves the
project to <out.json>.
A sound's edits play as the project holds them, applied before a render starts; a long edited
sound is kept in dawsome/edited in the user's cache folder. The user's cache folder is
$DAWSOME_CACHE_HOME, else $XDG_CACHE_HOME or ~/.cache on Linux and %LOCALAPPDATA% on Windows.
A project's sound paths that start with dawsome: (shipped instrument sets and starter-kit
sounds) are read from dawsome/ in the user's data folder: $DAWSOME_DATA_HOME, else
$XDG_DATA_HOME or ~/.local/share on Linux and %LOCALAPPDATA% on Windows.
A project is a .dawsome or a .json file: the same JSON, read by its content.";

/// The arguments of `dawsome render`; `block` and `bars` are at least 1.
struct RenderArgs {
    project: PathBuf,
    out: PathBuf,
    block: usize,
    bars: u32,
    /// Play the playlist rather than pattern 1. A flag, not a project field, because the play
    /// mode is playback state and is never saved.
    song: bool,
    /// The name of the pattern to play rather than pattern 1.
    pattern: Option<String>,
    /// The name of the channel whose notes of the pattern play alone (Channel mode).
    channel: Option<String>,
    /// Play the pattern once: the render is one pass long (`bars` is unused).
    once: bool,
    encoding: Encoding,
    plugins: PluginArgs,
    /// Audio clip files longer than this stream; `None` is the default, 30 s of frames.
    stream_threshold: Option<u64>,
    /// Where stretched clips are kept; `None` is the user's cache folder.
    cache_dir: Option<PathBuf>,
    /// The sound file the input channels play; `None`: they render silence.
    input_feed: Option<PathBuf>,
    /// Where the MIDI outs' messages are written; `None`: nowhere.
    midi_out_log: Option<PathBuf>,
    /// Where the loudness report is written; `None`: nothing is measured.
    report: Option<PathBuf>,
}

/// The arguments of `dawsome smf-import` and `dawsome smf-export`: the project, the other
/// paths in order, and the pattern and channel (the first of each when not given).
struct SmfArgs {
    project: PathBuf,
    paths: Vec<PathBuf>,
    pattern: Option<PatternId>,
    channel: Option<ChannelId>,
}

/// The arguments of `dawsome jam`.
struct JamArgs {
    project: PathBuf,
    out: PathBuf,
    genre: Genre,
    /// The key to write in; `None`: the project's own.
    key: Option<KeySignature>,
    bars: u32,
    seed: u64,
    /// The channels that play, their roles and ranges, in rack order.
    channels: Vec<JamChannel>,
    auto_tempo: bool,
    print: bool,
}

/// The arguments of an export: the project and where the export goes.
struct ExportArgs {
    project: PathBuf,
    out: PathBuf,
}

/// The arguments of `dawsome export-stems`: the project, the folder the stems folder goes in,
/// and how the files render.
struct StemsArgs {
    project: PathBuf,
    dir: PathBuf,
    bits: BitDepth,
    dither: Dither,
    plugins: PluginArgs,
    cache_dir: Option<PathBuf>,
}

/// One render: `project` (its sound paths relative to `base`, read from `project_path`)
/// playing `mode` for `bars` played bars into `out`.
struct RenderJob<'a> {
    project: &'a Project,
    project_path: &'a Path,
    base: &'a Path,
    out: &'a Path,
    mode: PlayMode,
    bars: u32,
    block: usize,
    encoding: Encoding,
    plugins: &'a PluginArgs,
    stream_threshold: Option<u64>,
    cache_dir: Option<PathBuf>,
    feeds: InputFeeds,
    /// Where the MIDI outs' messages are written; `None`: nowhere.
    midi_out_log: Option<&'a Path>,
    /// Where the loudness report is written; `None`: nothing is measured.
    report: Option<&'a Path>,
}

/// Where plugins are looked for and the catalogue is kept, from `--plugin-path` and `--cache`.
#[derive(Default)]
struct PluginArgs {
    dirs: Vec<PathBuf>,
    cache: Option<PathBuf>,
}

impl PluginArgs {
    /// Takes `arg` (and its value) when it is a plugin option; returns whether it was.
    fn take(
        &mut self,
        arg: &OsString,
        args: &mut impl Iterator<Item = OsString>,
    ) -> Result<bool, CliError> {
        if arg == "--plugin-path" {
            let dir = args
                .next()
                .ok_or_else(|| usage("--plugin-path needs a folder"))?;
            self.dirs.push(PathBuf::from(dir));
        } else if arg == "--cache" {
            let file = args.next().ok_or_else(|| usage("--cache needs a file"))?;
            if self.cache.replace(PathBuf::from(file)).is_some() {
                return Err(usage("--cache was given twice"));
            }
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// The setup these options give, for CLAP and VST3, with this binary as the scan child.
    fn setup(&self) -> Result<PluginSetup, CliError> {
        let program = std::env::current_exe().map_err(CliError::OwnProgram)?;
        let child = ChildCommand {
            program,
            args: vec!["scan".into(), "--child".into()],
        };
        PluginSetup::for_formats(
            PluginFormat::ALL,
            self.dirs.clone(),
            self.cache.clone(),
            child,
        )
        .ok_or(CliError::NoCacheDir)
    }
}

/// The arguments of `dawsome scan`.
struct ScanArgs {
    plugins: PluginArgs,
    force: bool,
}

/// The arguments of `dawsome presets`.
struct PresetsArgs {
    plugins: PluginArgs,
    /// The CLAP plugin's id, without `clap:`.
    plugin: String,
    cache_dir: Option<PathBuf>,
    json: bool,
}

/// Everything that can stop a command. Each message says what failed and on which file.
#[derive(Debug, Error)]
enum CliError {
    #[error("{0}\n{usage}", usage = USAGE)]
    Usage(String),
    #[error("cannot read {}: {source}", .path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot find this program's own file, which scans plugins: {0}")]
    OwnProgram(io::Error),
    #[error("project {}: {source}", .path.display())]
    LoadProject { path: PathBuf, source: LoadError },
    #[error("refusing to write {}: it is also an input file of this project", .path.display())]
    OutputIsInput { path: PathBuf },
    #[error(
        "refusing to write {} twice: the output, --midi-out-log and --report each need a file of \
         its own",
        .path.display()
    )]
    OutputTwice { path: PathBuf },
    #[error("--bars {bars} is too long for one WAV file (4 GiB at most)")]
    TooLong { bars: u32 },
    #[error("cannot write {}: {source}", .path.display())]
    Write { path: PathBuf, source: WriteError },
    #[error("cannot write {}: {source}", .path.display())]
    WriteFile { path: PathBuf, source: io::Error },
    #[error("the player refused a transport command: {0}")]
    Control(#[from] ControlRingFull),
    #[error("project {}: {source}", .path.display())]
    Mixer { path: PathBuf, source: MixerError },
    #[error(
        "there is no cache folder for the plugin catalogue: set DAWSOME_CACHE_HOME or pass --cache"
    )]
    NoCacheDir,
    #[error(transparent)]
    Scan(#[from] scan::UnsavedCatalogue),
    #[error(
        "there is no cache folder for the preset index: set DAWSOME_CACHE_HOME or pass --cache-dir"
    )]
    NoPresetDir,
    #[error("no CLAP plugin {0} was found in the plugin folders")]
    NoPlugin(String),
    #[error("cannot write the preset index {}: {source}", .path.display())]
    PresetIndex { path: PathBuf, source: io::Error },
    #[error("cannot start the render thread: {0}")]
    Thread(io::Error),
    #[error("--once: the player played on past the pattern's end, so the render is not one pass")]
    RanOn,
    #[error("{}: {source}", .path.display())]
    Smf { path: PathBuf, source: SmfError },
    #[error("the import was refused: {0}")]
    Edit(#[from] EditError),
    #[error("the Jam was refused: {0}")]
    Jam(EditError),
    #[error("project {}: a Jam writes 4/4 patterns and this project is in {signature}", .path.display())]
    JamMeter { path: PathBuf, signature: String },
    #[error("project {}: a Jam needs a PPQ that is a multiple of 8, and this project's is {ppq}", .path.display())]
    JamPpq { path: PathBuf, ppq: u16 },
    #[error("project {} has no key: give --key and --scale", .path.display())]
    NoKey { path: PathBuf },
    #[error("project {} has no channel {id}", .path.display())]
    NoChannel { path: PathBuf, id: u32 },
    #[error("project {}: channel {id} ({name}) plays no notes, so it takes no role", .path.display())]
    PlaysNoNotes {
        path: PathBuf,
        id: u32,
        name: String,
    },
    #[error("project {}: it has no pattern or no channel", .path.display())]
    NothingToTarget { path: PathBuf },
    #[error("project {}: the song is empty: no clip on the playlist", .path.display())]
    EmptySong { path: PathBuf },
    #[error("cannot make the folder {}: {source}", .path.display())]
    Folder { path: PathBuf, source: io::Error },
    #[error("cannot read the sound {}: {source}", .path.display())]
    Sound { path: PathBuf, source: DecodeError },
    #[error("project {}: channel {id} plays no sound file of its own", .path.display())]
    NoSoundFile { path: PathBuf, id: u32 },
    #[error("project {}: channel {id}'s sound cannot be read: {reason}", .path.display())]
    UnreadableSound {
        path: PathBuf,
        id: u32,
        reason: String,
    },
    #[error("cannot read the input feed {}: {source}", .path.display())]
    Feed { path: PathBuf, source: DecodeError },
    #[error("the input feed {} is at {rate} Hz and the project at {project} Hz; a feed plays at the project's rate (it is not resampled)", .path.display())]
    FeedRate {
        path: PathBuf,
        rate: u32,
        project: u32,
    },
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let result = match args.next() {
        Some(command) if command == "render" => {
            parse_render_args(args).and_then(|args| render(&args))
        }
        Some(command) if command == "smf-import" => parse_smf_args(
            args,
            3,
            "smf-import takes 3 paths (project, MIDI file, output)",
        )
        .and_then(|args| smf_import(&args)),
        Some(command) if command == "smf-export" => {
            parse_smf_args(args, 2, "smf-export takes 2 paths (project, output)")
                .and_then(|args| smf_export(&args))
        }
        Some(command) if command == "export-midi" => {
            parse_export_args(args, "export-midi").and_then(|args| export_midi(&args))
        }
        Some(command) if command == "export-stems" => {
            parse_stems_args(args).and_then(|args| export_stems(&args))
        }
        Some(command) if command == "export-dawproject" => {
            parse_export_args(args, "export-dawproject").and_then(|args| export_dawproject(&args))
        }
        Some(command) if command == "jam" => parse_jam_args(args).and_then(|args| run_jam(&args)),
        Some(command) if command == "onsets" => {
            parse_onsets_args(args).and_then(|args| run_onsets(&args))
        }
        Some(command) if command == "presets" => {
            parse_presets_args(args).and_then(|args| run_presets(&args))
        }
        Some(command) if command == "tempo" => {
            parse_tempo_args(args).and_then(|args| run_tempo(&args))
        }
        Some(command) if command == "scan" => {
            let mut args = args.peekable();
            if args.next_if(|arg| arg == "--presets-child").is_some() {
                return match presets::child_args(args) {
                    Ok((file, only)) => {
                        let code = dawsome_host_clap::presets::run_child(&file, &only);
                        ExitCode::from(u8::try_from(code).unwrap_or(1))
                    }
                    Err(usage) => {
                        eprintln!("dawsome: scan --presets-child {usage}");
                        ExitCode::from(2)
                    }
                };
            }
            if args.next_if(|arg| arg == "--child").is_some() {
                return match (args.next(), args.next()) {
                    (Some(file), None) => {
                        let file = Path::new(&file);
                        // The child loads the file as its format's host does.
                        let code = match PluginFormat::of_path(file) {
                            Some(PluginFormat::Vst3) => dawsome_host_vst3::scan::run_child(file),
                            _ => dawsome_host_clap::scan::run_child(file),
                        };
                        ExitCode::from(u8::try_from(code).unwrap_or(1))
                    }
                    _ => {
                        eprintln!("dawsome: scan --child takes one plugin file");
                        ExitCode::from(2)
                    }
                };
            }
            parse_scan_args(args).and_then(|args| run_scan(&args))
        }
        Some(flag) if flag == "--version" => {
            println!("dawsome {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(flag) if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some(other) => Err(CliError::Usage(format!(
            "unknown command '{}'",
            other.to_string_lossy()
        ))),
        None => Err(CliError::Usage("no command given".into())),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dawsome: {error}");
            // The usual convention: 2 for a mistyped command line, 1 for every other failure.
            ExitCode::from(if matches!(error, CliError::Usage(_)) {
                2
            } else {
                1
            })
        }
    }
}

fn parse_render_args(mut args: impl Iterator<Item = OsString>) -> Result<RenderArgs, CliError> {
    let mut paths = Vec::new();
    let mut block = 512;
    let mut bars = None;
    let mut song = false;
    let (mut pattern, mut channel, mut once) = (None, None, false);
    let mut bits = None;
    let mut dither = Dither::Tpdf;
    let mut plugins = PluginArgs::default();
    let mut stream_threshold = None;
    let mut cache_dir = None;
    let mut input_feed = None;
    let mut midi_out_log = None;
    let mut report = None;
    while let Some(arg) = args.next() {
        if plugins.take(&arg, &mut args)? {
            continue;
        }
        if arg == "--input-feed" {
            let file = args
                .next()
                .ok_or_else(|| usage("--input-feed needs a sound file"))?;
            if input_feed.replace(PathBuf::from(file)).is_some() {
                return Err(usage("--input-feed was given twice"));
            }
        } else if arg == "--midi-out-log" {
            let file = args
                .next()
                .ok_or_else(|| usage("--midi-out-log needs a file"))?;
            if midi_out_log.replace(PathBuf::from(file)).is_some() {
                return Err(usage("--midi-out-log was given twice"));
            }
        } else if arg == "--report" {
            let file = args.next().ok_or_else(|| usage("--report needs a file"))?;
            if report.replace(PathBuf::from(file)).is_some() {
                return Err(usage("--report was given twice"));
            }
        } else if arg == "--cache-dir" {
            let dir = args
                .next()
                .ok_or_else(|| usage("--cache-dir needs a folder"))?;
            if cache_dir.replace(PathBuf::from(dir)).is_some() {
                return Err(usage("--cache-dir was given twice"));
            }
        } else if arg == "--stream-threshold" {
            stream_threshold = Some(whole::<u64>("--stream-threshold", args.next())?);
        } else if arg == "--song" {
            song = true;
        } else if arg == "--pattern" || arg == "--channel" {
            let flag = arg.to_string_lossy().into_owned();
            let name = args
                .next()
                .ok_or_else(|| usage(&format!("{flag} needs a name")))?;
            let slot = if arg == "--pattern" {
                &mut pattern
            } else {
                &mut channel
            };
            if slot.replace(name.to_string_lossy().into_owned()).is_some() {
                return Err(usage(&format!("{flag} was given twice")));
            }
        } else if arg == "--once" {
            once = true;
        } else if arg == "--block" {
            block = positive::<NonZeroUsize>("--block", args.next())?.get();
        } else if arg == "--bars" {
            bars = Some(positive::<NonZeroU32>("--bars", args.next())?.get());
        } else if arg == "--bits" {
            bits = Some(bit_depth(args.next())?);
        } else if arg == "--no-dither" {
            dither = Dither::Off;
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(usage(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        } else {
            paths.push(PathBuf::from(arg));
        }
    }
    let [project, out] = <[PathBuf; 2]>::try_from(paths).map_err(|paths| {
        usage(&format!(
            "render takes 2 paths (project, output), got {}",
            paths.len()
        ))
    })?;
    if song && (pattern.is_some() || channel.is_some()) {
        return Err(usage(
            "--song plays the playlist: --pattern and --channel play a pattern",
        ));
    }
    if once && channel.is_none() {
        return Err(usage("--once plays a channel's notes once: give --channel"));
    }
    if once && bars.is_some() {
        return Err(usage(
            "--once renders the pattern once, one pass long: --bars does not go with it",
        ));
    }
    // The log reads the MIDI-out ring after each call: a longer call could fill it and drop
    // notes, and the log would then depend on the block size.
    if midi_out_log.is_some() && block > midi_out::RING_CAPACITY {
        return Err(usage(&format!(
            "--block is at most {} with --midi-out-log, the messages its ring holds between two reads",
            midi_out::RING_CAPACITY
        )));
    }
    // 32-bit float is the default: the format every render had before depths existed.
    // Why --no-dither is taken whatever the output: it asks for no noise, which a format that
    // is never dithered already has, so one script line serves every format.
    let encoding = Encoding::for_path(&out, bits.unwrap_or(BitDepth::Float32), dither);
    if encoding == Encoding::Mp3 && bits.is_some() {
        return Err(usage("--bits sets a WAV format; an .mp3 output has none"));
    }
    Ok(RenderArgs {
        project,
        out,
        block,
        bars: bars.unwrap_or(1),
        song,
        pattern,
        channel,
        once,
        encoding,
        plugins,
        stream_threshold,
        cache_dir,
        input_feed,
        midi_out_log,
        report,
    })
}

fn parse_smf_args(
    mut args: impl Iterator<Item = OsString>,
    paths: usize,
    wrong_count: &str,
) -> Result<SmfArgs, CliError> {
    let mut found = Vec::new();
    let (mut pattern, mut channel) = (None, None);
    while let Some(arg) = args.next() {
        if arg == "--pattern" {
            let id = positive::<NonZeroU32>("--pattern", args.next())?.get();
            pattern = Some(PatternId(id));
        } else if arg == "--channel" {
            let id = positive::<NonZeroU32>("--channel", args.next())?.get();
            channel = Some(ChannelId(id));
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(usage(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        } else {
            found.push(PathBuf::from(arg));
        }
    }
    if found.len() != paths {
        return Err(usage(wrong_count));
    }
    let project = found.remove(0);
    Ok(SmfArgs {
        project,
        paths: found,
        pattern,
        channel,
    })
}

fn parse_export_args(
    args: impl Iterator<Item = OsString>,
    command: &str,
) -> Result<ExportArgs, CliError> {
    let mut paths = Vec::new();
    for arg in args {
        if arg.to_string_lossy().starts_with('-') {
            return Err(usage(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        }
        paths.push(PathBuf::from(arg));
    }
    let [project, out] = <[PathBuf; 2]>::try_from(paths).map_err(|paths| {
        usage(&format!(
            "{command} takes 2 paths (project, output), got {}",
            paths.len()
        ))
    })?;
    Ok(ExportArgs { project, out })
}

/// `dawsome onsets`' arguments: a sound file, or a project and one of its channels.
struct OnsetsArgs {
    path: PathBuf,
    channel: Option<ChannelId>,
    sensitivity: u8,
    slice_markers: bool,
    json: bool,
}

fn parse_onsets_args(mut args: impl Iterator<Item = OsString>) -> Result<OnsetsArgs, CliError> {
    let mut paths = Vec::new();
    let mut parsed = OnsetsArgs {
        path: PathBuf::new(),
        channel: None,
        sensitivity: DEFAULT_SENSITIVITY,
        slice_markers: false,
        json: false,
    };
    while let Some(arg) = args.next() {
        let mut value = |flag: &str| {
            args.next()
                .map(|value| value.to_string_lossy().into_owned())
                .ok_or_else(|| usage(&format!("{flag} needs a value")))
        };
        if arg == "--channel" {
            let id = value("--channel")?;
            let id = id
                .parse()
                .map_err(|_| usage(&format!("--channel takes a channel ID, not '{id}'")))?;
            parsed.channel = Some(ChannelId(id));
        } else if arg == "--sensitivity" {
            let words = value("--sensitivity")?;
            parsed.sensitivity = words
                .parse()
                .ok()
                .filter(|&sensitivity| sensitivity <= MAX_SENSITIVITY)
                .ok_or_else(|| {
                    usage(&format!(
                        "--sensitivity takes 0 to {MAX_SENSITIVITY}, not '{words}'"
                    ))
                })?;
        } else if arg == "--slice-markers" {
            parsed.slice_markers = true;
        } else if arg == "--json" {
            parsed.json = true;
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(usage(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        } else {
            paths.push(PathBuf::from(arg));
        }
    }
    let [path] = <[PathBuf; 1]>::try_from(paths).map_err(|paths| {
        usage(&format!(
            "onsets takes 1 path (a sound, or a project with --channel), got {}",
            paths.len()
        ))
    })?;
    parsed.path = path;
    Ok(parsed)
}

/// The frames `dawsome onsets` reads: interleaved, their sides, their rate, and the slice
/// markers placed by hand on them (a channel's; none for a file).
struct OnsetSound {
    samples: Vec<f32>,
    sides: u8,
    rate: u32,
    hand: Vec<u64>,
}

/// The sound `args` names: the file at its own rate (its first two sides, as a channel plays
/// it), or the channel's sound through its edits at the project's rate, as the sample editor
/// shows it.
fn onset_sound(args: &OnsetsArgs) -> Result<OnsetSound, CliError> {
    let Some(id) = args.channel else {
        let decoded = decode::decode(&args.path).map_err(|source| CliError::Sound {
            path: args.path.clone(),
            source,
        })?;
        let sides = decoded.channels.clamp(1, 2);
        let samples = decoded
            .samples
            .chunks(decoded.channels.max(1))
            .flat_map(|frame| frame.iter().take(sides).copied())
            .collect();
        return Ok(OnsetSound {
            samples,
            sides: u8::try_from(sides).unwrap_or(2),
            rate: decoded.sample_rate,
            hand: Vec::new(),
        });
    };
    let project = load_project(&args.path)?;
    let channel = project
        .channels
        .get(&id)
        .ok_or_else(|| CliError::NoChannel {
            path: args.path.clone(),
            id: id.0,
        })?;
    if !channel.plays_a_file() || channel.sample.as_os_str().is_empty() {
        return Err(CliError::NoSoundFile {
            path: args.path.clone(),
            id: id.0,
        });
    }
    let dir = args.path.parent().unwrap_or(Path::new(""));
    let loaded = dawsome_media::load_channel_sample(dir, &channel.sample, project.sample_rate);
    if loaded.file_rate.is_none() {
        let reason = loaded
            .notices
            .first()
            .map_or_else(|| "it holds no sound".to_owned(), ToString::to_string);
        return Err(CliError::UnreadableSound {
            path: args.path.clone(),
            id: id.0,
            reason,
        });
    }
    let sides = loaded.buffer.channels().clamp(1, 2);
    let mut samples = loaded.buffer.samples().to_vec();
    for op in &channel.edits.ops {
        apply_in_place(&mut samples, usize::from(sides), op);
    }
    Ok(OnsetSound {
        samples,
        sides,
        rate: project.sample_rate,
        hand: channel.edits.markers.clone(),
    })
}

fn run_onsets(args: &OnsetsArgs) -> Result<(), CliError> {
    let sound = onset_sound(args)?;
    let rise = onsets::rise_at(args.sensitivity);
    let hits = onsets::Energies::of_samples(&sound.samples, sound.sides).pick(rise);
    let found = args.slice_markers.then(|| {
        let reach = marker_snap_reach(sound.rate);
        let snapped = onsets::snapped(&hits, &sound.samples, sound.sides, reach);
        let frames = (sound.samples.len() / usize::from(sound.sides)) as u64;
        sound_edits::found_markers(snapped, &sound.hand, sound.rate, frames)
    });
    let mut out = String::new();
    if args.json {
        let hits: Vec<serde_json::Value> = hits
            .iter()
            .map(|hit| serde_json::json!({ "frame": hit.frame, "strength": hit.strength }))
            .collect();
        let mut printed = serde_json::json!({
            "sensitivity": args.sensitivity,
            "rise": rise,
            "rate": sound.rate,
            "hits": hits,
        });
        if let Some(found) = &found {
            printed["slice_markers"] = serde_json::json!(found.frames);
            printed["found"] = serde_json::json!(found.found);
        }
        out.push_str(&printed.to_string());
        out.push('\n');
    } else {
        let frames: Vec<u64> = match &found {
            Some(found) => found.frames.clone(),
            None => hits.iter().map(|hit| hit.frame).collect(),
        };
        for frame in frames {
            out.push_str(&format!("{frame}\n"));
        }
    }
    io::stdout()
        .write_all(out.as_bytes())
        .map_err(|source| CliError::WriteFile {
            path: PathBuf::from("<stdout>"),
            source,
        })
}

/// `dawsome tempo`'s arguments: a sound or a project's channel (as `onsets` reads it), the
/// song's tempo the half/double rule reads by, and the output's form.
struct TempoArgs {
    sound: OnsetsArgs,
    song: Option<MilliBpm>,
}

fn parse_tempo_args(args: impl Iterator<Item = OsString>) -> Result<TempoArgs, CliError> {
    let mut song = None;
    let mut rest = Vec::new();
    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        if arg == "--song-tempo" {
            let words = args
                .next()
                .map(|value| value.to_string_lossy().into_owned())
                .ok_or_else(|| usage("--song-tempo needs a value"))?;
            let tempo = words
                .parse::<f64>()
                .ok()
                .and_then(MilliBpm::from_bpm)
                .filter(|tempo| TEMPO_RANGE.contains(&tempo.0))
                .ok_or_else(|| {
                    usage(&format!("--song-tempo takes a tempo in BPM, not '{words}'"))
                })?;
            song = Some(tempo);
        } else if arg == "--sensitivity" || arg == "--slice-markers" {
            return Err(usage(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        } else {
            rest.push(arg);
        }
    }
    let sound = parse_onsets_args(rest.into_iter()).map_err(|error| match error {
        CliError::Usage(text) => usage(&text.replace("onsets takes", "tempo takes")),
        other => other,
    })?;
    Ok(TempoArgs { sound, song })
}

fn run_tempo(args: &TempoArgs) -> Result<(), CliError> {
    let sound = onset_sound(&args.sound)?;
    // The song a file's reading is asked for: 120 BPM in 4/4 at 96 ticks a beat, as a new
    // project is; a channel's, its project's tempo and signature at the start.
    let (tempo, bar_ticks, ppq) = match args.sound.channel {
        Some(_) => {
            let project = load_project(&args.sound.path)?;
            let bar = project.time_signature.bar_ticks(project.ppq).0;
            (project.tempo, bar, project.ppq)
        }
        None => (MilliBpm(120_000), 384, 96),
    };
    let song = args.song.unwrap_or(tempo);
    let (_, analysis) = tempo::of_samples(&sound.samples, sound.sides, sound.rate);
    let frames = (sound.samples.len() / usize::from(sound.sides.max(1))) as u64;
    let part = tempo::Part { start: 0, frames };
    let reading = analysis.read(part, song.0, bar_ticks, u32::from(ppq));
    let out = if args.sound.json {
        serde_json::json!({
            "level": reading.level.word(),
            "source": reading.source.word(),
            "mbpm": reading.mbpm,
            "ticks": reading.ticks,
            "rate": sound.rate,
            "song_mbpm": song.0,
        })
        .to_string()
    } else {
        let or_dash = |value: Option<String>| value.unwrap_or_else(|| "-".to_owned());
        format!(
            "{} {} {} {}",
            or_dash(reading.mbpm.map(|mbpm| mbpm.to_string())),
            reading.level.word(),
            reading.source.word(),
            or_dash(reading.ticks.map(|ticks| ticks.to_string())),
        )
    };
    io::stdout()
        .write_all(format!("{out}\n").as_bytes())
        .map_err(|source| CliError::WriteFile {
            path: PathBuf::from("<stdout>"),
            source,
        })
}

fn parse_jam_args(mut args: impl Iterator<Item = OsString>) -> Result<JamArgs, CliError> {
    let mut paths = Vec::new();
    let (mut genre, mut root, mut scale) = (None, None, None);
    let (mut bars, mut seed) = (4, 1);
    let mut roles: Vec<(ChannelId, Role)> = Vec::new();
    let mut ranges: Vec<(ChannelId, (u8, u8))> = Vec::new();
    let mut sustained: Vec<ChannelId> = Vec::new();
    let (mut auto_tempo, mut print) = (false, false);
    while let Some(arg) = args.next() {
        let mut value = |flag: &str| {
            args.next()
                .map(|value| value.to_string_lossy().into_owned())
                .ok_or_else(|| usage(&format!("{flag} needs a value")))
        };
        if arg == "--genre" {
            let word = value("--genre")?;
            genre = Some(word.parse::<Genre>().map_err(|e| usage(&e.to_string()))?);
        } else if arg == "--key" {
            let word = value("--key")?;
            root = Some(
                word.parse::<PitchClass>()
                    .map_err(|e| usage(&e.to_string()))?,
            );
        } else if arg == "--scale" {
            let word = value("--scale")?;
            scale = Some(word.parse::<Scale>().map_err(|e| usage(&e.to_string()))?);
        } else if arg == "--bars" {
            bars = positive::<u32>("--bars", args.next())?;
            if bars != 4 && bars != 8 {
                return Err(usage("--bars is 4 or 8"));
            }
        } else if arg == "--seed" {
            seed = whole::<u64>("--seed", args.next())?;
        } else if arg == "--role" {
            let (id, role) = parse_role(&value("--role")?)?;
            if roles.iter().any(|(given, _)| *given == id) {
                return Err(usage(&format!("channel {} was given two roles", id.0)));
            }
            roles.push((id, role));
        } else if arg == "--range" {
            let (id, range) = parse_range(&value("--range")?)?;
            if ranges.iter().any(|(given, _)| *given == id) {
                return Err(usage(&format!("channel {} was given two ranges", id.0)));
            }
            ranges.push((id, range));
        } else if arg == "--sustained" {
            sustained.push(ChannelId(positive::<u32>("--sustained", args.next())?));
        } else if arg == "--auto-tempo" {
            auto_tempo = true;
        } else if arg == "--print" {
            print = true;
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(usage(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        } else {
            paths.push(PathBuf::from(arg));
        }
    }
    let [project, out] = <[PathBuf; 2]>::try_from(paths).map_err(|paths| {
        usage(&format!(
            "jam takes 2 paths (project, output), got {}",
            paths.len()
        ))
    })?;
    let genre = genre.ok_or_else(|| usage("jam needs --genre"))?;
    let key = match (root, scale) {
        (Some(root), Some(scale)) => Some(KeySignature { root, scale }),
        (None, None) => None,
        _ => return Err(usage("--key and --scale go together")),
    };
    if roles.is_empty() {
        return Err(usage("jam needs at least one --role"));
    }
    if let Some(id) = sustained
        .iter()
        .find(|id| roles.iter().all(|(given, _)| given != *id))
    {
        return Err(usage(&format!(
            "--sustained names channel {}, which has no --role",
            id.0
        )));
    }
    if let Some((id, _)) = ranges
        .iter()
        .find(|(id, _)| roles.iter().all(|(given, _)| given != id))
    {
        return Err(usage(&format!(
            "--range names channel {}, which has no --role",
            id.0
        )));
    }
    // Rack order, as the app gives them, so one seed writes the same pattern from either.
    roles.sort_by_key(|(id, _)| *id);
    let channels = roles
        .into_iter()
        .map(|(channel, role)| JamChannel {
            channel,
            role,
            range: ranges
                .iter()
                .find(|(id, _)| *id == channel)
                .map(|&(_, range)| range),
            articulation: if sustained.contains(&channel) {
                Articulation::Sustained
            } else {
                Articulation::Plucked
            },
        })
        .collect();
    Ok(JamArgs {
        project,
        out,
        genre,
        key,
        bars,
        seed,
        channels,
        auto_tempo,
        print,
    })
}

/// A `--range` value: `N=LO-HI`, keys 0 to 127 with LO at most HI.
fn parse_range(text: &str) -> Result<(ChannelId, (u8, u8)), CliError> {
    let refused = || {
        usage(&format!(
            "--range {text}: expected N=LO-HI, two keys from 0 to 127, the lower first (2=26-45)"
        ))
    };
    let (channel, keys) = text.split_once('=').ok_or_else(refused)?;
    let (low, high) = keys.split_once('-').ok_or_else(refused)?;
    let id = channel.parse::<u32>().map_err(|_| refused())?;
    let key = |text: &str| {
        text.parse::<u8>()
            .ok()
            .filter(|&key| key <= MAX_KEY)
            .ok_or_else(refused)
    };
    let (low, high) = (key(low)?, key(high)?);
    if low > high {
        return Err(refused());
    }
    Ok((ChannelId(id), (low, high)))
}

/// A `--role` value: `N=drums`, `N=drums:VOICE=KEY,..`, `N=VOICE` (one voice on key 60),
/// `N=bass`, `N=chords` or `N=melody`.
fn parse_role(text: &str) -> Result<(ChannelId, Role), CliError> {
    let refused = || {
        usage(&format!(
            "--role {text}: expected N=drums, N=drums:kick=36,snare=38,.., N=kick (or snare, clap, chat, ohat, perc), N=bass, N=chords or N=melody"
        ))
    };
    let (channel, what) = text.split_once('=').ok_or_else(refused)?;
    let id = channel.parse::<u32>().map_err(|_| refused())?;
    let role = match what {
        "drums" => Role::Drums(DrumMap::GM),
        "bass" => Role::Bass,
        "chords" => Role::Chords,
        "melody" => Role::Melody,
        _ => match what.strip_prefix("drums:") {
            Some(pairs) => {
                let mut map = DrumMap::default();
                for pair in pairs.split(',') {
                    let (voice, key) = pair.split_once('=').ok_or_else(refused)?;
                    let voice = Voice::from_id(voice).ok_or_else(refused)?;
                    let key = key
                        .parse::<u8>()
                        .ok()
                        .filter(|&key| key <= MAX_KEY)
                        .ok_or_else(refused)?;
                    map = map.with(voice, Some(key));
                }
                Role::Drums(map)
            }
            None => Role::Drums(DrumMap::single(Voice::from_id(what).ok_or_else(refused)?)),
        },
    };
    Ok((ChannelId(id), role))
}

fn parse_stems_args(mut args: impl Iterator<Item = OsString>) -> Result<StemsArgs, CliError> {
    let mut paths = Vec::new();
    let mut bits = None;
    let mut dither = Dither::Tpdf;
    let mut plugins = PluginArgs::default();
    let mut cache_dir = None;
    while let Some(arg) = args.next() {
        if plugins.take(&arg, &mut args)? {
            continue;
        }
        if arg == "--bits" {
            bits = Some(bit_depth(args.next())?);
        } else if arg == "--no-dither" {
            dither = Dither::Off;
        } else if arg == "--cache-dir" {
            let dir = args
                .next()
                .ok_or_else(|| usage("--cache-dir needs a folder"))?;
            if cache_dir.replace(PathBuf::from(dir)).is_some() {
                return Err(usage("--cache-dir was given twice"));
            }
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(usage(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        } else {
            paths.push(PathBuf::from(arg));
        }
    }
    let [project, dir] = <[PathBuf; 2]>::try_from(paths).map_err(|paths| {
        usage(&format!(
            "export-stems takes 2 paths (project, folder), got {}",
            paths.len()
        ))
    })?;
    Ok(StemsArgs {
        project,
        dir,
        // 32-bit float, as a render writes unless told otherwise.
        bits: bits.unwrap_or(BitDepth::Float32),
        dither,
        plugins,
        cache_dir,
    })
}

/// The value after `--bits` as a WAV sample format.
fn bit_depth(value: Option<OsString>) -> Result<BitDepth, CliError> {
    let value = value.ok_or_else(|| usage("--bits needs a value"))?;
    value.to_str().and_then(BitDepth::parse).ok_or_else(|| {
        let shown = value.to_string_lossy();
        usage(&format!("--bits expects 16, 24 or 32f, got '{shown}'"))
    })
}

fn parse_scan_args(mut args: impl Iterator<Item = OsString>) -> Result<ScanArgs, CliError> {
    let mut plugins = PluginArgs::default();
    let mut force = false;
    while let Some(arg) = args.next() {
        if plugins.take(&arg, &mut args)? {
            continue;
        }
        if arg == "--force" {
            force = true;
        } else {
            return Err(usage(&format!(
                "unknown argument '{}'",
                arg.to_string_lossy()
            )));
        }
    }
    Ok(ScanArgs { plugins, force })
}

/// Prints what a scan loaded this time, one line a file, then the counts.
fn print_scan(scanned: &Scanned) {
    for record in &scanned.report.scanned {
        let file = record.file.display();
        match (record.status, &record.reason) {
            (FileStatus::Failed, Some(reason)) => println!("scanned {file}: failed ({reason})"),
            _ => println!("scanned {file}: {} plugins", record.plugins.len()),
        }
    }
    println!("{}", scanned.report.summary());
}

fn run_scan(args: &ScanArgs) -> Result<(), CliError> {
    let scanned = args.plugins.setup()?.scan(args.force);
    print_scan(&scanned);
    match scanned.unsaved {
        Some(unsaved) => Err(unsaved.into()),
        None => Ok(()),
    }
}

fn parse_presets_args(mut args: impl Iterator<Item = OsString>) -> Result<PresetsArgs, CliError> {
    let mut plugins = PluginArgs::default();
    let (mut plugin, mut cache_dir, mut json) = (None, None, false);
    while let Some(arg) = args.next() {
        if plugins.take(&arg, &mut args)? {
            continue;
        }
        if arg == "--plugin" {
            let value = args.next().ok_or_else(|| usage("--plugin needs clap:ID"))?;
            let id = value
                .to_str()
                .and_then(|value| value.strip_prefix("clap:"))
                .filter(|id| !id.is_empty())
                .ok_or_else(|| {
                    usage("--plugin takes clap:ID: only CLAP plugins list presets so far")
                })?;
            if plugin.replace(id.to_owned()).is_some() {
                return Err(usage("--plugin was given twice"));
            }
        } else if arg == "--cache-dir" {
            let dir = args
                .next()
                .ok_or_else(|| usage("--cache-dir needs a folder"))?;
            if cache_dir.replace(PathBuf::from(dir)).is_some() {
                return Err(usage("--cache-dir was given twice"));
            }
        } else if arg == "--json" {
            json = true;
        } else {
            return Err(usage(&format!(
                "unknown argument '{}'",
                arg.to_string_lossy()
            )));
        }
    }
    let plugin = plugin.ok_or_else(|| usage("presets needs --plugin clap:ID"))?;
    Ok(PresetsArgs {
        plugins,
        plugin,
        cache_dir,
        json,
    })
}

/// Lists a CLAP plugin's presets: the catalogue finds its file (a scan when it lacks it), the
/// file's preset index is read, or made by a child and saved, and the plugin's presets printed
/// as `presets::list_text` draws them, or as JSON.
fn run_presets(args: &PresetsArgs) -> Result<(), CliError> {
    let setup = args.plugins.setup()?;
    let wanted = std::collections::BTreeSet::from([(PluginFormat::Clap, args.plugin.clone())]);
    let (catalogue, _) = setup.catalogue_for_plugins(&wanted);
    let (record, _) = catalogue
        .find(PluginFormat::Clap, &args.plugin)
        .ok_or_else(|| CliError::NoPlugin(args.plugin.clone()))?;
    let dir = match &args.cache_dir {
        Some(dir) => dir.join("presets"),
        None => presets::default_dir().ok_or(CliError::NoPresetDir)?,
    };
    let program = std::env::current_exe().map_err(CliError::OwnProgram)?;
    let request = PresetRequest {
        file: record.file.clone(),
        dir,
        child: ChildCommand {
            program,
            args: vec!["scan".into(), "--presets-child".into()],
        },
        limits: presets::LIMITS,
    };
    let opened = presets::open(&request, &mut |_| {});
    let plugin = format!("clap:{}", args.plugin);
    if args.json {
        let index = &opened.index;
        let list = serde_json::json!({
            "plugin": plugin,
            "file": index.file,
            "status": index.status,
            "reason": index.reason,
            "skipped": index.skipped,
            "failed": index.failed,
            "errors": index.errors,
            "more": index.more,
            "presets": presets::rows(index, &plugin),
        });
        println!("{list}");
    } else {
        print!("{}", presets::list_text(&opened.index, &plugin));
    }
    match opened.unsaved {
        Some(source) => Err(CliError::PresetIndex {
            path: presets::index_file(&request.dir, &request.file),
            source,
        }),
        None => Ok(()),
    }
}

/// The plugin hosts a project needs: CLAP's when it names CLAP plugins, VST3's when it names
/// VST3 ones, over one catalogue.
#[derive(Default)]
struct Hosts {
    clap: Option<ClapHost>,
    vst3: Option<Vst3Host>,
}

impl Hosts {
    fn is_empty(&self) -> bool {
        self.clap.is_none() && self.vst3.is_none()
    }

    /// Each host, for the registry or the pump.
    fn boxed(&self) -> Vec<Box<dyn dawsome_engine::processor::ProcessorHost>> {
        let mut hosts: Vec<Box<dyn dawsome_engine::processor::ProcessorHost>> = Vec::new();
        if let Some(clap) = &self.clap {
            hosts.push(Box::new(clap.clone()));
        }
        if let Some(vst3) = &self.vst3 {
            hosts.push(Box::new(vst3.clone()));
        }
        hosts
    }
}

/// The hosts for `project`'s plugins, with their catalogue, after a scan when it lacks one of
/// them. What the scan reports goes to stderr.
fn plugin_hosts(project: &Project, plugins: &PluginArgs) -> Result<Hosts, CliError> {
    let clap = dawsome_host_clap::plugin_ids(project);
    let vst3 = dawsome_host_vst3::plugin_ids(project);
    if clap.is_empty() && vst3.is_empty() {
        return Ok(Hosts::default());
    }
    let wanted = clap
        .iter()
        .map(|id| (PluginFormat::Clap, id.clone()))
        .chain(
            vst3.iter()
                .map(|id| (PluginFormat::Vst3, canonical_vst3(id))),
        )
        .collect();
    let (catalogue, scanned) = plugins.setup()?.catalogue_for_plugins(&wanted);
    if let Some(unsaved) = scanned.and_then(|scanned| scanned.unsaved) {
        eprintln!("dawsome: warning: {unsaved}");
    }
    Ok(Hosts {
        clap: (!clap.is_empty()).then(|| ClapHost::new(catalogue.clone())),
        vst3: (!vst3.is_empty()).then(|| Vst3Host::new(catalogue)),
    })
}

/// A VST3 class id as the catalogue writes it (upper-case hex), whatever case a project wrote.
fn canonical_vst3(id: &str) -> String {
    dawsome_host_vst3::parse_class_id(id).map_or_else(
        || id.to_owned(),
        |cid| dawsome_host_vst3::class_id_text(&cid),
    )
}

/// The plugins' main-thread work while a render runs; each new failure goes to stderr as one
/// write, so a plugin printing from its own threads cannot split the line.
fn pump(pump: Option<&mut RenderPump>) {
    for failure in pump.map(RenderPump::pump).unwrap_or_default() {
        let line = format!("dawsome: warning: {failure}\n");
        let _ = io::stderr().write_all(line.as_bytes());
    }
}

fn usage(message: &str) -> CliError {
    CliError::Usage(message.to_owned())
}

/// Parses the value after `flag` as a whole number, 0 included.
fn whole<T: FromStr>(flag: &str, value: Option<OsString>) -> Result<T, CliError> {
    let value = value.ok_or_else(|| usage(&format!("{flag} needs a value")))?;
    value
        .to_str()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| {
            let shown = value.to_string_lossy();
            usage(&format!("{flag} expects a whole number, got '{shown}'"))
        })
}

/// Parses the value after `flag` as a whole number above 0.
fn positive<T: FromStr>(flag: &str, value: Option<OsString>) -> Result<T, CliError> {
    let value = value.ok_or_else(|| usage(&format!("{flag} needs a value")))?;
    value
        .to_str()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| {
            let shown = value.to_string_lossy();
            usage(&format!(
                "{flag} expects a whole number above 0, got '{shown}'"
            ))
        })
}

fn render(args: &RenderArgs) -> Result<(), CliError> {
    let project = load_project(&args.project)?;

    // Sound paths in the project are relative to the project file (absolute ones as they are,
    // shipped ones in the data folder).
    let base = args.project.parent().unwrap_or(Path::new(""));
    let inputs = || {
        iter::once(args.project.clone())
            .chain(args.input_feed.clone())
            .chain(dawsome_media::input_files(&project, base))
    };
    for out in iter::once(&args.out)
        .chain(&args.midi_out_log)
        .chain(&args.report)
    {
        if let Some(path) = dawsome_media::overwritten_input(out, inputs()) {
            return Err(CliError::OutputIsInput { path });
        }
    }
    let outputs: Vec<&PathBuf> = iter::once(&args.out)
        .chain(&args.midi_out_log)
        .chain(&args.report)
        .collect();
    for (at, first) in outputs.iter().enumerate() {
        if let Some(second) = outputs[at + 1..]
            .iter()
            .find(|second| dawsome_media::same_file(first, second))
        {
            return Err(CliError::OutputTwice {
                path: second.to_path_buf(),
            });
        }
    }
    let feeds = match &args.input_feed {
        Some(path) => input_feeds(&project, path)?,
        None => InputFeeds::new(),
    };
    // Pattern 1 is the lowest pattern ID. A project without patterns has nothing a clip could
    // play either, so song mode renders the same silence.
    let pattern = match &args.pattern {
        Some(name) => Some(named(
            name,
            "pattern",
            project
                .patterns
                .iter()
                .map(|(&id, p)| (id, p.name.as_str())),
        )?),
        None => project.patterns.keys().next().copied(),
    };
    let channel = match &args.channel {
        Some(name) => Some(named(
            name,
            "channel",
            project
                .channels
                .iter()
                .map(|(&id, c)| (id, c.name.as_str())),
        )?),
        None => None,
    };
    let mode = match (pattern, channel) {
        _ if args.song => PlayMode::Song,
        (Some(pattern), Some(channel)) => PlayMode::Channel {
            pattern,
            channel,
            once: args.once,
        },
        (Some(pattern), None) => PlayMode::Pattern(pattern),
        (None, Some(_)) => {
            return Err(CliError::NothingToTarget {
                path: args.project.clone(),
            })
        }
        (None, None) => PlayMode::Song,
    };
    // Played once, the render is the pattern's one pass: the transport stops at its end.
    let bars = match pattern.and_then(|id| project.patterns.get(&id)) {
        Some(played) if args.once => played.length_bars,
        _ => args.bars,
    };
    render_project(RenderJob {
        project: &project,
        project_path: &args.project,
        base,
        out: &args.out,
        mode,
        bars,
        block: args.block,
        encoding: args.encoding,
        plugins: &args.plugins,
        stream_threshold: args.stream_threshold,
        cache_dir: args.cache_dir.clone(),
        feeds,
        midi_out_log: args.midi_out_log.as_deref(),
        report: args.report.as_deref(),
    })
}

/// The one item of `items` (id, name) named `name`, as `--pattern` and `--channel` find it;
/// none, or two, is a usage error naming what was looked for.
fn named<'a, Id>(
    name: &str,
    what: &str,
    items: impl Iterator<Item = (Id, &'a str)>,
) -> Result<Id, CliError> {
    let mut found = items.filter(|(_, named)| *named == name).map(|(id, _)| id);
    match (found.next(), found.next()) {
        (Some(id), None) => Ok(id),
        (None, _) => Err(usage(&format!("no {what} is named \"{name}\""))),
        (Some(_), Some(_)) => Err(usage(&format!(
            "two {what}s are named \"{name}\": rename one to choose it"
        ))),
    }
}

/// Renders `job` through `Player::process`, the same function live playback uses, its plugins'
/// main-thread work served here while a render thread plays.
fn render_project(job: RenderJob<'_>) -> Result<(), CliError> {
    let RenderJob {
        project,
        project_path,
        base,
        out,
        mode,
        bars,
        block,
        encoding,
        plugins,
        stream_threshold,
        cache_dir,
        feeds,
        midi_out_log,
        report,
    } = job;
    let sample_rate = project.sample_rate;
    let hosts = plugin_hosts(project, plugins)?;
    let mut registry = Registry::native();
    for host in hosts.boxed() {
        registry.add_host(host);
    }
    let mut compiler = Compiler::with_registry(registry);
    // An offline render waits for the disk, so streamed clips render the bytes of memory; a
    // stretched clip is made (or found in the cache) before the render starts.
    let cache_dir = cache_dir.or_else(dawsome_media::stretch_dir);
    // A sound's edits are applied before it starts too, a long edited sound kept in the user's
    // cache folder (dawsome/edited) and streamed from there.
    let playback = Playback::offline(stream_threshold)
        .stretching_into(cache_dir)
        .editing_into(dawsome_media::edited_dir());
    let mut sounds = MediaSounds::new(base, sample_rate, playback);
    let compiled = compiler.compile_with(project, &Touched::default(), mode, &mut sounds);
    for notice in sounds.take_notices() {
        eprintln!("dawsome: warning: {notice}");
    }
    let plan = compiled.map_err(|error| match error {
        CompileError::Load(never) => match never {},
        CompileError::Mixer(source) => CliError::Mixer {
            path: project_path.to_path_buf(),
            source,
        },
    })?;
    for notice in compiler.take_notices() {
        eprintln!("dawsome: warning: {notice}");
    }
    if !hosts.is_empty() && block != BLOCK_FRAMES {
        eprintln!(
            "dawsome: warning: plugin output may depend on the block size (--block {block}; the default is {BLOCK_FRAMES})"
        );
    }
    // The same link live playback uses, given its one plan (and the input feeds) up front.
    let (mut link, player) = realtime::link(plan, project.tempo);
    if !feeds.is_empty() && link.set_input_feeds(feeds).is_err() {
        unreachable!("a new link's feed ring is empty");
    }
    link.send(Control::Play)?;
    // The log's messages, read from the MIDI-out ring after every call.
    let mut midi_out = midi_out_log.and_then(|_| link.take_midi_out());
    let mut sent = Vec::new();

    let frames = dawsome_media::frames_for_bars(&player, bars, encoding)
        .ok_or(CliError::TooLong { bars })?;
    let mut failures = (!hosts.is_empty()).then(|| RenderPump::of(hosts.boxed(), project));
    for note in failures.iter().flat_map(RenderPump::latencies) {
        eprintln!("dawsome: note: {note}");
    }
    let write_error = |source: WriteError| CliError::Write {
        path: out.to_path_buf(),
        source,
    };
    let sink = Sink::create(out, sample_rate, encoding).map_err(write_error)?;
    let logging = midi_out.is_some();
    let mut stopped = Ok(());
    // Played once, the render is the pattern's length (`--once` sets its bars), and the player
    // must have stopped by itself on its last frame: a render that plays on is refused, so the
    // file's length is never this program's arithmetic alone.
    let once = matches!(mode, PlayMode::Channel { once: true, .. });
    let mut ran_on = false;
    let rendered = dawsome_media::render_on_thread_then(
        player,
        frames,
        block,
        sink,
        report.map(|_| Loudness::new(sample_rate)),
        &mut || {
            if let Some(reader) = midi_out.as_mut() {
                reader.read_into(&mut sent);
            }
        },
        // A logged render ends as playback does: Stop, taken by one more call, ends the notes
        // still sounding on their MIDI outs, on the render's last frame.
        &mut |player| {
            ran_on = once && link.playing();
            if logging {
                stopped = link.send(Control::Stop);
                player.process(&mut []);
            }
        },
        &mut || pump(failures.as_mut()),
        &mut |_| true,
    )
    .map_err(CliError::Thread)?;
    rendered.result.map_err(write_error)?;
    if ran_on {
        return Err(CliError::RanOn);
    }
    rendered.sink.finish().map_err(write_error)?;
    stopped?;
    if let (Some(path), Some(loudness)) = (report, &rendered.loudness) {
        let summary = loudness.summary();
        if summary.non_finite_samples > 0 {
            eprintln!(
                "dawsome: warning: {} samples of the render are not numbers (NaN or infinite); \
                 the report measured them as silence",
                summary.non_finite_samples
            );
        }
        write_file(path, loudness_report(sample_rate, &summary).as_bytes())?;
    }
    if let (Some(path), Some(reader)) = (midi_out_log, midi_out.as_mut()) {
        reader.read_into(&mut sent);
        write_file(path, reader.log(&sent).as_bytes())?;
    }
    // The processors drop here, on the plugins' main thread; their instances go with the host.
    drop(rendered.player);
    pump(failures.as_mut());
    Ok(())
}

/// The `--report` of a render at `rate`: one line of JSON, its fields in this order, null where
/// the summary has no value. Numbers are serde's shortest form that reads back as the same f64.
fn loudness_report(rate: u32, summary: &Summary) -> String {
    let fields = [
        ("format", serde_json::json!(1)),
        ("sample_rate", serde_json::json!(rate)),
        ("frames", serde_json::json!(summary.frames)),
        ("seconds", serde_json::json!(summary.seconds)),
        (
            "integrated_lufs",
            serde_json::json!(summary.integrated_lufs),
        ),
        (
            "loudness_range_lu",
            serde_json::json!(summary.loudness_range_lu),
        ),
        ("true_peak_dbtp", serde_json::json!(summary.true_peak_dbtp)),
        (
            "sample_peak_dbfs",
            serde_json::json!(summary.sample_peak_dbfs),
        ),
        (
            "non_finite_samples",
            serde_json::json!(summary.non_finite_samples),
        ),
    ];
    let fields: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("\"{key}\":{value}"))
        .collect();
    format!("{{{}}}\n", fields.join(","))
}

/// The feeds the input channels of `project` play: the sound file at `path` standing in for
/// their device, each channel taking the file's channels it names, from the render's first
/// frame. The file is pushed through the input callback's ring writer, as a device's buffer
/// would be, into a monitor ring that holds it whole.
fn input_feeds(project: &Project, path: &Path) -> Result<InputFeeds, CliError> {
    let decoded = decode::decode(path).map_err(|source| CliError::Feed {
        path: path.to_owned(),
        source,
    })?;
    if decoded.sample_rate != project.sample_rate {
        return Err(CliError::FeedRate {
            path: path.to_owned(),
            rate: decoded.sample_rate,
            project: project.sample_rate,
        });
    }
    let mut feeds = InputFeeds::new();
    for (&id, channel) in &project.channels {
        let Some(input) = channel
            .input
            .as_ref()
            .filter(|_| channel.kind == ChannelKind::Input)
        else {
            continue;
        };
        let (mut writer, feed, _) = monitor_ring(input.channels, decoded.frames(), None);
        writer.push(&decoded.samples, decoded.channels, Some(0));
        feeds.insert(id, Box::new(feed));
    }
    Ok(feeds)
}

/// Reads the project at `path`.
fn load_project(path: &Path) -> Result<Project, CliError> {
    let text = fs::read_to_string(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    Project::load_json(&text).map_err(|source| CliError::LoadProject {
        path: path.to_owned(),
        source,
    })
}

/// The pattern and channel `args` names, else the project's first of each.
fn smf_target(args: &SmfArgs, project: &Project) -> Result<(PatternId, ChannelId), CliError> {
    let pattern = args
        .pattern
        .or_else(|| project.patterns.keys().next().copied());
    let channel = args
        .channel
        .or_else(|| project.channels.keys().next().copied());
    pattern
        .zip(channel)
        .ok_or_else(|| CliError::NothingToTarget {
            path: args.project.clone(),
        })
}

fn smf_import(args: &SmfArgs) -> Result<(), CliError> {
    let [mid, out] = [&args.paths[0], &args.paths[1]];
    if let Some(path) = dawsome_media::overwritten_input(out, iter::once(mid.clone())) {
        return Err(CliError::OutputIsInput { path });
    }
    let mut project = load_project(&args.project)?;
    let (pattern, channel) = smf_target(args, &project)?;
    let bytes = fs::read(mid).map_err(|source| CliError::Read {
        path: mid.clone(),
        source,
    })?;
    let imported =
        smf::import_into(&project, pattern, channel, &bytes).map_err(|source| CliError::Smf {
            path: mid.clone(),
            source,
        })?;
    edit::apply(&mut project, imported.edit)?;
    // Sample paths are relative to the project file; written elsewhere, they are rebased.
    let from = args.project.parent().unwrap_or(Path::new(""));
    dawsome_media::rebase_samples(&mut project, from, out.parent().unwrap_or(Path::new("")));
    let mut json = project.to_json().map_err(|error| CliError::WriteFile {
        path: out.clone(),
        source: io::Error::other(error),
    })?;
    json.push('\n');
    write_file(out, json.as_bytes())?;
    eprintln!("{}", imported.report.summary());
    Ok(())
}

fn run_jam(args: &JamArgs) -> Result<(), CliError> {
    let mut project = load_project(&args.project)?;
    if !project.time_signature.is_common() {
        return Err(CliError::JamMeter {
            path: args.project.clone(),
            signature: project.time_signature.to_string(),
        });
    }
    if !project.ppq.is_multiple_of(jam::PPQ_MULTIPLE) {
        return Err(CliError::JamPpq {
            path: args.project.clone(),
            ppq: project.ppq,
        });
    }
    let key = args.key.or(project.key).ok_or_else(|| CliError::NoKey {
        path: args.project.clone(),
    })?;
    for &JamChannel { channel: id, .. } in &args.channels {
        let channel = project
            .channels
            .get(&id)
            .ok_or_else(|| CliError::NoChannel {
                path: args.project.clone(),
                id: id.0,
            })?;
        if !channel.plays_notes() {
            return Err(CliError::PlaysNoNotes {
                path: args.project.clone(),
                id: id.0,
                name: channel.name.clone(),
            });
        }
    }
    let base = args.project.parent().unwrap_or(Path::new(""));
    if let Some(path) =
        dawsome_media::overwritten_input(&args.out, dawsome_media::input_files(&project, base))
    {
        return Err(CliError::OutputIsInput { path });
    }
    let request = JamRequest {
        genre: args.genre,
        key,
        bars: args.bars,
        seed: args.seed,
        ppq: project.ppq,
        channels: args.channels.clone(),
    };
    let pattern = jam::write(&request);
    let printed = args.print.then(|| jam_json(&request, &pattern));
    let name = jam::pattern_name(&project);
    let summary = format!(
        "{name}: {} in {key}, {} bars, seed {}, chords on degrees {:?}",
        args.genre.name(),
        args.bars,
        args.seed,
        pattern.progression
    );
    let edit = Edit::Jam {
        pattern_name: name,
        replace: None,
        pattern,
        set_tempo: args.auto_tempo,
        key,
    };
    edit::apply(&mut project, edit).map_err(CliError::Jam)?;
    dawsome_media::rebase_samples(
        &mut project,
        base,
        args.out.parent().unwrap_or(Path::new("")),
    );
    let mut json = project.to_json().map_err(|error| CliError::WriteFile {
        path: args.out.clone(),
        source: io::Error::other(error),
    })?;
    json.push('\n');
    write_file(&args.out, json.as_bytes())?;
    if let Some(text) = printed {
        println!("{text}");
    }
    eprintln!("{summary}");
    Ok(())
}

/// The Jam `pattern` written for `request`, as `--print` writes it: the request's genre, key,
/// bars and seed, the chords' degrees, the tempo drawn, the genre's swing, each part's variant
/// (from 1), and each channel's notes
/// (velocity 0 to 1) with how many its range left out.
fn jam_json(request: &JamRequest, pattern: &JamPattern) -> String {
    let channels: Vec<serde_json::Value> = pattern
        .parts
        .iter()
        .map(|part| {
            let notes: Vec<serde_json::Value> = part
                .notes
                .iter()
                .map(|note| {
                    serde_json::json!({
                        "tick": note.tick.0,
                        "length": note.length.0,
                        "key": note.key,
                        "velocity": f64::from(note.velocity) / 100.0,
                    })
                })
                .collect();
            serde_json::json!({
                "channel": part.channel.0,
                "role": part.role.id(),
                "notes": notes,
                "dropped": part.dropped,
            })
        })
        .collect();
    serde_json::json!({
        "genre": request.genre.id(),
        "key": request.key,
        "bars": request.bars,
        "seed": request.seed,
        "progression": pattern.progression,
        "tempo_mbpm": pattern.tempo.0,
        "swing_tenths": pattern.swing_tenths,
        // Each part's variant counted from 1, as genres.json lists them.
        "variants": jam::PARTS
            .iter()
            .zip(pattern.variants)
            .map(|(part, picked)| ((*part).to_owned(), serde_json::json!(picked + 1)))
            .collect::<serde_json::Map<String, serde_json::Value>>(),
        "channels": channels,
    })
    .to_string()
}

fn smf_export(args: &SmfArgs) -> Result<(), CliError> {
    let out = &args.paths[0];
    if let Some(path) = dawsome_media::overwritten_input(out, iter::once(args.project.clone())) {
        return Err(CliError::OutputIsInput { path });
    }
    let project = load_project(&args.project)?;
    let (pattern, channel) = smf_target(args, &project)?;
    let bytes = smf::export(&project, pattern, channel).map_err(|source| CliError::Smf {
        path: out.clone(),
        source,
    })?;
    write_file(out, &bytes)
}

/// Refuses to write `written` when it is the project file or one of its sound files (sample
/// paths relative to `base`), or the report beside it would be.
fn refuse_overwriting(
    written: &Path,
    project_path: &Path,
    project: &Project,
    base: &Path,
) -> Result<(), CliError> {
    let report = Report {
        exported: written.to_path_buf(),
        lines: Vec::new(),
    }
    .path();
    for out in [written, report.as_path()] {
        let inputs =
            iter::once(project_path.to_path_buf()).chain(dawsome_media::input_files(project, base));
        if let Some(path) = dawsome_media::overwritten_input(out, inputs) {
            return Err(CliError::OutputIsInput { path });
        }
    }
    Ok(())
}

/// Writes `report` beside what the export wrote and prints it.
fn finish_report(report: &Report) -> Result<(), CliError> {
    let text = report.text();
    write_file(&report.path(), text.as_bytes())?;
    eprint!("{text}");
    Ok(())
}

fn export_midi(args: &ExportArgs) -> Result<(), CliError> {
    let project = load_project(&args.project)?;
    let base = args.project.parent().unwrap_or(Path::new(""));
    refuse_overwriting(&args.out, &args.project, &project, base)?;
    let (bytes, lines) = export::song_midi(&project).map_err(|source| CliError::Smf {
        path: args.out.clone(),
        source,
    })?;
    write_file(&args.out, &bytes)?;
    finish_report(&Report {
        exported: args.out.clone(),
        lines,
    })
}

fn export_stems(args: &StemsArgs) -> Result<(), CliError> {
    let project = load_project(&args.project)?;
    let base = args.project.parent().unwrap_or(Path::new(""));
    let stems = export::stems(&project).ok_or_else(|| CliError::EmptySong {
        path: args.project.clone(),
    })?;
    let folder = export::stems_folder(&args.dir, &project_name(&args.project));
    fs::create_dir_all(&folder).map_err(|source| CliError::Folder {
        path: folder.clone(),
        source,
    })?;
    for file in &stems.files {
        let out = folder.join(&file.name);
        refuse_overwriting(&out, &args.project, &project, base)?;
        render_project(RenderJob {
            project: &file.project,
            project_path: &args.project,
            base,
            out: &out,
            mode: PlayMode::Song,
            bars: stems.bars,
            block: BLOCK_FRAMES,
            encoding: Encoding::Wav(args.bits, args.dither),
            plugins: &args.plugins,
            stream_threshold: None,
            cache_dir: args.cache_dir.clone(),
            feeds: InputFeeds::new(),
            midi_out_log: None,
            report: None,
        })?;
    }
    finish_report(&Report {
        exported: folder,
        lines: export::stems_lines(&project),
    })
}

fn export_dawproject(args: &ExportArgs) -> Result<(), CliError> {
    let project = load_project(&args.project)?;
    let base = args.project.parent().unwrap_or(Path::new(""));
    refuse_overwriting(&args.out, &args.project, &project, base)?;
    let title = project_name(&args.project);
    let lines = export::dawproject::write(&project, base, &title, &args.out).map_err(|source| {
        CliError::WriteFile {
            path: args.out.clone(),
            source,
        }
    })?;
    finish_report(&Report {
        exported: args.out.clone(),
        lines,
    })
}

/// The project's name: its file's name without the extension.
fn project_name(path: &Path) -> String {
    path.file_stem().map_or_else(
        || "Untitled".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    fs::write(path, bytes).map_err(|source| CliError::WriteFile {
        path: path.to_owned(),
        source,
    })
}
