//! Plugin presets: what the preset providers in a plugin file list (CLAP's preset discovery),
//! found by a child process and kept in the user's cache folder, one index file per plugin file.
//!
//! - The child, each host's own half (`dawsome_host_clap::presets`), loads the plugin file, asks
//!   each provider for its locations, walks the folders among them ([`walk`]) and hands every
//!   preset it is told of to a [`Batcher`], which prints a [`BATCH_PREFIX`] line every [`BATCH`]
//!   presets; [`run_child_with`] then prints one [`RESULT_PREFIX`] line.
//! - The parent, [`open`], keeps each batch as it arrives. Why the batches are the data and not
//!   only progress: a child that crashes or hangs still leaves every preset it printed, and that
//!   list is kept, marked partial, so a plugin that hangs is not scanned again on every open.
//!   Each batch restarts the quiet time ([`scan::CHILD_TIMEOUT`]); [`PRESET_CAP`] bounds the
//!   child's whole life, [`OUTPUT_LIMIT`] what is read of its output and [`MAX_PRESETS`] what is
//!   kept.
//! - When the first child names preset files it could not read, one more child is asked for
//!   those files alone ([`ONLY_FLAG`]), and what it lists replaces their errors.
//! - An index is used again while it is current ([`PresetIndex::is_current`]): the plugin file
//!   has the size and modification time it was made with, and every folder location the same
//!   [`fingerprint`], so a preset the user saves into one makes the index stale. The parent
//!   walks those folders within [`WALK_ENTRIES`] and [`WALK_TIME`] per open; a location past
//!   them is marked [`TOO_BIG`] and not looked at again.
//! - [`rows`] and [`list_text`] filter, sort and draw one plugin's presets: no plugin code and
//!   no files.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::catalogue;
use crate::child;
use crate::scan::{self, ChildCommand, Clock, Limits};

/// What starts a line of presets the child prints: a JSON array of at most [`BATCH`] of them.
/// It is the child's progress line too.
pub const BATCH_PREFIX: &str = "dawsome-preset-batch ";

/// What starts the child's last line: a [`ChildResult`].
pub const RESULT_PREFIX: &str = "dawsome-preset-result ";

/// Presets in a full batch line.
pub const BATCH: usize = 25;

/// The most a preset child may take in all, batches or not. Twice the plugin scan's
/// ([`scan::CHILD_CAP`]): a provider reads each preset file, and a big library has thousands.
pub const PRESET_CAP: Duration = Duration::from_secs(120);

/// A preset child's limits: [`scan::CHILD_TIMEOUT`] without a batch, [`PRESET_CAP`] in all.
pub const LIMITS: Limits = Limits {
    quiet: scan::CHILD_TIMEOUT,
    total: PRESET_CAP,
};

/// The most of a preset child's stdout that is read: 20,000 presets of about 150 bytes are
/// about 3 MB, so this leaves room for long paths. The child is killed when it says more.
pub const OUTPUT_LIMIT: usize = 32 << 20;

/// The most presets kept of one plugin file; the rest are counted ([`PresetIndex::more`]).
/// Why: big libraries reach about 10,000; this bounds the index and the memory it takes.
pub const MAX_PRESETS: usize = 20_000;

/// The most errors kept with their messages; the rest are counted.
pub const ERRORS_KEPT: usize = 20;

/// What the parent's walks of a plugin's folder locations may look at per open, across all of
/// them: [`WALK_ENTRIES`] folder entries and [`WALK_TIME`]. Past either, the location's
/// fingerprint is [`TOO_BIG`]. Why these: the index keeps at most [`MAX_PRESETS`] presets, so
/// a folder of more than twice that many entries is past what a preset folder holds (Surge XT's
/// factory folder: 637 patches in 17 folders); a stat call from the page cache takes a few
/// microseconds, so 40,000 cost a few tenths of a second, and 2 s bounds a cold or network disk.
/// The plugin, not the user, names the folders: one naming `/` must not make each open walk the
/// whole disk.
pub const WALK_ENTRIES: u64 = 40_000;
pub const WALK_TIME: Duration = Duration::from_secs(2);

/// The fingerprint of a folder location the walk could not finish within [`WALK_ENTRIES`] and
/// [`WALK_TIME`]: an index holding it stays current while the plugin file is unchanged.
pub const TOO_BIG: &str = "too big";

/// The most folder locations of one plugin file the index keeps for its staleness check, after
/// repeats (the same path and file types) are dropped; their presets are listed all the same.
/// Why 64: Surge XT declares 2, and each kept is a walk on every open.
pub const MAX_FOLDERS: usize = 64;

/// The flag a preset child takes before each preset file it is asked for alone
/// ([`child_args`]).
pub const ONLY_FLAG: &str = "--only";

/// The index file's format version; a file of another is ignored and made again.
pub const VERSION: u32 = 1;

/// Where a provider keeps presets: inside the plugin file, or in a file or folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocationKind {
    Plugin,
    File,
}

/// A place a provider declared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    /// The provider's id.
    pub provider: String,
    pub name: String,
    pub kind: LocationKind,
    /// The file or folder, for a [`LocationKind::File`] location.
    pub path: Option<String>,
    /// The provider's flags for it (factory, user, demo, favourite: CLAP's bits).
    pub flags: u32,
    /// The extensions of the provider's file types, without the dot; `""` matches every file.
    pub extensions: Vec<String>,
    /// The location's [`fingerprint`] when the index was made: folder locations only, set by
    /// the parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walk: Option<String>,
}

/// One preset a provider listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    /// Its name, or its file's name without the extension when the provider gave none.
    pub name: String,
    pub kind: LocationKind,
    /// The file it is in, for a preset of a [`LocationKind::File`] location: with `key`, what
    /// loading it takes.
    pub path: Option<String>,
    pub key: Option<String>,
    /// The plugins it is for, as `<abi>:<id>` (`clap:org.example.synth`); none means every plugin
    /// of its file.
    pub plugins: Vec<String>,
    /// Its folder below its location, `/` between names (`Leads/Sub`), or the location's name
    /// for a preset at the top of a folder, in a file location or in the plugin; `""` (listed
    /// first, under no heading) for a file at the top of a VST3 plugin's preset folder.
    pub category: String,
    pub creators: Vec<String>,
    pub features: Vec<String>,
    /// The provider's flags for it, else its location's.
    pub flags: u32,
}

/// Why a preset file (or the plugin's own presets) could not be listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetError {
    /// The preset file; none for the plugin's own presets or a provider that did not start.
    pub path: Option<String>,
    pub message: String,
}

/// What the child says after its last batch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// Preset files and folders whose paths are not UTF-8 (CLAP's strings are), left out.
    pub skipped: u64,
    /// Preset files (or plugins' own preset lists) that gave an error, each counted once.
    pub failed: u64,
    /// The first [`ERRORS_KEPT`] of those errors.
    pub errors: Vec<PresetError>,
    pub locations: Vec<Location>,
}

impl Summary {
    /// Counts an error, and keeps its message while fewer than [`ERRORS_KEPT`] are kept.
    pub fn note_error(&mut self, path: Option<String>, message: String) {
        self.failed += 1;
        if self.errors.len() < ERRORS_KEPT {
            self.errors.push(PresetError { path, message });
        }
    }
}

/// The child's last line: the summary, or why the plugin file listed nothing at all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChildResult {
    Refused { error: String },
    Listed(Summary),
}

/// How complete an index is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndexStatus {
    /// The child listed everything it was asked for.
    Ok,
    /// The child crashed, hung or said too much: the presets it printed before are the list.
    Partial,
    /// The plugin file could not be loaded or the child could not start: nothing is listed.
    Failed,
}

/// What a plugin file's preset providers list, as kept in its index file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetIndex {
    pub version: u32,
    pub file: PathBuf,
    /// The plugin file's size and modification time (nanoseconds since the Unix epoch) when
    /// the index was made, as [`catalogue::stamp`] gives them.
    pub size: u64,
    pub mtime: u64,
    pub status: IndexStatus,
    /// Why the status is not [`IndexStatus::Ok`].
    pub reason: Option<String>,
    pub skipped: u64,
    pub failed: u64,
    pub errors: Vec<PresetError>,
    /// Presets listed past [`MAX_PRESETS`], not kept.
    pub more: u64,
    pub locations: Vec<Location>,
    /// In the order the child listed them.
    pub presets: Vec<Preset>,
}

impl PresetIndex {
    /// The index file at `path`; `None` when there is none, it does not parse, or it is of
    /// another format version.
    pub fn load(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        serde_json::from_str::<Self>(&text)
            .ok()
            .filter(|index| index.version == VERSION)
    }

    /// Writes the index to `path` through a temporary file renamed over it; creates the folder.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut text = serde_json::to_string(self).map_err(io::Error::other)?;
        text.push('\n');
        catalogue::write_replacing(path, &text)
    }

    /// Whether the index still says what a scan would: the plugin file has its size and
    /// modification time, and each folder location its fingerprint. A partial or failed index
    /// is current too, until something changes: a plugin that hangs is not scanned on every
    /// open. A location marked [`TOO_BIG`] is not walked; one whose walk runs past this open's
    /// limits now gives [`TOO_BIG`], which is not its saved fingerprint, so the index is made
    /// again once and keeps the mark from then on.
    pub fn is_current(&self) -> bool {
        if catalogue::stamp(&self.file) != Some((self.size, self.mtime)) {
            return false;
        }
        let mut budget = WalkBudget::per_open();
        self.locations
            .iter()
            .all(|location| match location.walk.as_deref() {
                None | Some(TOO_BIG) => true,
                saved => saved == location_fingerprint(location, &mut budget).as_deref(),
            })
    }
}

/// `<dir>/<16 hex>.json`, the hex being FNV-1a 64 of the plugin file's path as UTF-8: the index
/// file of `plugin` in the index folder `dir`.
pub fn index_file(dir: &Path, plugin: &Path) -> PathBuf {
    let hash = fnv1a_64(plugin.to_string_lossy().as_bytes());
    dir.join(format!("{hash:016x}.json"))
}

/// The index folder: `presets` in the user's cache folder ([`catalogue::cache_home`]).
pub fn default_dir() -> Option<PathBuf> {
    Some(catalogue::cache_home()?.join("presets"))
}

/// FNV-1a, 64 bits: the index file's name and the walk fingerprint. Why this hash: a few lines,
/// the same in the generator of the known answers, and no collision that matters (a clash only
/// rescans).
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// A file a [`walk`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Walked {
    /// Its path below the walked folder, `/` between names; empty when the location is the file
    /// itself.
    pub relative: String,
    pub path: PathBuf,
}

impl Walked {
    /// Its folder below the location (`Leads/Sub`), or `None` at the top.
    pub fn folder(&self) -> Option<&str> {
        self.relative.rsplit_once('/').map(|(folder, _)| folder)
    }
}

/// What a [`walk`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Walk {
    /// Sorted by `relative`'s bytes.
    pub files: Vec<Walked>,
    /// Matching files and folders whose names are not UTF-8, left out.
    pub skipped: u64,
}

/// The preset files of a location at `root`: `root` itself when it is a file, else every file
/// below it whose extension is one of `extensions` (without regard to ASCII case; `""` matches
/// every file), through links, each folder once by its real path. Plugin code never runs here:
/// the child and the parent's staleness check walk alike.
pub fn walk(root: &Path, extensions: &[String]) -> Walk {
    walk_within(root, extensions, None).unwrap_or_default()
}

/// What a walk may still look at: entries, until a deadline.
pub struct WalkBudget {
    entries: u64,
    deadline: Instant,
}

impl WalkBudget {
    /// What one open (or one scan's fingerprints) may spend on every folder location:
    /// [`WALK_ENTRIES`] entries within [`WALK_TIME`].
    pub fn per_open() -> Self {
        Self {
            entries: WALK_ENTRIES,
            deadline: Instant::now() + WALK_TIME,
        }
    }

    /// Takes one entry; `false` once the entries or the time are spent.
    fn take(&mut self) -> bool {
        if self.entries == 0 || Instant::now() >= self.deadline {
            return false;
        }
        self.entries -= 1;
        true
    }
}

/// [`walk`] of `root`, within what `budget` still allows; `None` when it ran out first. Several
/// folders walked with one budget share its limits.
pub fn walk_bounded(root: &Path, extensions: &[String], budget: &mut WalkBudget) -> Option<Walk> {
    walk_within(root, extensions, Some(budget))
}

/// [`walk`], spending one of `budget`'s entries per folder entry looked at; `None` when the
/// budget ran out first.
fn walk_within(
    root: &Path,
    extensions: &[String],
    mut budget: Option<&mut WalkBudget>,
) -> Option<Walk> {
    let mut walk = Walk::default();
    let Ok(meta) = fs::metadata(root) else {
        return Some(walk);
    };
    if !meta.is_dir() {
        walk.files.push(Walked {
            relative: String::new(),
            path: root.to_owned(),
        });
        return Some(walk);
    }
    let mut seen = BTreeSet::new();
    let mut stack = vec![(root.to_owned(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        // A real path seen before is a link loop or a folder linked twice.
        let Ok(real) = fs::canonicalize(&dir) else {
            continue;
        };
        if !seen.insert(real) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        // Sorted, so which of two links to one folder names its files does not depend on the
        // order the file system lists them in.
        let mut entries: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        entries.sort();
        let mut folders = Vec::new();
        for path in entries {
            if budget.as_deref_mut().is_some_and(|budget| !budget.take()) {
                return None;
            }
            // `metadata` follows links: a linked file or folder counts as what it names.
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let is_dir = meta.is_dir();
            // Folders and regular files alone: a FIFO, socket or device named like a preset
            // file blocks or never ends when it is read.
            let is_preset = meta.is_file() && matches(&path, extensions);
            if !(is_dir || is_preset) {
                continue;
            }
            let Some(name) = path.file_name().and_then(OsStr::to_str) else {
                walk.skipped += 1;
                continue;
            };
            let relative = if prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{prefix}/{name}")
            };
            if is_dir {
                folders.push((path, relative));
            } else {
                walk.files.push(Walked { relative, path });
            }
        }
        stack.extend(folders.into_iter().rev());
    }
    walk.files.sort_by(|a, b| a.relative.cmp(&b.relative));
    Some(walk)
}

/// The files of `only` that are preset files of a location at `root` (the location itself, or
/// a file below it with a declared extension), named as [`walk`] names them and in its order:
/// what a child asked for some files alone visits instead of a walk. A path leaving `root`
/// (`..`) or not UTF-8 below it is not one of them.
pub fn pick(root: &Path, extensions: &[String], only: &[String]) -> Walk {
    let mut walk = Walk::default();
    for path in only.iter().map(PathBuf::from) {
        let relative = if path == root {
            Some(String::new())
        } else if matches(&path, extensions) {
            path.strip_prefix(root).ok().and_then(|below| {
                below
                    .components()
                    .map(|part| match part {
                        std::path::Component::Normal(name) => name.to_str(),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()
                    .map(|names| names.join("/"))
            })
        } else {
            None
        };
        if let Some(relative) = relative {
            walk.files.push(Walked { relative, path });
        }
    }
    walk.files.sort_by(|a, b| a.relative.cmp(&b.relative));
    walk.files.dedup_by(|a, b| a.relative == b.relative);
    walk
}

/// A preset child's arguments after its own flag, `[--only <preset file>]... <plugin file>`:
/// the plugin file, and the preset files it is asked for alone (none: all of its presets),
/// which are UTF-8 as CLAP's paths are.
pub fn child_args(
    args: impl IntoIterator<Item = impl Into<std::ffi::OsString>>,
) -> Result<(PathBuf, Vec<String>), String> {
    let usage = || format!("takes [{ONLY_FLAG} <preset file>]... and one plugin file");
    let mut args: Vec<std::ffi::OsString> = args.into_iter().map(Into::into).collect();
    let file = args.pop().ok_or_else(usage)?;
    let mut only = Vec::new();
    let mut flags = args.into_iter();
    while let Some(flag) = flags.next() {
        match (
            flag == ONLY_FLAG,
            flags.next().map(std::ffi::OsString::into_string),
        ) {
            (true, Some(Ok(path))) => only.push(path),
            _ => return Err(usage()),
        }
    }
    Ok((PathBuf::from(file), only))
}

/// Whether `path`'s extension is one of `extensions`, without regard to ASCII case. A leading
/// dot is forgiven: CLAP's file types name the extension without one, and a plugin may not.
fn matches(path: &Path, extensions: &[String]) -> bool {
    let extension = path.extension().and_then(OsStr::to_str);
    extensions.iter().any(|wanted| {
        let wanted = wanted.trim_start_matches('.');
        wanted.is_empty() || extension.is_some_and(|ext| ext.eq_ignore_ascii_case(wanted))
    })
}

/// FNV-1a 64 as 16 hex digits over the lines `relative\tsize\tmtime\n` of the files a
/// [`walk`] of `root` finds, in its order: sizes and modification times (nanoseconds since the
/// Unix epoch) as [`catalogue::stamp`] gives them, `0 0` for a file that went before it was
/// read. Only stat calls: no file is read.
pub fn fingerprint(root: &Path, extensions: &[String]) -> String {
    fingerprint_of(&walk(root, extensions))
}

fn fingerprint_of(walk: &Walk) -> String {
    let mut lines = String::new();
    for file in &walk.files {
        let (size, mtime) = catalogue::stamp(&file.path).unwrap_or((0, 0));
        lines.push_str(&format!("{}\t{size}\t{mtime}\n", file.relative));
    }
    format!("{:016x}", fnv1a_64(lines.as_bytes()))
}

/// A file location's fingerprint now, within `budget` ([`TOO_BIG`] past it); `None` for any
/// other location.
fn location_fingerprint(location: &Location, budget: &mut WalkBudget) -> Option<String> {
    let (LocationKind::File, Some(path)) = (location.kind, &location.path) else {
        return None;
    };
    Some(
        match walk_within(Path::new(path), &location.extensions, Some(budget)) {
            Some(walk) => fingerprint_of(&walk),
            None => TOO_BIG.to_owned(),
        },
    )
}

/// The child's locations as the index keeps them: a folder location named again (the same path
/// and file types) dropped, folder locations past [`MAX_FOLDERS`] dropped, and each folder's
/// fingerprint taken, all within one open's walk limits.
fn fingerprinted(locations: Vec<Location>) -> Vec<Location> {
    let mut folders = BTreeSet::new();
    let mut budget = WalkBudget::per_open();
    let mut kept = Vec::new();
    for mut location in locations {
        if location.kind == LocationKind::File {
            let key = (location.path.clone(), location.extensions.clone());
            if folders.len() >= MAX_FOLDERS || !folders.insert(key) {
                continue;
            }
        }
        location.walk = location_fingerprint(&location, &mut budget);
        kept.push(location);
    }
    kept
}

/// The child's batches: presets are handed over as each is complete, and printed
/// [`BATCH`] at a time. A batch still open when the child dies is lost, by design: the line is
/// written whole or not at all.
#[derive(Debug, Default)]
pub struct Batcher {
    open: Vec<Preset>,
}

impl Batcher {
    pub fn push(&mut self, preset: Preset) {
        self.open.push(preset);
        if self.open.len() == BATCH {
            self.flush();
        }
    }

    /// Prints the presets not yet printed as one line, if there are any. A line that cannot be
    /// written is lost, not a panic: the parent then has fewer presets.
    pub fn flush(&mut self) {
        if self.open.is_empty() {
            return;
        }
        if let Ok(json) = serde_json::to_string(&self.open) {
            let _ = writeln!(io::stdout().lock(), "{BATCH_PREFIX}{json}");
        }
        self.open.clear();
    }
}

/// The preset child's whole job, given the host's `list` of one plugin file: list `file`'s
/// presets into the batcher, print what is left of them, then the result line. Returns the
/// process exit code: 0 whenever a result line was printed, also for a file that refused to
/// load.
pub fn run_child_with(
    file: &Path,
    list: impl FnOnce(&Path, &mut Batcher) -> Result<Summary, String>,
) -> i32 {
    child::prepare_child();
    let mut batcher = Batcher::default();
    let result = match list(file, &mut batcher) {
        Ok(summary) => ChildResult::Listed(summary),
        Err(error) => ChildResult::Refused { error },
    };
    batcher.flush();
    match serde_json::to_string(&result) {
        Ok(json) => {
            println!("{RESULT_PREFIX}{json}");
            0
        }
        Err(_) => 1,
    }
}

/// Which plugin file's presets to list, into which index folder, with which child.
#[derive(Debug, Clone)]
pub struct PresetRequest {
    pub file: PathBuf,
    /// The index folder ([`default_dir`], or `presets` under the folder `--cache-dir` names).
    pub dir: PathBuf,
    pub child: ChildCommand,
    /// [`LIMITS`] but in tests.
    pub limits: Limits,
}

/// What [`open`] gives.
#[derive(Debug)]
pub struct Opened {
    pub index: PresetIndex,
    /// Whether it was made this time (else it is the saved index, still current).
    pub scanned: bool,
    /// Why the index file was not written, when it was not: the list can still be shown, but
    /// the next open scans again.
    pub unsaved: Option<io::Error>,
}

/// The presets of `request.file`: its saved index while that is current, else a new one, made
/// by a child and saved, partial or not. A child that could not start is not saved: that is
/// this program's failure, not the plugin's, and the next open tries again. `progress` is told
/// the count of presets kept so far as each batch arrives.
pub fn open(request: &PresetRequest, progress: &mut dyn FnMut(usize)) -> Opened {
    let path = index_file(&request.dir, &request.file);
    if let Some(index) =
        PresetIndex::load(&path).filter(|index| index.file == request.file && index.is_current())
    {
        return Opened {
            index,
            scanned: false,
            unsaved: None,
        };
    }
    let (index, ran) = scan_file(request, progress);
    let unsaved = if ran { index.save(&path).err() } else { None };
    Opened {
        index,
        scanned: true,
        unsaved,
    }
}

/// Runs a child on `request.file` and makes its index of what arrived, and whether the child
/// ran at all: the plugin file's stamp taken first, so a file changed during the scan makes the
/// index stale.
fn scan_file(request: &PresetRequest, progress: &mut dyn FnMut(usize)) -> (PresetIndex, bool) {
    let (size, mtime) = catalogue::stamp(&request.file).unwrap_or((0, 0));
    let started = Instant::now();
    let mut heard = run_child_process(&request.file, &request.child, request.limits, progress);
    let (status, reason, mut summary) = match heard.result.take() {
        Some(ChildResult::Listed(mut summary)) => {
            retry_refused(request, started, &mut heard, &mut summary, progress);
            (IndexStatus::Ok, None, summary)
        }
        Some(ChildResult::Refused { error }) => {
            (IndexStatus::Failed, Some(error), Summary::default())
        }
        None => (heard.status, heard.reason.take(), Summary::default()),
    };
    summary.locations = fingerprinted(std::mem::take(&mut summary.locations));
    let index = PresetIndex {
        version: VERSION,
        file: request.file.clone(),
        size,
        mtime,
        status,
        reason,
        skipped: summary.skipped,
        failed: summary.failed,
        errors: summary.errors,
        more: heard.more,
        locations: summary.locations,
        presets: heard.presets,
    };
    (index, heard.started)
}

/// Asks one fresh child for the preset files the first could not read, each named with
/// [`ONLY_FLAG`], within what is left of the first child's total time, and keeps what it lists
/// of them in place of their errors; a file it cannot read either keeps its first error. Files
/// the first child listed presets of are not asked for again, so no preset is listed twice.
///
/// Why a second process and not a second call in the first: Surge XT 1.3.4 parses a patch's XML
/// from a buffer with no terminating zero, so whether a patch reads depends on what earlier
/// calls left on the heap. The same call in the same process mostly fails again; in a fresh
/// process given only those files, they read.
fn retry_refused(
    request: &PresetRequest,
    started: Instant,
    kept: &mut Kept,
    summary: &mut Summary,
    progress: &mut dyn FnMut(usize),
) {
    let listed: BTreeSet<&str> = kept
        .presets
        .iter()
        .filter_map(|preset| preset.path.as_deref())
        .collect();
    let refused: BTreeSet<String> = summary
        .errors
        .iter()
        .filter_map(|error| error.path.clone())
        .filter(|path| !listed.contains(path.as_str()))
        .collect();
    let Some(total) = request.limits.total.checked_sub(started.elapsed()) else {
        return;
    };
    if refused.is_empty() || total.is_zero() {
        return;
    }
    let mut child = request.child.clone();
    for path in &refused {
        child.args.extend([ONLY_FLAG.into(), path.into()]);
    }
    let limits = Limits {
        quiet: request.limits.quiet,
        total,
    };
    let before = kept.presets.len();
    let again = run_child_process(&request.file, &child, limits, &mut |count| {
        progress(before + count);
    });
    let recovered: Vec<Preset> = again
        .presets
        .into_iter()
        .filter(|preset| {
            preset
                .path
                .as_ref()
                .is_some_and(|path| refused.contains(path))
        })
        .collect();
    let read: BTreeSet<String> = recovered.iter().filter_map(|p| p.path.clone()).collect();
    let errors = summary.errors.len();
    summary
        .errors
        .retain(|error| !error.path.as_ref().is_some_and(|path| read.contains(path)));
    summary.failed = summary
        .failed
        .saturating_sub((errors - summary.errors.len()) as u64);
    kept.take(recovered);
}

/// What the reader of a child's output tells the wait.
enum Heard {
    Batch(Vec<Preset>),
    Result(ChildResult),
    /// The output passed [`OUTPUT_LIMIT`]; the rest is being drained and dropped.
    Overflow,
    /// The output has ended.
    End,
}

/// What a child left: the presets kept, and its result line or how it ended without one.
struct Kept {
    presets: Vec<Preset>,
    more: u64,
    result: Option<ChildResult>,
    /// Without a result: [`IndexStatus::Partial`], or [`IndexStatus::Failed`] when the child
    /// did not start.
    status: IndexStatus,
    reason: Option<String>,
    /// Whether the child started.
    started: bool,
}

impl Kept {
    fn take(&mut self, batch: Vec<Preset>) {
        for preset in batch {
            if self.presets.len() < MAX_PRESETS {
                self.presets.push(preset);
            } else {
                self.more += 1;
            }
        }
    }
}

/// Starts the child on `file` and keeps its batches as they come, within `limits`. It ends
/// when the result line arrives (every batch is before it), when the child is gone and its
/// output has ended (or [`scan::OUTPUT_GRACE`] after that), at the clock's deadline, or when
/// the output passes [`OUTPUT_LIMIT`]: the last three kill it and leave the list partial.
fn run_child_process(
    file: &Path,
    child: &ChildCommand,
    limits: Limits,
    progress: &mut dyn FnMut(usize),
) -> Kept {
    let mut kept = Kept {
        presets: Vec::new(),
        more: 0,
        result: None,
        status: IndexStatus::Partial,
        reason: None,
        started: true,
    };
    let (mut process, tree, stdout) = match scan::start(file, child) {
        Ok(started) => started,
        Err(reason) => {
            kept.status = IndexStatus::Failed;
            kept.reason = Some(reason);
            kept.started = false;
            return kept;
        }
    };
    // Read on a thread of its own, never joined, as the plugin scan's reader: a process that
    // left the tree can hold the pipe open for ever.
    let (sender, heard) = mpsc::channel();
    thread::spawn(move || read_output(stdout, &sender));
    let mut clock = Clock::start(limits);
    let mut ended = false;
    let mut exited: Option<(std::process::ExitStatus, Instant)> = None;
    let reason = 'wait: loop {
        for news in heard.try_iter() {
            match news {
                Heard::Batch(batch) => {
                    clock.restart_quiet();
                    kept.take(batch);
                    progress(kept.presets.len());
                }
                // Why the exit is not waited for: the list is whole, and a plugin that hangs
                // or crashes as it unloads must not spoil it.
                Heard::Result(result) => {
                    kept.result = Some(result);
                    break 'wait None;
                }
                Heard::Overflow => {
                    break 'wait Some(format!("its output passed {} MiB", OUTPUT_LIMIT >> 20));
                }
                Heard::End => ended = true,
            }
        }
        if exited.is_none() {
            match process.try_wait() {
                Ok(Some(status)) => {
                    // What the child left running goes with it: a helper still holding the
                    // pipe would keep its output from ending.
                    tree.kill();
                    exited = Some((status, Instant::now() + scan::OUTPUT_GRACE));
                }
                Ok(None) => {}
                Err(error) => break 'wait Some(format!("cannot wait for the scan: {error}")),
            }
        }
        if let Some((status, grace)) = exited {
            if ended || Instant::now() >= clock.deadline().max(grace) {
                break 'wait Some(child::failure(status).unwrap_or_else(|| "bad output".into()));
            }
        } else if Instant::now() >= clock.deadline() {
            break 'wait Some(clock.timed_out());
        }
        thread::sleep(Duration::from_millis(5));
    };
    tree.kill();
    let _ = process.kill();
    let _ = process.wait();
    kept.reason = reason;
    kept
}

/// Reads a child's stdout to its end, line by line, telling the wait each batch and the result
/// line as they come; other lines (a plugin's own prints, a batch cut short) are dropped. Past
/// [`OUTPUT_LIMIT`] bytes in all it says so and drains the rest unread, so a child that keeps
/// printing cannot fill memory or block on a full pipe.
fn read_output(stdout: impl Read, heard: &mpsc::Sender<Heard>) {
    let mut reader = io::BufReader::new(stdout);
    let mut line = Vec::new();
    let mut read = 0usize;
    loop {
        line.clear();
        // One byte past the room, so a line that does not fit is told from one that just does.
        let room = (OUTPUT_LIMIT - read) as u64 + 1;
        match (&mut reader).take(room).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(count) => read += count,
        }
        if read > OUTPUT_LIMIT {
            let _ = heard.send(Heard::Overflow);
            let _ = io::copy(&mut reader, &mut io::sink());
            break;
        }
        let news = if let Some(json) = line.strip_prefix(BATCH_PREFIX.as_bytes()) {
            serde_json::from_slice(json).ok().map(Heard::Batch)
        } else if let Some(json) = line.strip_prefix(RESULT_PREFIX.as_bytes()) {
            serde_json::from_slice(json).ok().map(Heard::Result)
        } else {
            None
        };
        if let Some(news) = news {
            if heard.send(news).is_err() {
                return;
            }
        }
    }
    let _ = heard.send(Heard::End);
}

/// The presets of `index` for the plugin `plugin` (`clap:<id>`): those naming it, and those
/// naming no plugin (they are for every plugin of the file); sorted by category, then name,
/// then file, then load key. Categories and names compare by `to_lowercase`, never by case
/// folding: folding turns the micro sign into Greek mu, which would set "µ" apart from where a
/// lowercase sort puts it.
pub fn rows<'a>(index: &'a PresetIndex, plugin: &str) -> Vec<&'a Preset> {
    let mut rows: Vec<&Preset> = index
        .presets
        .iter()
        .filter(|preset| preset.plugins.is_empty() || preset.plugins.iter().any(|id| id == plugin))
        .collect();
    rows.sort_by_cached_key(|preset| {
        (
            preset.category.to_lowercase(),
            preset.name.to_lowercase(),
            preset.path.clone(),
            preset.key.clone(),
        )
    });
    rows
}

/// A category as the list shows it: `Leads/Sub` as `Leads › Sub`.
pub fn category_label(category: &str) -> String {
    category.replace('/', " › ")
}

/// `plugin`'s presets in `index` as text: each category on a line of its own, its presets'
/// names below it indented by two spaces, then one footer line ([`footer`]).
pub fn list_text(index: &PresetIndex, plugin: &str) -> String {
    let rows = rows(index, plugin);
    let mut text = rows_text(&rows);
    text.push_str(&footer(index, rows.len()));
    text.push('\n');
    text
}

/// `rows` as [`list_text`] writes them, without its footer: each category on a line of its own
/// where it begins (none for `""`), its presets' names below it indented by two spaces.
pub fn rows_text(rows: &[&Preset]) -> String {
    let mut text = String::new();
    let mut heading = None;
    for preset in rows {
        if heading != Some(&preset.category) {
            heading = Some(&preset.category);
            if !preset.category.is_empty() {
                text.push_str(&category_label(&preset.category));
                text.push('\n');
            }
        }
        text.push_str("  ");
        text.push_str(&preset.name);
        text.push('\n');
    }
    text
}

/// Whether `preset` is one a filter of `words` keeps: each word (split on white space) found,
/// in any case, in its name, its category, a maker's name or a tag (a feature). No word keeps
/// every preset. Cases compare by `to_lowercase`, as [`rows`] sorts.
pub fn filter_keeps(preset: &Preset, words: &str) -> bool {
    let fields: Vec<String> = [&preset.name, &preset.category]
        .into_iter()
        .chain(&preset.creators)
        .chain(&preset.features)
        .map(|field| field.to_lowercase())
        .collect();
    words
        .to_lowercase()
        .split_whitespace()
        .all(|word| fields.iter().any(|field| field.contains(word)))
}

/// The line under a list of `shown` presets of `index`, its parts joined by " · ": the count
/// ("12 presets"; "20,000 presets listed", "1 more not listed" past the cap; "No presets"),
/// preset files that could not be read, files skipped for their names, and why a partial or
/// failed list stopped.
pub fn footer(index: &PresetIndex, shown: usize) -> String {
    footer_of(index, shown, None)
}

/// [`footer`] while a filter keeps `matched` of the `shown` presets, its count saying so: "12
/// of 637 presets".
pub fn footer_matching(index: &PresetIndex, matched: usize, shown: usize) -> String {
    footer_of(index, shown, Some(matched))
}

fn footer_of(index: &PresetIndex, shown: usize, matched: Option<usize>) -> String {
    let mut parts = Vec::new();
    let count = |shown: usize| {
        let presets = counted(shown as u64, "preset", "presets");
        match matched {
            Some(matched) => format!("{} of {presets}", grouped(matched as u64)),
            None => presets,
        }
    };
    match (shown, index.more) {
        (0, 0) => parts.push("No presets".to_owned()),
        (shown, 0) => parts.push(count(shown)),
        (shown, more) => {
            parts.push(format!("{} listed", count(shown)));
            parts.push(format!("{} more not listed", grouped(more)));
        }
    }
    if index.failed > 0 {
        let files = counted(index.failed, "preset file", "preset files");
        parts.push(format!("{files} could not be read"));
    }
    if index.skipped > 0 {
        let files = counted(index.skipped, "preset file", "preset files");
        parts.push(format!("{files} skipped: the name is not UTF-8"));
    }
    match (index.status, &index.reason) {
        (IndexStatus::Partial, Some(reason)) => parts.push(format!("the list stopped: {reason}")),
        (IndexStatus::Failed, Some(reason)) => parts.push(format!("cannot list presets: {reason}")),
        _ => {}
    }
    parts.join(" · ")
}

/// `count` and the noun: "1 preset", "20,000 presets".
fn counted(count: u64, one: &str, many: &str) -> String {
    format!("{} {}", grouped(count), if count == 1 { one } else { many })
}

/// `count` with a comma between each three digits: "20,000".
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use serde_json::Value;

    use super::*;

    /// tests/fixtures/p47_expected.json, which gen_p47_expected.py writes.
    fn expected() -> Value {
        let path = fixtures().join("p47_expected.json");
        let text = fs::read_to_string(&path)
            .expect("p47_expected.json (run gen_p47_expected.py --write tests/fixtures)");
        serde_json::from_str(&text).expect("parses")
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dawsome-presets-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn mtime_ns() -> u64 {
        expected()["mtime_ns"].as_u64().expect("mtime_ns")
    }

    fn set_mtime(file: &Path, ns: u64) {
        fs::File::options()
            .write(true)
            .open(file)
            .and_then(|f| f.set_modified(UNIX_EPOCH + Duration::from_nanos(ns)))
            .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }

    /// The generator's preset files copied into `dir`, each with the known modification time.
    fn preset_files(dir: &Path) {
        let ns = mtime_ns();
        let mut stack = vec![(fixtures().join("p47").join("presets"), dir.to_owned())];
        while let Some((from, to)) = stack.pop() {
            fs::create_dir_all(&to).expect("folder");
            for entry in fs::read_dir(&from).expect("fixtures").flatten() {
                let target = to.join(entry.file_name());
                if entry.path().is_dir() {
                    stack.push((entry.path(), target));
                } else {
                    fs::copy(entry.path(), &target).expect("copy");
                    set_mtime(&target, ns);
                }
            }
        }
    }

    // FNV-1a 64 on fixed strings, and the index file's name made from it.
    #[test]
    fn hashes_and_index_file_names_are_the_known_answers() {
        let answers = expected();
        for (text, hex) in answers["fnv"].as_object().expect("fnv") {
            assert_eq!(
                &format!("{:016x}", fnv1a_64(text.as_bytes())),
                hex,
                "{text:?}"
            );
        }
        let name = index_file(Path::new("/cache/presets"), Path::new("/a/b.clap"));
        let hex = answers["fnv"]["/a/b.clap"].as_str().expect("hex");
        assert_eq!(
            name,
            Path::new("/cache/presets").join(format!("{hex}.json"))
        );
    }

    // The walk takes the declared extension in any ASCII case, skips other files, follows a
    // link loop once, and its fingerprint is the generator's at the known times; a name that is
    // not UTF-8 (Linux) is counted as skipped and changes nothing else.
    #[test]
    fn the_walk_and_its_fingerprint_are_the_known_answers() {
        let dir = temp_dir("walk");
        preset_files(&dir);
        let otp = ["otp".to_owned()];
        assert_eq!(
            fingerprint(&dir, &otp),
            expected()["walk"].as_str().expect("walk")
        );
        let walked: Vec<String> = walk(&dir, &otp)
            .files
            .into_iter()
            .map(|f| f.relative)
            .collect();
        assert_eq!(walked.len(), 9, "{walked:?}");
        assert!(walked
            .windows(2)
            .all(|pair| pair[0].as_bytes() < pair[1].as_bytes()));
        assert_eq!(walked.last().map(String::as_str), Some("Pads/µ Pad.otp"));
        assert_eq!(
            walk(&dir, &["OTP".to_owned()]).files.len(),
            9,
            "ASCII case ignored"
        );
        assert_eq!(
            walk(&dir, &[String::new()]).files.len(),
            10,
            "\"\" takes every file"
        );
        assert!(walk(&dir, &[]).files.is_empty(), "no file type takes none");
        let one = dir.join("Basses").join("Low.otp");
        assert_eq!(
            walk(&one, &[]).files,
            [Walked {
                relative: String::new(),
                path: one.clone()
            }],
            "a location naming a file is that file"
        );
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            std::os::unix::fs::symlink(&dir, dir.join("Pads").join("loop")).expect("link");
            let odd = dir.join("Pads").join(OsStr::from_bytes(b"\xff.otp"));
            fs::write(&odd, b"OTP1\0\0\0\0\0\0\xe0\x3f").expect("odd name");
            let found = walk(&dir, &otp);
            assert_eq!((found.files.len(), found.skipped), (9, 1));
            assert_eq!(
                fingerprint(&dir, &otp),
                expected()["walk"].as_str().expect("walk")
            );
        }
    }

    /// `sh -c <script>`; the file the request names becomes the script's `$1`.
    #[cfg(unix)]
    fn shell(script: &str) -> ChildCommand {
        ChildCommand {
            program: PathBuf::from("sh"),
            args: vec!["-c".into(), script.into(), "child".into()],
        }
    }

    /// A request for the shell child `script`, given a file holding the generator's batch line
    /// `lines` times as its `$1`.
    #[cfg(unix)]
    fn shell_request(name: &str, lines: usize, script: &str, limits: Limits) -> PresetRequest {
        let dir = temp_dir(name);
        let line = expected()["shell"]["batch_line"]
            .as_str()
            .expect("line")
            .to_owned();
        let file = dir.join("batches.txt");
        fs::write(&file, line.repeat(lines)).expect("batches");
        PresetRequest {
            file,
            dir: dir.join("presets"),
            child: shell(script),
            limits,
        }
    }

    #[cfg(unix)]
    const RESULT: &str =
        r#"echo 'dawsome-preset-result {"skipped":0,"failed":0,"errors":[],"locations":[]}'"#;

    /// The number a case of the generator's "shell" table holds.
    #[cfg(unix)]
    fn number(case: &str, key: &str) -> u64 {
        expected()["shell"][case][key].as_u64().expect(key)
    }

    // A child that prints one batch and crashes: the batch is the list, partial, with the plugin
    // scan's reason for the signal.
    #[cfg(unix)]
    #[test]
    fn a_crash_keeps_the_batches_printed_before_it() {
        let request = shell_request("crash", 1, r#"cat "$1"; kill -SEGV $$"#, LIMITS);
        let (index, _) = scan_file(&request, &mut |_| {});
        let crash = &expected()["shell"]["crash"];
        assert_eq!(index.presets.len() as u64, number("crash", "kept"));
        assert_eq!(index.status, IndexStatus::Partial);
        assert_eq!(index.reason.as_deref(), crash["reason"].as_str());
    }

    // 800 batches of 25 and a result: exactly the cap, all kept, none counted past it.
    #[cfg(unix)]
    #[test]
    fn exactly_the_cap_is_kept_whole() {
        let script = format!(r#"cat "$1"; {RESULT}"#);
        let batches = number("at_cap", "batches") as usize;
        let request = shell_request("at-cap", batches, &script, LIMITS);
        let mut heard = 0;
        let (index, _) = scan_file(&request, &mut |count| heard = count);
        assert_eq!(index.presets.len() as u64, number("at_cap", "kept"));
        assert_eq!((index.more, index.status), (0, IndexStatus::Ok));
        assert_eq!(heard, MAX_PRESETS, "progress counts the presets kept");
        assert_eq!(
            footer(&index, index.presets.len()),
            expected()["shell"]["at_cap"]["footer"]
                .as_str()
                .expect("footer")
        );
    }

    // A child that never stops printing batches: reading stops past 32 MiB, the whole lines
    // before it are counted, the first 20,000 kept, and the child is killed at once.
    #[cfg(unix)]
    #[test]
    fn output_past_the_limit_stops_the_child() {
        let started = Instant::now();
        let request = shell_request("over", 1000, r#"while :; do cat "$1"; done"#, LIMITS);
        let (index, _) = scan_file(&request, &mut |_| {});
        let over = &expected()["shell"]["over_output"];
        assert!(
            started.elapsed() < Duration::from_secs(9),
            "killed, not timed out"
        );
        assert_eq!(index.presets.len() as u64, number("over_output", "kept"));
        assert_eq!(index.more, number("over_output", "more"));
        assert_eq!(index.status, IndexStatus::Partial);
        assert_eq!(index.reason.as_deref(), over["reason"].as_str());
    }

    // A batch every 0.1 s for 12 s, then the result: each batch restarts the 10 s quiet time.
    #[cfg(unix)]
    #[test]
    fn batches_keep_a_slow_child_alive() {
        let batches = number("alive", "batches");
        let script = format!(
            r#"i=0; while [ $i -lt {batches} ]; do cat "$1"; sleep 0.1; i=$((i+1)); done; {RESULT}"#
        );
        let started = Instant::now();
        let (index, _) = scan_file(&shell_request("alive", 1, &script, LIMITS), &mut |_| {});
        assert!(started.elapsed() >= Duration::from_secs(12));
        assert_eq!((index.status, index.reason), (IndexStatus::Ok, None));
        assert_eq!(index.presets.len() as u64, number("alive", "kept"));
    }

    // A plugin's own lines and a batch cut short between batches are dropped; and they do not
    // keep a child alive: one printing only them goes at the quiet time.
    #[cfg(unix)]
    #[test]
    fn other_lines_are_dropped_and_keep_nothing_alive() {
        let script = format!(
            r#"echo noise; cat "$1"; echo 'loading...'; cat "$1"; echo 'dawsome-preset-batch [{{"na'; cat "$1"; {RESULT}"#
        );
        let (index, _) = scan_file(&shell_request("noise", 1, &script, LIMITS), &mut |_| {});
        assert_eq!(index.presets.len() as u64, number("noise", "kept"));
        assert_eq!(index.status, IndexStatus::Ok);

        let quiet = Limits {
            quiet: Duration::from_millis(500),
            total: PRESET_CAP,
        };
        let chatty = "while true; do echo 'loading...'; sleep 0.1; done";
        let started = Instant::now();
        let (index, _) = scan_file(&shell_request("chatty", 1, chatty, quiet), &mut |_| {});
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(index.reason.as_deref(), Some("timed out after 0.5 s"));
        assert_eq!(index.status, IndexStatus::Partial);
    }

    // A child that cannot start lists nothing and says why, and nothing is saved: the failure
    // is this program's, not the plugin's, so the next open tries again.
    #[test]
    fn a_child_that_cannot_start_fails_with_its_reason() {
        let dir = temp_dir("no-child");
        let file = dir.join("plugin.clap");
        fs::write(&file, b"").expect("file");
        let request = PresetRequest {
            file: file.clone(),
            dir: dir.join("presets"),
            child: ChildCommand {
                program: dir.join("no such program"),
                args: Vec::new(),
            },
            limits: LIMITS,
        };
        let opened = open(&request, &mut |_| {});
        assert!(opened.scanned && opened.unsaved.is_none());
        assert_eq!(opened.index.status, IndexStatus::Failed);
        let reason = opened.index.reason.clone().unwrap_or_default();
        assert!(reason.starts_with("cannot start the scan: "), "{reason}");
        assert!(footer(&opened.index, 0).starts_with("No presets · cannot list presets: "));
        assert!(!index_file(&request.dir, &file).exists());
        assert!(open(&request, &mut |_| {}).scanned);
    }

    // Sorting is by to_lowercase, the generator's str.lower(), never case folding: the micro
    // sign stays before the Greek letters folding would put it among.
    #[test]
    fn rows_sort_by_lowercase_not_case_folding() {
        let answers = expected();
        let names: Vec<&str> = answers["sort"]["names"]
            .as_array()
            .expect("names")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let preset = |name: &str| Preset {
            name: name.to_owned(),
            kind: LocationKind::Plugin,
            path: None,
            key: Some(name.to_owned()),
            plugins: Vec::new(),
            category: "Built-in".to_owned(),
            creators: Vec::new(),
            features: Vec::new(),
            flags: 0,
        };
        let index = PresetIndex {
            version: VERSION,
            file: PathBuf::from("/x.clap"),
            size: 0,
            mtime: 0,
            status: IndexStatus::Ok,
            reason: None,
            skipped: 0,
            failed: 0,
            errors: Vec::new(),
            more: 0,
            locations: Vec::new(),
            presets: names.iter().map(|name| preset(name)).collect(),
        };
        let sorted: Vec<&str> = rows(&index, "clap:any")
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(
            sorted,
            answers["sort"]["sorted"]
                .as_array()
                .expect("sorted")
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
        );
        assert_eq!(grouped(20_000), "20,000");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    // The walk limits are the generator's; a folder past them is marked "too big" within one
    // open's budget, and an index holding the mark stays current while files are added.
    #[test]
    fn a_folder_past_the_walk_limit_is_marked_and_not_walked_again() {
        let limits = &expected()["limits"];
        assert_eq!(limits["walk_entries"].as_u64(), Some(WALK_ENTRIES));
        assert_eq!(limits["walk_time_s"].as_u64(), Some(WALK_TIME.as_secs()));
        assert_eq!(limits["too_big"].as_str(), Some(TOO_BIG));
        assert_eq!(limits["max_folders"].as_u64(), Some(MAX_FOLDERS as u64));
        assert_eq!(limits["only_flag"].as_str(), Some(ONLY_FLAG));
        let dir = temp_dir("too-big");
        let folder = dir.join("big");
        for n in 0..=WALK_ENTRIES {
            let sub = folder.join(format!("{:03}", n / 1000));
            if n % 1000 == 0 {
                fs::create_dir_all(&sub).expect("folder");
            }
            fs::write(sub.join(format!("{n}.p")), b"").expect("file");
        }
        let plugin = dir.join("plugin.clap");
        fs::write(&plugin, b"plugin").expect("plugin");
        let location = Location {
            provider: "p".into(),
            name: "Big".into(),
            kind: LocationKind::File,
            path: Some(folder.to_string_lossy().into_owned()),
            flags: 0,
            extensions: vec![String::new()],
            walk: None,
        };
        let kept = fingerprinted(vec![location]);
        assert_eq!(kept[0].walk.as_deref(), Some(TOO_BIG));
        let (size, mtime) = catalogue::stamp(&plugin).expect("stamp");
        let index = PresetIndex {
            version: VERSION,
            file: plugin,
            size,
            mtime,
            status: IndexStatus::Ok,
            reason: None,
            skipped: 0,
            failed: 0,
            errors: Vec::new(),
            more: 0,
            locations: kept,
            presets: Vec::new(),
        };
        fs::write(folder.join("new.p"), b"").expect("one more");
        assert!(index.is_current(), "marked: the plugin file alone decides");
        let _ = fs::remove_dir_all(&dir);
    }

    // A link loop ends with the known fingerprint; a folder declared again is dropped, and
    // folders past the cap too, the plugin's own location kept.
    #[cfg(unix)]
    #[test]
    fn a_link_loop_ends_and_repeated_or_extra_folders_are_dropped() {
        let dir = temp_dir("loop-cap");
        preset_files(&dir);
        std::os::unix::fs::symlink(&dir, dir.join("Leads").join("again")).expect("link");
        let folder = |path: &Path| Location {
            provider: "p".into(),
            name: "F".into(),
            kind: LocationKind::File,
            path: Some(path.to_string_lossy().into_owned()),
            flags: 0,
            extensions: vec!["otp".into()],
            walk: None,
        };
        let mut declared = vec![Location {
            kind: LocationKind::Plugin,
            path: None,
            ..folder(&dir)
        }];
        declared.extend(std::iter::repeat_n(folder(&dir), 3));
        declared.extend((0..70).map(|n| folder(&dir.join(format!("none{n}")))));
        let kept = fingerprinted(declared);
        let max = expected()["limits"]["max_folders"].as_u64().expect("cap") as usize;
        assert_eq!(kept.len(), 1 + max, "the plugin's own and {max} folders");
        assert_eq!(kept[1].walk.as_deref(), expected()["walk"].as_str());
        assert_eq!(
            kept.iter().filter(|l| l.path == folder(&dir).path).count(),
            1
        );
    }

    // The child's arguments: preset files after --only, then the plugin file; anything else is
    // refused. `pick` keeps only a location's own preset files, named as the walk names them.
    #[test]
    fn child_args_and_pick() {
        let only = |args: &[&str]| child_args(args.iter().map(|a| a.to_string()));
        assert_eq!(
            only(&["--only", "/p/a.otp", "--only", "/p/b.otp", "x.clap"]),
            Ok((
                PathBuf::from("x.clap"),
                vec!["/p/a.otp".into(), "/p/b.otp".into()]
            ))
        );
        assert_eq!(only(&["x.clap"]), Ok((PathBuf::from("x.clap"), Vec::new())));
        assert!(only(&[]).is_err() && only(&["--only", "x.clap"]).is_err());
        assert!(only(&["--other", "a", "x.clap"]).is_err());
        let root = Path::new("/r/presets");
        let asked: Vec<String> = [
            "/r/presets/Leads/Bright.otp",
            "/r/presets/../x.otp",
            "/r/other/y.otp",
            "/r/presets/notes.txt",
        ]
        .map(String::from)
        .to_vec();
        let picked = pick(root, &["otp".to_owned()], &asked);
        assert_eq!(picked.files.len(), 1);
        assert_eq!(picked.files[0].relative, "Leads/Bright.otp");
    }

    // A first child that names two refused files: one more child is asked for them alone
    // (--only before each), and the one it lists leaves the errors; the other keeps its error.
    #[cfg(unix)]
    #[test]
    fn a_second_child_reads_the_refused_files() {
        let preset = r#"{"name":"A","kind":"file","path":"/p/a.otp","key":null,"plugins":[],"category":"C","creators":[],"features":[],"flags":0}"#;
        let first = r#"{"skipped":0,"failed":2,"errors":[{"path":"/p/a.otp","message":"busy"},{"path":"/p/b.otp","message":"bad"}],"locations":[]}"#;
        let again = r#"{"skipped":0,"failed":1,"errors":[{"path":"/p/b.otp","message":"bad"}],"locations":[]}"#;
        let script = format!(
            r#"if [ "$1" = --only ] && [ "$2" = /p/a.otp ] && [ "$3" = --only ] && [ "$4" = /p/b.otp ]; then echo 'dawsome-preset-batch [{preset}]'; echo 'dawsome-preset-result {again}'; else echo 'dawsome-preset-result {first}'; fi"#
        );
        let dir = temp_dir("retry");
        let file = dir.join("plugin.clap");
        fs::write(&file, b"").expect("file");
        let request = PresetRequest {
            file,
            dir: dir.join("presets"),
            child: shell(&script),
            limits: LIMITS,
        };
        let (index, _) = scan_file(&request, &mut |_| {});
        assert_eq!(index.status, IndexStatus::Ok);
        assert_eq!(index.presets.len(), 1);
        assert_eq!(index.failed, 1);
        assert_eq!(
            index.errors,
            [PresetError {
                path: Some("/p/b.otp".into()),
                message: "bad".into()
            }]
        );
    }
}
