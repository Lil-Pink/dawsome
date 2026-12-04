//! The app's side of plugin presets: each CLAP plugin file's preset index, opened on a worker
//! thread (made by a preset child, `--preset-scan-child`, when the saved one is not current) and
//! kept by file; each VST3 class's `.vstpreset` files, listed on a worker thread afresh each time
//! its page opens (`dawsome_host_vst3::presets`: no plugin code runs) and kept by class; a
//! preset load as one undo step; and what the parameter window's Presets page shows (its view:
//! `ui/presets.rs`).
//!
//! A VST3 load reads the file whole and checks it; the document then takes the file's states
//! as one `SetProcessorState` step, which the VST3 host's `sync_state` loads into the plugin as
//! it loads an undo's. A file it refuses (short, cut, a chunk past its end, another plugin's)
//! leaves the document as it was and says why. A state over 4 MiB goes into the document with
//! no undo step, as every state that big does.
//!
//! A CLAP load:
//! A load asks the plugin on this thread (its main thread). What it changed is judged against
//! the plugin's own state just before the call ([`ask_plugin`], [`changed_since`]), never
//! against the document's, which holds no state while the plugin plays its own start. Its state
//! is captured when the call returns changed, and again when the plugin says it loaded
//! ([`NoticeKind::PresetLoaded`]): some plugins apply a preset on their audio thread, after the
//! call. A capture records only when the bytes differ from the document's (a document holding
//! none counting as the plugin's initial state), so the two give one `SetProcessorState` edit,
//! "Plugin settings" in the history. A refused load leaves the document as it was and says why.
//! A plugin that has neither said it loaded nor changed its state [`LOAD_WAIT`] after the call
//! is captured then if it changed, and the user told it has not loaded when it did not. Known
//! limit: a plugin that applies presets only while it processes audio does nothing while the
//! app is stopped and silent; its preset lands, as one step, when audio next runs. (Surge XT
//! 1.3.4 applies a patch during the call, stopped or not.)
//!
//! [`NoticeKind::PresetLoaded`]: dawsome_engine::processor::NoticeKind::PresetLoaded

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use dawsome_engine::edit::{changed_nothing, Edit};
use dawsome_engine::processor::{
    Captured, HostError, HostNotice, NoticeKind, PresetAt, ProcessorHost,
};
use dawsome_engine::project::ProcessorOwner;
use dawsome_host_common::catalogue::PluginFormat;
use dawsome_host_common::presets::{self, Opened, Preset, PresetIndex, PresetRequest};
use dawsome_host_common::scan::ChildCommand;

use super::plugins::{host_of, UNDOABLE_STATE_BYTES};
use super::App;
use crate::play_to::PresetPick;
use crate::session::{Session, SessionError};
use crate::ui::presets::{PresetLine, PresetList, PresetView};

/// How long a load may take to show before the user is told it has not.
pub(super) const LOAD_WAIT: Duration = Duration::from_secs(2);

/// Where the app's preset indexes are kept and the child that makes them.
#[derive(Debug, Clone)]
pub struct PresetSetup {
    /// The index folder: `presets` in the cache folder, or under `--cache-dir`.
    pub dir: PathBuf,
    /// This program as a preset child.
    pub child: ChildCommand,
}

/// What the Presets page and the menus send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginPresetMessage {
    /// Open the preset list of `owner`'s plugin (its file's index, made again when stale).
    Open(ProcessorOwner),
    /// The parameter window on `owner`'s plugin, on its Presets page, the list opened: a
    /// "Presets…" row of a channel's or a slot's menu.
    Show(ProcessorOwner),
    /// Load the preset in `row` of `owner`'s list, in [`presets::rows`]'s order.
    Load { owner: ProcessorOwner, row: usize },
    /// Load the preset `by` rows from the one marked, in the list as filtered (Up, Down).
    Step { owner: ProcessorOwner, by: isize },
    /// Make `owner`'s plugin file's index again, from a preset child.
    Rescan(ProcessorOwner),
}

/// Where a plugin's presets come from, which its list is kept by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Source {
    /// A CLAP plugin file: its preset index.
    Clap(PathBuf),
    /// A VST3 class (`vst3:<class id>`): its `.vstpreset` files.
    Vst3(String),
}

/// A plugin's preset list as the app has it.
#[derive(Debug)]
pub enum PluginPresetList<'a> {
    /// The plugin has no file the app can list presets of (missing, or no index folder).
    Unavailable,
    /// Its index is being opened (a child may be listing): presets kept so far.
    Opening { found: usize },
    /// Its index, and the plugin's id as its presets name it (`clap:<id>`, `vst3:<id>`), for
    /// [`presets::rows`] and [`presets::list_text`].
    Ready {
        index: &'a PresetIndex,
        plugin: String,
    },
}

/// What a running open has said: a count as each batch arrives, then the index.
enum Progress {
    Found(usize),
    Done(PresetIndex),
}

struct Opening {
    receiver: mpsc::Receiver<Progress>,
    found: usize,
}

/// The preset a plugin last loaded, as asked or as it said: the list's mark.
#[derive(Debug)]
struct Mark {
    /// The plugin it was loaded into (a mark of another plugin's on the same channel or slot
    /// is stale).
    plugin: String,
    at: PresetAt,
    /// The document's state once the load showed; until then, `None`. The mark is shown while
    /// the document holds that state: an undo of the load takes it away, its redo back.
    showed: Option<Option<String>>,
}

/// A load that returned and has not been told of.
#[derive(Debug)]
struct Wait {
    name: String,
    plugin: String,
    /// The plugin's own state just before the call.
    prior: Option<String>,
    until: Instant,
}

/// The open indexes, by where they come from; the opens running; the loads waiting to show.
#[derive(Default)]
pub(super) struct Presets {
    pub(super) indexes: BTreeMap<Source, PresetIndex>,
    opening: BTreeMap<Source, Opening>,
    marks: BTreeMap<ProcessorOwner, Mark>,
    waiting: BTreeMap<ProcessorOwner, Wait>,
    /// The last word about a load for the page's footer: refused, not loaded, a problem.
    note: Option<(ProcessorOwner, String)>,
    /// `--load-preset` in a window run: loaded once its plugin's list is open.
    pub(super) at_start: Option<PresetPick>,
}

impl Presets {
    /// Whether an open runs or a load waits: the plugin pump must keep ticking.
    pub(super) fn busy(&self) -> bool {
        !self.opening.is_empty() || !self.waiting.is_empty()
    }

    /// Another document: no load of the last one's waits, nor marks its plugins. The indexes
    /// stay: they are the plugin files', not the document's.
    pub(super) fn forget_loads(&mut self) {
        self.marks.clear();
        self.waiting.clear();
        self.note = None;
    }
}

/// Asks `owner`'s plugin to load `at`: its state just before the call, which what the load
/// changed is judged against, or why it refused. The window and the scripted door both load
/// through this and [`changed_since`].
pub(crate) fn ask_plugin(
    host: &dyn ProcessorHost,
    owner: ProcessorOwner,
    at: &PresetAt,
) -> Result<Option<String>, HostError> {
    let prior = host
        .capture_state(owner)
        .ok()
        .map(|captured| captured.state);
    host.load_preset(owner, at)?;
    Ok(prior)
}

/// `owner`'s state now, when it is not `prior`: what a load has changed so far.
pub(crate) fn changed_since(
    host: &dyn ProcessorHost,
    owner: ProcessorOwner,
    prior: Option<&str>,
) -> Option<Captured> {
    let now = host.capture_state(owner).ok()?;
    (prior != Some(now.state.as_str())).then_some(now)
}

/// What the user is told of a load the plugin neither reported nor showed in [`LOAD_WAIT`].
pub(crate) fn not_loaded(name: &str) -> String {
    format!("\u{201c}{name}\u{201d} has not loaded yet: some plugins load a preset only while audio plays")
}

/// What the user is told of a preset the plugin took with a problem it reported.
fn problem(name: &str, message: &str) -> String {
    format!("\u{201c}{name}\u{201d} loaded with a problem: {message}")
}

/// What the page's footer says of a VST3 plugin with no presets: where to put them.
pub(crate) fn put_here(folder: &str) -> String {
    format!("Put .vstpreset files in {folder}")
}

/// What [`apply_state`] did.
pub(crate) struct StateApplied {
    /// The edit that undoes it; or the plugin's reason for refusing the state, the document then
    /// as it was before.
    pub taken: Result<Edit, String>,
    /// What the plugin's host said meanwhile of anything else, for the caller to act on.
    pub other: Vec<HostNotice>,
}

/// `state` put in as `owner`'s (the document's, with no undo step) and the host of `plugin` (its
/// id) asked at once whether the plugin took it, which [`ProcessorHost::sync_state`] loads during
/// the edit: a refusal puts the document back as it was, which gives the plugin its previous
/// state again. Why at once and before any step: a refusal heard later left a step, a mark and
/// a saved file holding bytes the plugin never took. The window's load and the door's share it.
pub(crate) fn apply_state(
    session: &mut Session,
    owner: ProcessorOwner,
    plugin: &str,
    state: String,
) -> Result<StateApplied, SessionError> {
    let inverse = session.apply_live(Edit::SetProcessorState {
        owner,
        state: Some(state),
    })?;
    let mut refused = None;
    let mut other = Vec::new();
    if let Some(host) = session.registry().host(plugin) {
        for HostNotice { owner: of, kind } in host.tick() {
            match kind {
                NoticeKind::Failed(reason) if of == owner && refused.is_none() => {
                    refused = Some(reason);
                }
                kind => other.push(HostNotice { owner: of, kind }),
            }
        }
    }
    let taken = match refused {
        None => Ok(inverse),
        Some(reason) => {
            session.apply_live(inverse)?;
            Err(reason)
        }
    };
    Ok(StateApplied { taken, other })
}

/// The state a load of the VST3 `preset` gives `plugin` (`vst3:<class id>`), or why its file
/// is refused.
pub(crate) fn vst3_state(preset: &Preset, plugin: &str) -> Result<Captured, String> {
    let class = plugin.strip_prefix("vst3:").unwrap_or(plugin);
    let path = preset.path.as_deref().ok_or("it has no preset file")?;
    dawsome_host_vst3::presets::read_state(Path::new(path), class)
}

/// What the page says when a filter keeps no preset.
pub(crate) fn no_match(words: &str) -> String {
    format!("No preset matches \u{201c}{words}\u{201d}.")
}

/// A preset as `--load-preset` names it: `<category>/<name>`.
fn named(preset: &Preset) -> String {
    format!("{}/{}", preset.category, preset.name)
}

impl App {
    pub(super) fn plugin_preset_message(&mut self, message: PluginPresetMessage) {
        match message {
            PluginPresetMessage::Open(owner) => self.open_presets(owner),
            PluginPresetMessage::Show(owner) => self.show_presets(owner),
            PluginPresetMessage::Load { owner, row } => self.load_preset_row(owner, row),
            PluginPresetMessage::Step { owner, by } => self.step_preset(owner, by),
            PluginPresetMessage::Rescan(owner) => self.rescan_presets(owner),
        }
    }

    /// Where `owner`'s presets come from and its id as presets name it, for a plugin the
    /// catalogue lists.
    fn preset_plugin(&self, owner: ProcessorOwner) -> Option<(Source, String)> {
        let id = self.plugin_reference(owner)?.id.clone();
        let source = if let Some(plugin) = id.strip_prefix("clap:") {
            let catalogue = self.host.clap.catalogue();
            let (record, _) = catalogue.find(PluginFormat::Clap, plugin)?;
            Source::Clap(record.file.clone())
        } else {
            let class = id.strip_prefix("vst3:")?;
            self.host.vst3.catalogue().find(PluginFormat::Vst3, class)?;
            Source::Vst3(id.clone())
        };
        Some((source, id))
    }

    /// `owner`'s preset list: what the Presets page draws.
    pub(crate) fn preset_list(&self, owner: ProcessorOwner) -> PluginPresetList<'_> {
        let Some((source, plugin)) = self.preset_plugin(owner) else {
            return PluginPresetList::Unavailable;
        };
        let listable = matches!(source, Source::Vst3(_)) || self.host.presets.is_some();
        match (
            self.presets.indexes.get(&source),
            self.presets.opening.get(&source),
        ) {
            (Some(index), _) => PluginPresetList::Ready { index, plugin },
            (None, Some(opening)) => PluginPresetList::Opening {
                found: opening.found,
            },
            // Asked for as the page opens: it is about to be.
            (None, None) if listable => PluginPresetList::Opening { found: 0 },
            (None, None) => PluginPresetList::Unavailable,
        }
    }

    /// The preset `owner`'s plugin last loaded, as asked here or as it said, while the
    /// document holds what that load gave (or it has not shown yet).
    pub(crate) fn preset_mark(&self, owner: ProcessorOwner) -> Option<&PresetAt> {
        let mark = self.presets.marks.get(&owner)?;
        let plugin = self.plugin_reference(owner)?;
        let holds = match &mark.showed {
            None => true,
            Some(state) => *state == plugin.state,
        };
        (mark.plugin == plugin.id && holds).then_some(&mark.at)
    }

    /// Opens `owner`'s preset list on a worker thread, unless it is opening: a CLAP plugin
    /// file's index unless it is open, a VST3 class's files afresh (the list kept meanwhile);
    /// [`App::poll_presets`] takes it.
    fn open_presets(&mut self, owner: ProcessorOwner) {
        let Some((source, _)) = self.preset_plugin(owner) else {
            return;
        };
        if self.presets.opening.contains_key(&source) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        match &source {
            Source::Clap(file) => {
                let Some(setup) = &self.host.presets else {
                    return;
                };
                if self.presets.indexes.contains_key(&source) {
                    return;
                }
                let request = PresetRequest {
                    file: file.clone(),
                    dir: setup.dir.clone(),
                    child: setup.child.clone(),
                    limits: presets::LIMITS,
                };
                std::thread::spawn(move || {
                    let found = sender.clone();
                    let opened: Opened = presets::open(&request, &mut |count| {
                        let _ = found.send(Progress::Found(count));
                    });
                    let _ = sender.send(Progress::Done(opened.index));
                });
            }
            Source::Vst3(id) => {
                let catalogue = self.host.vst3.catalogue();
                let class = id.strip_prefix("vst3:").unwrap_or(id);
                let Some((file, plugin)) = catalogue.find(PluginFormat::Vst3, class) else {
                    return;
                };
                let (file, plugin) = (file.file.clone(), plugin.clone());
                let roots = self.host.vst3_presets.clone();
                std::thread::spawn(move || {
                    let listed = dawsome_host_vst3::presets::list(&roots, &plugin, &file);
                    let _ = sender.send(Progress::Done(listed));
                });
            }
        }
        self.presets
            .opening
            .insert(source, Opening { receiver, found: 0 });
    }

    /// The parameter window on `owner`'s plugin, on its Presets page, its list opened.
    fn show_presets(&mut self, owner: ProcessorOwner) {
        let other = self.panel.as_ref().is_none_or(|panel| panel.owner != owner);
        self.open_panel(owner);
        if self.panel.is_none() {
            return;
        }
        if other {
            self.params.presets = Default::default();
        }
        self.params.page = crate::ui::param_window::Page::Presets;
        self.params.presets.reveal_mark = true;
        self.open_presets(owner);
    }

    /// `owner`'s preset list made again: a CLAP plugin file's saved index deleted and a child
    /// asked anew, a VST3 class's files listed anew.
    fn rescan_presets(&mut self, owner: ProcessorOwner) {
        let Some((source, _)) = self.preset_plugin(owner) else {
            return;
        };
        if self.presets.opening.contains_key(&source) {
            return;
        }
        if let (Source::Clap(file), Some(setup)) = (&source, &self.host.presets) {
            // Gone already is as good: the open below finds no current index either way.
            let _ = std::fs::remove_file(presets::index_file(&setup.dir, file));
        }
        self.presets.indexes.remove(&source);
        self.open_presets(owner);
    }

    /// Takes what the opens running have said since the last tick: their counts, and the
    /// indexes done. One whose file could not be written is still listed; the next open makes
    /// it again.
    pub(super) fn poll_presets(&mut self) {
        let mut done = Vec::new();
        for (source, opening) in &mut self.presets.opening {
            loop {
                match opening.receiver.try_recv() {
                    Ok(Progress::Found(count)) => opening.found = count,
                    Ok(Progress::Done(index)) => {
                        done.push((source.clone(), Some(index)));
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        done.push((source.clone(), None));
                        break;
                    }
                }
            }
        }
        let any = !done.is_empty();
        for (source, index) in done {
            self.presets.opening.remove(&source);
            if let Some(index) = index {
                self.presets.indexes.insert(source, index);
            }
        }
        if any {
            self.load_at_start();
        }
    }

    /// `--load-preset` in a window run: loads its preset once its plugin's list is open; says
    /// on stderr when the list has no such preset or the plugin none to list.
    fn load_at_start(&mut self) {
        let Some(pick) = self.presets.at_start.clone() else {
            return;
        };
        let wanted = format!("{}/{}", pick.category, pick.name);
        let found = match self.preset_list(pick.owner) {
            PluginPresetList::Opening { .. } => return,
            PluginPresetList::Ready { index, plugin } => presets::rows(index, &plugin)
                .into_iter()
                .find(|preset| named(preset) == wanted)
                .cloned(),
            PluginPresetList::Unavailable => None,
        };
        self.presets.at_start = None;
        match found {
            Some(preset) => self.load_preset(pick.owner, &preset),
            None => eprintln!(
                "dawsome-app: --load-preset: no preset \u{201c}{wanted}\u{201d} is listed"
            ),
        }
    }

    /// `--load-preset` in a window run: the list of its plugin opened, the load made once it is.
    pub fn load_preset_at_start(&mut self, pick: PresetPick) {
        let owner = pick.owner;
        self.loaded_at_start = Some(owner);
        self.presets.at_start = Some(pick);
        self.open_presets(owner);
        self.load_at_start();
    }

    /// Loads the preset in `row` of `owner`'s list; captures when the call returns.
    fn load_preset_row(&mut self, owner: ProcessorOwner, row: usize) {
        let PluginPresetList::Ready { index, plugin } = self.preset_list(owner) else {
            return;
        };
        let Some(preset) = presets::rows(index, &plugin).get(row).copied().cloned() else {
            return;
        };
        self.load_preset(owner, &preset);
    }

    /// Loads the preset `by` rows past the marked one in `owner`'s list as filtered: from none
    /// marked, Down the first and Up the last; past either end, nothing.
    fn step_preset(&mut self, owner: ProcessorOwner, by: isize) {
        let PluginPresetList::Ready { index, plugin } = self.preset_list(owner) else {
            return;
        };
        let words = &self.params.presets.filter;
        let rows = presets::rows(index, &plugin);
        let kept: Vec<usize> = (0..rows.len())
            .filter(|&row| presets::filter_keeps(rows[row], words))
            .collect();
        let mark = self.preset_mark(owner);
        let at = kept.iter().position(|&row| {
            mark.is_some_and(|at| rows[row].path == at.path && rows[row].key == at.key)
        });
        let next = match at {
            Some(at) => at.checked_add_signed(by).filter(|&next| next < kept.len()),
            None if by > 0 => (!kept.is_empty()).then_some(0),
            None => kept.len().checked_sub(1),
        };
        let Some(row) = next.map(|next| kept[next]) else {
            return;
        };
        // Its item in the list as drawn: the rows kept before it, and a title where each of
        // their categories begins.
        let mut item = 0;
        let mut heading = None;
        for &kept_row in &kept {
            let category = &rows[kept_row].category;
            if heading != Some(category) {
                heading = Some(category);
                item += usize::from(!category.is_empty());
            }
            if kept_row == row {
                break;
            }
            item += 1;
        }
        let preset = rows[row].clone();
        self.load_preset(owner, &preset);
        self.params.reveal_preset(item);
    }

    /// Asks `owner`'s plugin to load `preset`: on `Ok` its state is captured at once when the
    /// call changed it, and again when it says it loaded; a refusal leaves the document as it
    /// is and puts up why.
    pub(super) fn load_preset(&mut self, owner: ProcessorOwner, preset: &Preset) {
        let at = PresetAt {
            path: preset.path.clone(),
            key: preset.key.clone(),
        };
        let plugin = self
            .plugin_reference(owner)
            .map(|plugin| plugin.id.clone())
            .unwrap_or_default();
        if plugin.starts_with("vst3:") {
            return self.load_vst3_preset(owner, preset, plugin, at);
        }
        let (asked, changed) = match host_of(&self.session, owner) {
            Some(host) => match ask_plugin(host, owner, &at) {
                Ok(prior) => {
                    let changed = changed_since(host, owner, prior.as_deref()).is_some();
                    (Ok(prior), changed)
                }
                Err(error) => (Err(error), false),
            },
            None => (Err(HostError::Missing), false),
        };
        match asked {
            Ok(prior) => {
                if changed {
                    self.capture_preset(owner);
                }
                let wait = Wait {
                    name: preset.name.clone(),
                    plugin: plugin.clone(),
                    prior,
                    until: Instant::now() + LOAD_WAIT,
                };
                self.presets.waiting.insert(owner, wait);
                let mark = Mark {
                    plugin,
                    at,
                    showed: None,
                };
                self.presets.marks.insert(owner, mark);
                self.presets.note = None;
            }
            Err(error) => {
                let reason = match error {
                    HostError::Failed(reason) => reason,
                    HostError::Missing => "the plugin is not running".into(),
                };
                let words = format!("Could not load \u{201c}{}\u{201d}: {reason}", preset.name);
                self.preset_note(owner, words);
            }
        }
    }

    /// Loads the VST3 `preset` into `owner`'s `plugin`: its file read whole and checked, its
    /// states one `SetProcessorState` step (none when the document holds them already, and
    /// none, as for any state over 4 MiB, when they are that big). A file refused, by the app or
    /// by the plugin ([`apply_state`]), leaves the document as it is and puts up why.
    fn load_vst3_preset(
        &mut self,
        owner: ProcessorOwner,
        preset: &Preset,
        plugin: String,
        at: PresetAt,
    ) {
        let captured = match vst3_state(preset, &plugin) {
            Ok(captured) => captured,
            Err(reason) => {
                let words = format!("Could not load \u{201c}{}\u{201d}: {reason}", preset.name);
                return self.preset_note(owner, words);
            }
        };
        let applied = apply_state(&mut self.session, owner, &plugin, captured.state.clone());
        let StateApplied { taken, other } = match applied {
            Ok(applied) => applied,
            Err(error) => return self.after_edit(Err(error)),
        };
        for notice in other {
            self.handle_plugin_notice(notice);
        }
        let inverse = match taken {
            Ok(inverse) => inverse,
            Err(reason) => {
                self.after_edit(Ok(()));
                let words = format!("Could not load \u{201c}{}\u{201d}: {reason}", preset.name);
                return self.preset_note(owner, words);
            }
        };
        if captured.bytes > UNDOABLE_STATE_BYTES {
            self.session.mark_unsaved();
        } else {
            let edit = Edit::SetProcessorState {
                owner,
                state: Some(captured.state.clone()),
            };
            if !changed_nothing(&edit, &inverse) {
                self.session.record(inverse);
            }
        }
        self.after_edit(Ok(()));
        self.presets.waiting.remove(&owner);
        let mark = Mark {
            plugin,
            at,
            showed: Some(Some(captured.state)),
        };
        self.presets.marks.insert(owner, mark);
        self.presets.note = None;
    }

    /// The user told `words` about a load of `owner`'s: in the toolbar and the page's footer.
    fn preset_note(&mut self, owner: ProcessorOwner, words: String) {
        self.notice = Some(words.clone());
        self.presets.note = Some((owner, words));
    }

    /// The plugin said it loaded `at`: the mark moves there and its state is captured soon.
    pub(super) fn preset_loaded(&mut self, owner: ProcessorOwner, at: PresetAt) {
        self.presets.waiting.remove(&owner);
        // "Has not loaded yet" is stale once it has.
        if let Some((_, words)) = self.presets.note.take_if(|(of, _)| *of == owner) {
            if self.notice.as_deref() == Some(words.as_str()) {
                self.notice = None;
            }
        }
        let plugin = self
            .plugin_reference(owner)
            .map(|plugin| plugin.id.clone())
            .unwrap_or_default();
        let mark = Mark {
            plugin,
            at,
            showed: None,
        };
        self.presets.marks.insert(owner, mark);
        self.capture_soon(owner);
    }

    /// The plugin took a preset but reported a problem with it: the user is told, of the
    /// preset when a load of ours waits, else of the plugin.
    pub(super) fn preset_problem(&mut self, owner: ProcessorOwner, message: &str) {
        let words = match self.presets.waiting.get(&owner) {
            Some(wait) => problem(&wait.name, message),
            None => {
                let name = self
                    .plugin_reference(owner)
                    .map_or_else(String::new, |plugin| plugin.display_name().to_owned());
                format!("{name}: a preset loaded with a problem: {message}")
            }
        };
        self.preset_note(owner, words);
    }

    /// A capture of `owner`'s state just ended: a mark waiting for its load to show takes the
    /// document's state now, unless its load still waits.
    pub(super) fn preset_captured(&mut self, owner: ProcessorOwner) {
        if self.presets.waiting.contains_key(&owner) {
            return;
        }
        let state = self
            .plugin_reference(owner)
            .map(|plugin| plugin.state.clone());
        if let (Some(mark), Some(state)) = (self.presets.marks.get_mut(&owner), state) {
            if mark.showed.is_none() {
                mark.showed = Some(state);
            }
        }
    }

    /// Loads past [`LOAD_WAIT`] with no word from the plugin: captured when the plugin's state
    /// moved from its state before the call, else the user is told the preset has not loaded.
    /// A wait whose channel or slot is gone, or plays another plugin now, is dropped.
    pub(super) fn presets_overdue(&mut self, now: Instant) {
        let overdue: Vec<ProcessorOwner> = self
            .presets
            .waiting
            .iter()
            .filter(|(_, wait)| wait.until <= now)
            .map(|(owner, _)| *owner)
            .collect();
        for owner in overdue {
            let Some(wait) = self.presets.waiting.remove(&owner) else {
                continue;
            };
            let same = self
                .plugin_reference(owner)
                .is_some_and(|plugin| plugin.id == wait.plugin);
            let Some(host) = host_of(&self.session, owner).filter(|_| same) else {
                continue;
            };
            if changed_since(host, owner, wait.prior.as_deref()).is_some() {
                self.capture_preset(owner);
            } else {
                self.preset_note(owner, not_loaded(&wait.name));
            }
        }
    }

    /// The Presets page of `owner`'s plugin as drawn, and as `--dump-presets` writes it.
    pub(crate) fn preset_view(&self, owner: ProcessorOwner) -> PresetView<'_> {
        let filter = self.params.presets.filter.as_str();
        let note = self
            .presets
            .note
            .as_ref()
            .filter(|(of, _)| *of == owner)
            .map(|(_, words)| words.clone());
        let name = self
            .plugin_reference(owner)
            .map_or("this plugin", |plugin| plugin.display_name());
        let (list, footer) = match self.preset_list(owner) {
            PluginPresetList::Unavailable => (
                PresetList::Said(format!("The presets of {name} cannot be listed here.")),
                String::new(),
            ),
            PluginPresetList::Opening { found } => (
                PresetList::Said(format!("Finding presets\u{2026} {found} found")),
                String::new(),
            ),
            PluginPresetList::Ready { index, plugin } => {
                let rows = presets::rows(index, &plugin);
                let mark = self.preset_mark(owner);
                let mut lines = Vec::new();
                let mut heading = None;
                let mut matched = 0;
                for (row, preset) in rows.iter().enumerate() {
                    if !presets::filter_keeps(preset, filter) {
                        continue;
                    }
                    matched += 1;
                    // A VST3 file at the top of its plugin's folder sits under no heading.
                    if heading != Some(&preset.category) {
                        heading = Some(&preset.category);
                        if !preset.category.is_empty() {
                            lines.push(PresetLine::Heading(presets::category_label(
                                &preset.category,
                            )));
                        }
                    }
                    lines.push(PresetLine::Row {
                        row,
                        name: &preset.name,
                        maker: preset.creators.first().map_or("", String::as_str),
                        marked: mark
                            .is_some_and(|at| preset.path == at.path && preset.key == at.key),
                    });
                }
                let first_folder = index.locations.first().and_then(|at| at.path.as_deref());
                let footer = match (rows.is_empty(), first_folder) {
                    (true, Some(folder)) if plugin.starts_with("vst3:") => put_here(folder),
                    _ if filter.split_whitespace().next().is_some() => {
                        presets::footer_matching(index, matched, rows.len())
                    }
                    _ => presets::footer(index, rows.len()),
                };
                let list = match (rows.is_empty(), lines.is_empty()) {
                    (true, _) => PresetList::Said(format!("No presets for {name}.")),
                    (false, true) => PresetList::Said(no_match(filter)),
                    (false, false) => PresetList::Lines(lines),
                };
                (list, footer)
            }
        };
        PresetView {
            owner,
            list,
            footer,
            note,
            filter,
            scroll: self.params.presets.scroll,
        }
    }

    /// `--dump-presets`: the Presets page of the parameter window's plugin as text: what its
    /// list shows (category lines, each preset's name indented by two spaces), or what it says
    /// in place of one; its footer; then the marked preset (`<category>/<name>`), the undo
    /// steps and the notice.
    pub(super) fn presets_dump(&self, owner: ProcessorOwner) -> String {
        let view = self.preset_view(owner);
        let mut dump = String::new();
        match &view.list {
            PresetList::Said(words) => dump.push_str(&format!("{words}\n")),
            PresetList::Lines(lines) => {
                for line in lines {
                    match line {
                        PresetLine::Heading(label) => dump.push_str(&format!("{label}\n")),
                        PresetLine::Row { name, .. } => dump.push_str(&format!("  {name}\n")),
                    }
                }
            }
        }
        if !view.footer.is_empty() {
            dump.push_str(&format!("{}\n", view.footer));
        }
        let marked = match self.preset_list(owner) {
            PluginPresetList::Ready { index, plugin } => {
                let mark = self.preset_mark(owner);
                presets::rows(index, &plugin)
                    .into_iter()
                    .find(|p| mark.is_some_and(|at| p.path == at.path && p.key == at.key))
                    .map(named)
            }
            _ => None,
        };
        let undo = self.session.history().undo_len();
        let notice = self.notice.as_deref().unwrap_or("none");
        dump.push_str(&format!(
            "marked: {}\nundo: {undo}\nnotice: {notice}\n",
            marked.as_deref().unwrap_or("none")
        ));
        dump
    }
}
