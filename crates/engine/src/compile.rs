//! Turns the project document into the [`PlanUpdate`] the player reads: a new plan, rebuilding
//! only the patterns an edit touched, the processors to create, drop or retune (the effects in
//! mixer slots and the instruments of plugin channels), and the sources of the audio clips.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use thiserror::Error;

use crate::dsp::edits;
use crate::dsp::instrument::Instrument;
use crate::dsp::laws::{channel_pan_gains, fader_gain};
use crate::dsp::sampler::{playback_speed, SampleBuffer};
use crate::dsp::shape::Shape;
use crate::edit::Touched;
use crate::plan::{
    AudioClipPlan, AutomationPlan, AutomationWindow, ChannelPlan, ChannelSound, ClipPlan,
    InsertPlan, InstrumentSound, MidiOutPlan, MixerPlan, NoteEvent, PatternPlan, PlanUpdate,
    PlayMode, PlayPlan, Playing, ProcessorSlot, Ramp, Rate, RuntimeDelta, SendPlan, ShapedSample,
    SongPlan, PLUGIN_CHANNELS, PROCESSOR_SLOTS, TABLE_SLOTS,
};
use crate::processor::{
    param_values, HostError, ProcessContext, Processor, ProcessorFactory, Registry,
};
use crate::project::{
    declick_frames, loop_text, AutomationId, AutomationPoint, AutomationTarget, ChannelId,
    ChannelKind, Clip, ClipId, ClipItem, ClipStretch, InsertId, Pattern, PatternId, ProcessorOwner,
    ProcessorRef, Project, SliceMode, SoundEdits, TrackId, MAX_AUDIO_CLIPS, MAX_VOLUME,
};
use crate::source::{ClipSource, MemorySource, SourceSlot};
use crate::time::{self, MeterMap, Ticks};
use crate::transport::ParamTarget;
use crate::warp::WarpMarker;

/// Why a compile failed. A failed compile changes nothing the next compile depends on.
#[derive(Debug, Error)]
pub enum CompileError<E> {
    /// A sample file could not be loaded; the loader's own error.
    #[error(transparent)]
    Load(E),
    #[error(transparent)]
    Mixer(#[from] MixerError),
}

/// A mixer the player cannot run.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MixerError {
    /// The sends form a loop: `validate` and the edits refuse one, so only a project that never
    /// passed them can get here.
    #[error("routing cycle through inserts {}", loop_text(&.0.iter().map(|id| id.0).collect::<Vec<_>>()))]
    RoutingCycle(Vec<InsertId>),
    #[error("every one of the {PROCESSOR_SLOTS} effect slots the player has is in use")]
    SlotsFull,
    #[error("a project plays at most {PLUGIN_CHANNELS} plugin channels")]
    PluginChannelsFull,
}

/// Where a compile gets the sounds a project plays: the decoded files of sampler channels, and
/// a source for each audio clip. The media layer implements it with real files; tests with
/// buffers of their own.
pub trait Sounds {
    type Error;

    /// The decoded sound of a channel's file, given its path as the project writes it; `None`
    /// while it loads in the background (the channel plays silence until a later compile
    /// gets it).
    fn sample(&mut self, path: &Path) -> Result<Option<SampleBuffer>, Self::Error>;

    /// The sound of a new audio clip of the file at `path`: decoded into memory (shared by
    /// every clip of the file), a source of its own (a stream from disk), or nothing yet while
    /// the file loads. A file that cannot be read is a silent memory sound, as for samples. A
    /// stretched clip (`hint.stretch`) is given the stretched file, never the file itself.
    fn clip(&mut self, path: &Path, hint: ClipHint<'_>) -> Result<ClipSound, Self::Error>;

    /// The instrument set an instrument channel plays, given its .sfz file's path as the
    /// project writes it, every zone's sound decoded; `None` while they load in the background
    /// (the channel plays silence until a later compile gets it). By default an empty set: a
    /// source of sound files alone has no sets, and its instrument channels stay silent.
    fn instrument(&mut self, path: &Path) -> Result<Option<Instrument>, Self::Error> {
        let _ = path;
        Ok(Some(Instrument::default()))
    }

    /// The sound of a channel's file played through `edits` (never empty), given the file's
    /// path as the project writes it; `None` while it loads. A sound given
    /// [`for_now`](EditedSound::for_now) is not the edited sound yet but one to play while it
    /// is made (the sound the channel had): the compiler plays it in this plan alone and asks
    /// again at the next compile. By default the file as [`sample`](Self::sample) gives it,
    /// edited here ([`edits::apply`]).
    fn edited_sample(
        &mut self,
        path: &Path,
        edits: &SoundEdits,
    ) -> Result<Option<EditedSound<SampleBuffer>>, Self::Error> {
        Ok(self
            .sample(path)?
            .map(|sample| EditedSound::ready(edits::apply(&sample, edits))))
    }

    /// The sound of a new audio clip of the file at `path` played through `edits` (never
    /// empty), as [`clip`](Self::clip) gives one of the file itself; a stretched clip stretches
    /// the edited sound. A sound for now as for [`edited_sample`](Self::edited_sample). By
    /// default the file as [`sample`](Self::sample) gives it, edited here; a stretched clip
    /// plays silence, as with [`Compiler::compile`] (stretching is the media layer's).
    fn edited_clip(
        &mut self,
        path: &Path,
        edits: &SoundEdits,
        hint: ClipHint<'_>,
    ) -> Result<EditedSound<ClipSound>, Self::Error> {
        if hint.stretch.is_some() {
            return Ok(EditedSound::ready(ClipSound::Memory(SampleBuffer::from(
                Vec::new(),
            ))));
        }
        let sound = match self.sample(path)? {
            Some(sample) => ClipSound::Memory(edits::apply(&sample, edits)),
            None => ClipSound::Loading,
        };
        Ok(EditedSound::ready(sound))
    }

    /// Told, once a compile has asked for every sound it needs, the project it compiles: what
    /// no channel or clip of `project` plays any more may be let go. Nothing by default.
    fn forget_unused(&mut self, _project: &Project) {}
}

/// Where a new audio clip will first read its file, so a stream can fill from there, and how
/// its file is stretched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipHint<'w> {
    /// The clip's `frame_offset`.
    pub first_frame: u64,
    /// The frame the loop start plays, when the loop starts inside the clip.
    pub loop_frame: Option<u64>,
    /// How the clip stretches its file; both frames above count the stretched file's.
    pub stretch: Option<ClipStretch>,
    /// The stretch's warp markers (none: one ratio for the whole file).
    pub warp: &'w [WarpMarker],
}

/// What [`Sounds::edited_sample`] and [`Sounds::edited_clip`] give: the edited sound, or one to
/// play for now while it is made.
pub struct EditedSound<T> {
    pub sound: T,
    /// Not the edited sound yet: played in one plan, never kept, asked for again.
    pub for_now: bool,
}

impl<T> EditedSound<T> {
    /// The edited sound itself.
    pub fn ready(sound: T) -> Self {
        Self {
            sound,
            for_now: false,
        }
    }

    /// A sound to play while the edited one is made.
    pub fn for_now(sound: T) -> Self {
        Self {
            sound,
            for_now: true,
        }
    }
}

/// What [`Sounds::clip`] gives.
pub enum ClipSound {
    Memory(SampleBuffer),
    Stream(Box<dyn ClipSource>),
    /// Still loading: the clip plays silence until a later compile gets its sound.
    Loading,
    /// Not the clip's sound yet but one to play while it is made (a stretch of the same file
    /// at the same length through the markers it had): played in this plan alone, as an
    /// edited sound [`for_now`](EditedSound::for_now) is, and asked for again.
    ForNow(Box<ClipSound>),
}

/// [`Sounds`] from one function that decodes a file into memory, for every sampler and clip.
struct DecodeFn<F>(F);

impl<F, E> Sounds for DecodeFn<F>
where
    F: FnMut(&Path) -> Result<SampleBuffer, E>,
{
    type Error = E;

    fn sample(&mut self, path: &Path) -> Result<Option<SampleBuffer>, E> {
        (self.0)(path).map(Some)
    }

    /// Why a stretched clip plays silence here: stretching is the media layer's, and a
    /// function that decodes files knows nothing of it.
    fn clip(&mut self, path: &Path, hint: ClipHint<'_>) -> Result<ClipSound, E> {
        if hint.stretch.is_some() {
            return Ok(ClipSound::Memory(SampleBuffer::from(Vec::new())));
        }
        (self.0)(path).map(ClipSound::Memory)
    }
}

/// Builds play plans, remembering what it built so the next compile can reuse it: each
/// pattern's event list, each decoded sample file, every processor the player runs (the
/// effects' and the plugin channels') and every audio clip's source. Lives on the UI side, next
/// to the project.
pub struct Compiler {
    /// Compiled events of each pattern, as of the last time an edit touched it.
    patterns: BTreeMap<PatternId, Arc<[NoteEvent]>>,
    /// Decoded sample files by path and the edits they play through (none for the file as it
    /// is), so each file is decoded (and each list applied) once however many channels and
    /// clips play it.
    samples: BTreeMap<SoundKey, SampleBuffer>,
    /// Instrument sets by their .sfz file's path, so each set loads once however many channels
    /// play it, and every plan shares its zones (a sounding voice goes on across plans).
    instruments: BTreeMap<PathBuf, Instrument>,
    /// Samplers' slices as zones ([`Instrument::slices`]), by what they are made of, so a plan
    /// that changes none of it shares them and a slice sounding goes on across it; a moved
    /// slice marker makes them anew. Why apart from `samples`: a list's markers are outside its
    /// key (two lists of the same ops are one sound), but they are the slices' edges.
    slices: BTreeMap<SlicesKey, Instrument>,
    /// How many times slices were made into zones: what a test tells a rebuild by.
    slices_made: u64,
    /// Where new processors come from: native factories and plugin hosts.
    registry: Registry,
    /// Every processor the player runs or is about to, by who it plays for.
    running: BTreeMap<ProcessorOwner, Running>,
    /// Effect slots no processor holds, lowest first.
    free: BTreeSet<ProcessorSlot>,
    /// Plugin-channel slots no processor holds, lowest first.
    free_channels: BTreeSet<ProcessorSlot>,
    /// What creating plugins had to say since this was last taken.
    notices: Vec<String>,
    /// The `ProcessorOwner`s whose processors the next compile creates again.
    restart: BTreeSet<ProcessorOwner>,
    /// The source each audio clip reads from, with the file it is of.
    sources: BTreeMap<ClipId, InstalledSource>,
    /// Source slots no source holds, lowest first.
    free_sources: BTreeSet<SourceSlot>,
    /// Each automation's points, as of the last time an edit touched it.
    automation_points: BTreeMap<AutomationId, Arc<[AutomationPoint]>>,
    /// The channel live notes play, the next plan on.
    live_channel: Option<ChannelId>,
    /// The sample rate the running processors were made at; `None` before the first compile.
    rate: Option<u32>,
}

/// A processor as the player has it: its slot, the processor it is, and the values it was last
/// given (a native effect's; plugins hold their own).
#[derive(Debug)]
struct Running {
    slot: ProcessorSlot,
    processor: String,
    values: Vec<f32>,
    /// It stands in for a plugin that could not be created (missing, or it failed).
    stand_in: bool,
    /// Its effect was on at the last compile (a plugin channel always is; a processor made
    /// since starts clear, so it counts as on): one that was off is cleared when switched on.
    on: bool,
}

/// A sound file as a channel plays it: its path as the project writes it, and its edits.
type SoundKey = (PathBuf, SoundEdits);

/// A sampler's slices as zones are made of: its sound (path and ops), the first frame of each
/// slice, the mode and the project's rate (which sets the fade out's length).
type SlicesKey = (PathBuf, SoundEdits, Vec<u64>, SliceMode, u32);

/// An audio clip's source as the player has it: of which file, through which edits, stretched
/// how (its warp markers too), and whether it is only for now (the edited sound still being
/// made). A clip whose file, edits, stretch or markers change gets a new source, and one for now
/// is asked for again.
#[derive(Debug)]
struct InstalledSource {
    slot: SourceSlot,
    path: PathBuf,
    edits: SoundEdits,
    stretch: Option<ClipStretch>,
    warp: Vec<WarpMarker>,
    for_now: bool,
    /// The frames the source holds: where a clip's end stops cutting into its sound.
    frames: u64,
}

/// A new audio clip source waiting for its slot: made before anything else changes, so a
/// refused compile has changed nothing.
struct NewSource {
    clip: ClipId,
    path: PathBuf,
    edits: SoundEdits,
    stretch: Option<ClipStretch>,
    warp: Vec<WarpMarker>,
    for_now: bool,
    source: Option<Box<dyn ClipSource>>,
}

/// What an automation sets, resolved: the control target, how often it is worked out, the
/// range its normalized values span and the value the project holds.
struct Resolved {
    target: ParamTarget,
    rate: Rate,
    lo: f64,
    hi: f64,
    stored: f32,
}

impl std::fmt::Debug for Compiler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compiler")
            .field("patterns", &self.patterns.len())
            .field("samples", &self.samples.len())
            .field("instruments", &self.instruments.len())
            .field("registry", &self.registry)
            .field("running", &self.running)
            .field("sources", &self.sources)
            .finish_non_exhaustive()
    }
}

impl Default for Compiler {
    fn default() -> Self {
        Self::with_registry(Registry::native())
    }
}

impl Compiler {
    /// A compiler that creates effects from the native registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// A compiler that creates processors from `registry`.
    pub fn with_registry(registry: Registry) -> Self {
        // TABLE_SLOTS is 6010, so every slot index fits in a u16.
        let slots = |range: std::ops::Range<usize>| {
            range
                .filter_map(|slot| u16::try_from(slot).ok())
                .map(ProcessorSlot)
                .collect()
        };
        Self {
            patterns: BTreeMap::new(),
            samples: BTreeMap::new(),
            instruments: BTreeMap::new(),
            slices: BTreeMap::new(),
            slices_made: 0,
            registry,
            running: BTreeMap::new(),
            free: slots(0..PROCESSOR_SLOTS),
            free_channels: slots(PROCESSOR_SLOTS..TABLE_SLOTS),
            notices: Vec::new(),
            restart: BTreeSet::new(),
            sources: BTreeMap::new(),
            // MAX_AUDIO_CLIPS is 4096, so every source slot fits in a u16.
            free_sources: (0..MAX_AUDIO_CLIPS)
                .filter_map(|slot| u16::try_from(slot).ok())
                .map(SourceSlot)
                .collect(),
            automation_points: BTreeMap::new(),
            live_channel: None,
            rate: None,
        }
    }

    /// Live notes play `channel` (the one selected in the rack) from the next compile on; a
    /// channel the project does not have plays none.
    pub fn set_live_channel(&mut self, channel: Option<ChannelId>) {
        self.live_channel = channel;
    }

    /// Where this compiler's processors come from, for reading their parameters and reaching
    /// their plugin hosts.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// What creating plugins had to say since this was last called: one line per plugin that
    /// is missing ("Missing plugin: <name> (<id>)") or failed ("Plugin failed: <name>:
    /// <reason>").
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// Gives back slots whose processors the player has let go of: the `remove` list of every
    /// update that has come back from it (see [`crate::realtime::RealtimeLink::take_freed_slots`]).
    pub fn release(&mut self, slots: impl IntoIterator<Item = ProcessorSlot>) {
        for slot in slots {
            if slot.index() < PROCESSOR_SLOTS {
                self.free.insert(slot);
            } else {
                self.free_channels.insert(slot);
            }
        }
    }

    /// Gives back source slots the player has let go of (see
    /// [`crate::realtime::RealtimeLink::take_freed_sources`]).
    pub fn release_sources(&mut self, slots: impl IntoIterator<Item = SourceSlot>) {
        self.free_sources.extend(slots);
    }

    /// Forgets `owner`'s running processor, so the next compile creates it again (from the
    /// state the document holds then) and drops the old one. A plugin that asks to be restarted
    /// goes through here.
    pub fn recreate(&mut self, owner: ProcessorOwner) {
        self.restart.insert(owner);
    }

    /// Forgets the instrument set the project names `path`, so the next compile asks its sounds
    /// for it again: for a set to be read anew (the folders it may read from changed). Until
    /// the new one is in, its channels play silence, as a set still loading does.
    pub fn forget_instrument(&mut self, path: &Path) {
        self.instruments.remove(path);
    }

    /// How many times a compile has made a sampler's slices into zones: once per slice table
    /// (sound, slice edges, mode, rate) new to it, never for a plan that changes none of those.
    pub fn slices_made(&self) -> u64 {
        self.slices_made
    }

    /// Has the next compile try again every plugin that could not be created (missing, or it
    /// failed), as after a plugin scan that may have found it. Returns whether there was one.
    pub fn recreate_stand_ins(&mut self) -> bool {
        let stand_ins: Vec<ProcessorOwner> = self
            .running
            .iter()
            .filter(|(_, running)| running.stand_in)
            .map(|(&owner, _)| owner)
            .collect();
        self.restart.extend(stand_ins.iter().copied());
        !stand_ins.is_empty()
    }

    /// Compiles `project` into an update that plays `mode`, decoding every sound file into
    /// memory with `load` (given its path as written in the project). See
    /// [`compile_with`](Self::compile_with).
    pub fn compile<E>(
        &mut self,
        project: &Project,
        touched: &Touched,
        mode: PlayMode,
        load: impl FnMut(&Path) -> Result<SampleBuffer, E>,
    ) -> Result<PlanUpdate, CompileError<E>> {
        self.compile_with(project, touched, mode, &mut DecodeFn(load))
    }

    /// Compiles `project` into an update that plays `mode`.
    ///
    /// Patterns in `touched.patterns`, and patterns this compiler has not compiled before, get
    /// a new event list; every other pattern shares the previous plan's list (the same `Arc`).
    /// Channel, mixer and tempo edits never recompile a pattern: events are in ticks, they name
    /// their channel by ID, and gains and routing live in the plan's small tables. Automations
    /// share their point lists the same way, by `touched.automation`.
    ///
    /// Effects and plugin channels new to this compiler get a processor, created here on the
    /// caller's thread; those gone from the project lose theirs; effects in `touched.effects`
    /// send the values that changed, and plugins in `touched.processors` take the state the
    /// document now holds. Audio clips new to this compiler, or whose file changed, get a
    /// source from `sounds`; those gone lose theirs.
    ///
    /// `sounds` runs here, on the caller's thread, only for files and clips this compiler has
    /// no sound for yet; then it is told the project, to let go of what nothing plays any more
    /// ([`Sounds::forget_unused`]). If it fails, its error is returned and nothing the next compile
    /// depends on has changed; a mixer error leaves the processors and sources as they were too.
    ///
    /// Expects a project that passed [`Project::validate`].
    pub fn compile_with<S: Sounds>(
        &mut self,
        project: &Project,
        touched: &Touched,
        mode: PlayMode,
        sounds: &mut S,
    ) -> Result<PlanUpdate, CompileError<S::Error>> {
        // Sounds first, so a failed load returns before anything else changes.
        let voiced = voiced_files(project);
        // Edited sounds still being made: what their channels play in this plan alone.
        let mut for_now: BTreeMap<SoundKey, SampleBuffer> = BTreeMap::new();
        for &(path, edits) in &voiced {
            let key = (path.to_path_buf(), edits.clone());
            if self.samples.contains_key(&key) {
                continue;
            }
            if edits.is_empty() {
                if let Some(sample) = sounds.sample(path).map_err(CompileError::Load)? {
                    self.samples.insert(key, sample);
                }
            } else if let Some(edited) = sounds
                .edited_sample(path, edits)
                .map_err(CompileError::Load)?
            {
                if edited.for_now {
                    for_now.insert(key, edited.sound);
                } else {
                    self.samples.insert(key, edited.sound);
                }
            }
        }
        let new_sources = self.new_sources(project, sounds)?;
        let sets: BTreeSet<&Path> = project
            .channels
            .values()
            .filter(|channel| channel.kind == ChannelKind::Instrument)
            .map(|channel| channel.instrument.as_path())
            .collect();
        for path in &sets {
            if !self.instruments.contains_key(*path) {
                if let Some(instrument) = sounds.instrument(path).map_err(CompileError::Load)? {
                    self.instruments.insert(path.to_path_buf(), instrument);
                }
            }
        }
        self.instruments
            .retain(|path, _| sets.contains(&path.as_path()));
        sounds.forget_unused(project);
        let in_use: BTreeSet<(&Path, &SoundEdits)> = project
            .channels
            .values()
            .filter(|channel| channel.plays_a_file())
            .map(|channel| (channel.sample.as_path(), &channel.edits))
            .collect();
        self.samples
            .retain(|(path, edits), _| in_use.contains(&(path.as_path(), edits)));
        let keyed = self.keyed_slices(project, &for_now);
        let order = project.mixer.schedule().map_err(MixerError::RoutingCycle)?;
        let mut delta = self.update_processors(project, touched)?;
        self.update_sources(project, new_sources, &mut delta);
        let mut channels: Vec<ChannelPlan> = project
            .channels
            .iter()
            .map(|(&id, channel)| {
                let shape = Shape::compile(&channel.sound, channel.kind, project.sample_rate);
                let sound = match channel.kind {
                    // A set still loading plays silence until the compile after it is in.
                    ChannelKind::Instrument => ChannelSound::Instrument(
                        InstrumentSound::new(
                            self.instruments
                                .get(&channel.instrument)
                                .cloned()
                                .unwrap_or_default(),
                        )
                        .with_shape(shape),
                    ),
                    // Its frames come from the player's input feed for the channel.
                    ChannelKind::Input => ChannelSound::Input,
                    // A sampler playing its slices from keys plays them as a set's zones; a
                    // sound still loading plays silence, as a set's does.
                    ChannelKind::Sampler if channel.sound.slices.is_on() => {
                        ChannelSound::Instrument(
                            InstrumentSound::new(keyed.get(&id).cloned().unwrap_or_default())
                                .with_shape(shape),
                        )
                    }
                    ChannelKind::Sampler
                    | ChannelKind::Audio
                    | ChannelKind::Plugin
                    | ChannelKind::Synth => {
                        let sound = self.file_or_plugin_sound(id, channel, &voiced, &for_now);
                        match (sound, shape) {
                            (ChannelSound::Sampler(sample), Some(shape)) => {
                                ChannelSound::Shaped(ShapedSample { sample, shape })
                            }
                            (sound, _) => sound,
                        }
                    }
                };
                // Muted is gain 0, so muting needs no pattern recompile either. Playing nothing
                // of the document (a latency measurement) plays no input channel either: down a
                // cable looped from the output into the input, one would feed itself back. Its
                // device's recording is filled by the device callback, not by the plan. Playing
                // one channel alone plays no other input channel: an input sounds without notes,
                // so leaving its notes out would not silence it.
                let input_left_out = channel.kind == ChannelKind::Input
                    && match mode {
                        PlayMode::Nothing => true,
                        PlayMode::Channel { channel: alone, .. } => alone != id,
                        PlayMode::Pattern(_) | PlayMode::Song => false,
                    };
                let muted = channel.mute || input_left_out;
                let gain = if muted { 0.0 } else { channel.volume };
                ChannelPlan {
                    id,
                    sound,
                    gain,
                    volume: channel.volume,
                    muted,
                    plays_live: channel.plays_notes(),
                    bus: channel.insert,
                    pan_gains: channel_pan_gains(channel.pan),
                    pan: channel.pan,
                    volume_automation: None,
                    pan_automation: None,
                    midi_out: channel
                        .midi_out
                        .as_ref()
                        .map(|midi_out| MidiOutPlan::new(midi_out, project.sample_rate)),
                    bend_range: channel.sound.bend_range,
                    wheel_filter: channel
                        .sound
                        .filter
                        .then_some([channel.sound.cutoff, channel.sound.resonance]),
                    cut_itself: channel.sound.cut_itself,
                }
            })
            .collect();

        self.patterns
            .retain(|id, _| project.patterns.contains_key(id) && !touched.patterns.contains(id));
        let patterns: Vec<PatternPlan> = project
            .patterns
            .iter()
            .map(|(&id, pattern)| {
                let events = self
                    .patterns
                    .entry(id)
                    .or_insert_with(|| compile_pattern(project, id, pattern));
                PatternPlan {
                    id,
                    length: project.pattern_ticks(id),
                    events: Arc::clone(events),
                }
            })
            .collect();
        let playing = match mode {
            PlayMode::Pattern(id) => patterns
                .iter()
                .position(|pattern| pattern.id == id)
                .map_or(Playing::Nothing, Playing::Pattern),
            // The plan holds the channel's notes of the pattern alone, so every other channel
            // starts nothing while its sound, the mixer and the routing stay as they are: no
            // mute or solo is touched (the piano roll's player).
            PlayMode::Channel {
                pattern,
                channel,
                once,
            } => patterns.iter().find(|played| played.id == pattern).map_or(
                Playing::Nothing,
                |played| Playing::Channel {
                    notes: channel_alone(played, channel),
                    channel,
                    once,
                },
            ),
            PlayMode::Song => Playing::Song,
            PlayMode::Nothing => Playing::Nothing,
        };
        let song = compile_song(project, &patterns, &self.sources);
        let mut mixer = self.compile_mixer(project, &order);
        let automation = self.compile_automation(project, touched);
        attach_automation(&automation, &mut channels, &mut mixer);
        let automation_edges = automation_edges(&automation);
        let control_rate = automation.iter().any(|automation| {
            automation.rate == Rate::Control
                && automation.target.is_some()
                && !automation.windows.is_empty()
        });
        // A pattern played alone is counted in its own bars; the song in the song's.
        let meter = match mode {
            PlayMode::Pattern(pattern) | PlayMode::Channel { pattern, .. } => {
                MeterMap::single(project.pattern_signature(pattern), project.ppq)
            }
            PlayMode::Song | PlayMode::Nothing => project.meter_map(),
        };
        let plan = PlayPlan {
            sample_rate: project.sample_rate,
            ppq: project.ppq,
            meter,
            channels,
            patterns,
            playing,
            song,
            mixer,
            automation,
            automation_edges,
            control_rate,
            live_channel: self
                .live_channel
                .filter(|id| project.channels.contains_key(id)),
        };
        Ok(PlanUpdate {
            plan: Box::new(plan),
            delta,
        })
    }

    /// The zones of every sampler that plays its slices from keys, by channel, made of its
    /// decoded (edited) sound and its slice markers ([`SoundEdits::slice_markers`]) inside it:
    /// kept by what they are made of, so a compile that changes none of that gives the same
    /// zones (a sounding slice goes on), made anew when a marker, an op, the mode or the rate
    /// changes; those of a sound for now are made for this plan alone. Slice tables no channel
    /// plays are let go.
    fn keyed_slices(
        &mut self,
        project: &Project,
        for_now: &BTreeMap<SoundKey, SampleBuffer>,
    ) -> BTreeMap<ChannelId, Instrument> {
        let fade = declick_frames(project.sample_rate);
        let mut keyed = BTreeMap::new();
        let mut used = BTreeSet::new();
        for (&id, channel) in &project.channels {
            if channel.kind != ChannelKind::Sampler || !channel.sound.slices.is_on() {
                continue;
            }
            let sound_key = (channel.sample.clone(), channel.edits.clone());
            let (sound, kept) = match self.samples.get(&sound_key) {
                Some(sound) => (sound, true),
                None => match for_now.get(&sound_key) {
                    Some(sound) => (sound, false),
                    None => continue,
                },
            };
            let frames = sound.frames();
            let starts = crate::edit::slices::slice_starts(&channel.edits.slice_markers(), frames);
            let to_end = channel.sound.slices == SliceMode::ToEnd;
            let key = (
                channel.sample.clone(),
                channel.edits.clone(),
                starts,
                channel.sound.slices,
                project.sample_rate,
            );
            let zones = match self.slices.get(&key) {
                Some(zones) => zones.clone(),
                None => {
                    self.slices_made += 1;
                    let zones = Instrument::slices(sound, &key.2, to_end, fade);
                    if kept {
                        self.slices.insert(key.clone(), zones.clone());
                    }
                    zones
                }
            };
            if kept {
                used.insert(key);
            }
            keyed.insert(id, zones);
        }
        self.slices.retain(|key, _| used.contains(key));
        keyed
    }

    /// The sound of `channel` (`id`), a sampler, an audio, a plugin or a synth channel: its
    /// decoded file through its edits (the one for now while the edited sound is made), its
    /// plugin's or synth's slot, or (for an audio channel without notes) its clips alone.
    fn file_or_plugin_sound(
        &self,
        id: ChannelId,
        channel: &crate::project::Channel,
        voiced: &BTreeSet<(&Path, &SoundEdits)>,
        for_now: &BTreeMap<SoundKey, SampleBuffer>,
    ) -> ChannelSound {
        let kind = channel.kind;
        let decoded = || {
            let key = (channel.sample.clone(), channel.edits.clone());
            self.samples
                .get(&key)
                .or_else(|| for_now.get(&key))
                .cloned()
        };
        let voiced = voiced.contains(&(channel.sample.as_path(), &channel.edits));
        match kind {
            ChannelKind::Sampler => decoded(),
            ChannelKind::Audio if voiced => decoded(),
            ChannelKind::Audio
            | ChannelKind::Plugin
            | ChannelKind::Instrument
            | ChannelKind::Input
            | ChannelKind::Synth => None,
        }
        .map(ChannelSound::Sampler)
        .or_else(|| {
            let running = self.running.get(&ProcessorOwner::Channel(id))?;
            Some(ChannelSound::Plugin(running.slot))
        })
        .unwrap_or(match kind {
            ChannelKind::Audio => ChannelSound::Clips,
            // A sample still loading plays silence until the compile after it is in. (A plugin
            // or a synth channel without a slot cannot get here: the compile was refused.)
            ChannelKind::Sampler
            | ChannelKind::Plugin
            | ChannelKind::Instrument
            | ChannelKind::Input
            | ChannelKind::Synth => ChannelSound::Sampler(SampleBuffer::from(Vec::new())),
        })
    }

    /// A sound for every audio clip that has none yet, or whose channel's file or edits changed,
    /// or that plays one for now: the decoded (edited) file when this compiler holds it, else
    /// what `sounds` gives. A clip playing one for now that is given one for now again keeps the
    /// one it has. Nothing is installed here, so a compile refused later has changed nothing.
    fn new_sources<S: Sounds>(
        &mut self,
        project: &Project,
        sounds: &mut S,
    ) -> Result<Vec<NewSource>, CompileError<S::Error>> {
        let mut new = Vec::new();
        for (&id, clip) in &project.playlist.clips {
            let ClipItem::Audio {
                channel, stretch, ..
            } = clip.item
            else {
                continue;
            };
            let Some(channel) = project.channels.get(&channel) else {
                continue;
            };
            let (path, edits) = (&channel.sample, &channel.edits);
            let warp = project.playlist.warp(id);
            let installed = self.sources.get(&id).filter(|installed| {
                installed.path == *path
                    && installed.edits == *edits
                    && installed.stretch == stretch
                    && installed.warp == warp
            });
            if installed.is_some_and(|installed| !installed.for_now) {
                continue;
            }
            let key = (path.clone(), edits.clone());
            // A stretched clip's sound is its own: the decoded file is not what it plays, and
            // what it plays is not the file the samples cache keeps.
            let shared = self.samples.get(&key).filter(|_| stretch.is_none());
            let (sound, for_now) = match shared {
                Some(buffer) => (ClipSound::Memory(buffer.clone()), false),
                None if edits.is_empty() => (
                    sounds
                        .clip(path, clip_hint(project, id, clip))
                        .map_err(CompileError::Load)?,
                    false,
                ),
                None => {
                    let edited = sounds
                        .edited_clip(path, edits, clip_hint(project, id, clip))
                        .map_err(CompileError::Load)?;
                    (edited.sound, edited.for_now)
                }
            };
            let (sound, for_now) = match sound {
                ClipSound::ForNow(sound) => (*sound, true),
                sound => (sound, for_now),
            };
            // Still for now: the one the clip plays stays until the edited sound is in.
            if for_now && installed.is_some() {
                continue;
            }
            let source: Option<Box<dyn ClipSource>> = match sound {
                ClipSound::Memory(buffer) => {
                    if stretch.is_none() && !for_now {
                        self.samples.insert(key, buffer.clone());
                    }
                    Some(Box::new(MemorySource::new(buffer)))
                }
                ClipSound::Stream(source) => Some(source),
                ClipSound::Loading | ClipSound::ForNow(_) => None,
            };
            new.push(NewSource {
                clip: id,
                path: path.clone(),
                edits: edits.clone(),
                stretch,
                warp: warp.to_vec(),
                for_now,
                source,
            });
        }
        Ok(new)
    }

    /// Brings the clip sources in line with the project: sources of clips that are gone, or
    /// being replaced, leave; `new` ones take free slots. A clip with no sound yet (loading),
    /// or none left over when every slot waits to come back, plays silence until a later
    /// compile gives it one.
    fn update_sources(&mut self, project: &Project, new: Vec<NewSource>, delta: &mut RuntimeDelta) {
        let replaced: BTreeSet<ClipId> = new.iter().map(|source| source.clip).collect();
        let gone: Vec<ClipId> = self
            .sources
            .keys()
            .copied()
            .filter(|id| {
                replaced.contains(id)
                    || project
                        .playlist
                        .clips
                        .get(id)
                        .is_none_or(|clip| clip.audio_channel().is_none())
            })
            .collect();
        for id in gone {
            if let Some(installed) = self.sources.remove(&id) {
                delta.remove_sources.push(installed.slot);
            }
        }
        for NewSource {
            clip,
            path,
            edits,
            stretch,
            warp,
            for_now,
            source,
        } in new
        {
            let Some(source) = source else {
                continue;
            };
            // Slots of sources leaving now are not free until the player has let them go.
            let Some(slot) = self.free_sources.pop_first() else {
                continue;
            };
            let frames = source.frames();
            delta.install_sources.push((slot, source));
            let installed = InstalledSource {
                slot,
                path,
                edits,
                stretch,
                warp,
                for_now,
                frames,
            };
            self.sources.insert(clip, installed);
        }
        delta.removed_sources =
            Vec::with_capacity(delta.remove_sources.len() + delta.install_sources.len());
    }
    /// Brings `running` in line with the project's effects and plugin channels and says what
    /// the player must change. The slots are checked before anything changes, so a refusal
    /// leaves everything as it was.
    fn update_processors(
        &mut self,
        project: &Project,
        touched: &Touched,
    ) -> Result<RuntimeDelta, MixerError> {
        // Every processor was made for the rate it runs at (its lines and coefficients are sized
        // and set from it), so a project at another rate gets every one made again. Why here:
        // no edit changes a project's rate, but a compiler handed a project at another rate
        // would leave its processors running at the old one.
        if self.rate.is_some_and(|rate| rate != project.sample_rate) {
            self.restart.extend(self.running.keys().copied());
        }
        self.rate = Some(project.sample_rate);
        let effects = project
            .mixer
            .inserts
            .iter()
            .flat_map(|insert| &insert.effects)
            .map(|effect| (ProcessorOwner::Effect(effect.id), &effect.processor));
        let instruments = project.channels.iter().filter_map(|(&id, channel)| {
            let processor = channel.processor.as_ref()?;
            Some((ProcessorOwner::Channel(id), processor))
        });
        let wanted: BTreeMap<ProcessorOwner, &ProcessorRef> = effects.chain(instruments).collect();
        // A processor that is now another one (only a reloaded document can do that) gets a new
        // one, like one that is gone and one that is new; so does one asked to restart.
        let gone: Vec<ProcessorOwner> = self
            .running
            .iter()
            .filter(|(owner, running)| {
                self.restart.contains(owner)
                    || wanted
                        .get(owner)
                        .is_none_or(|reference| reference.id != running.processor)
            })
            .map(|(&owner, _)| owner)
            .collect();
        let new: Vec<(ProcessorOwner, &ProcessorRef)> = wanted
            .iter()
            .filter(|(owner, _)| !self.running.contains_key(owner) || gone.contains(owner))
            .map(|(&owner, &reference)| (owner, reference))
            .collect();
        // Slots of processors leaving now are not free until the player has let them go.
        let new_channels = new
            .iter()
            .filter(|(owner, _)| matches!(owner, ProcessorOwner::Channel(_)))
            .count();
        if new.len() - new_channels > self.free.len() {
            return Err(MixerError::SlotsFull);
        }
        if new_channels > self.free_channels.len() {
            return Err(MixerError::PluginChannelsFull);
        }
        self.restart.clear();
        let mut delta = RuntimeDelta::default();
        for owner in gone {
            if let Some(running) = self.running.remove(&owner) {
                if let Some(host) = self.registry.host(&running.processor) {
                    host.release(owner);
                }
                delta.remove.push(running.slot);
            }
        }
        let sample_rate = project.sample_rate;
        for (owner, reference) in new {
            let free = match owner {
                ProcessorOwner::Effect(_) => &mut self.free,
                ProcessorOwner::Channel(_) => &mut self.free_channels,
            };
            let Some(slot) = free.pop_first() else {
                return Err(MixerError::SlotsFull);
            };
            let (processor, values, stand_in) = self.create(owner, reference, sample_rate);
            delta.install.push((slot, processor));
            let processor = reference.id.clone();
            self.running.insert(
                owner,
                Running {
                    slot,
                    processor,
                    values,
                    stand_in,
                    on: true,
                },
            );
        }
        // An effect switched back on starts clear: while it was off it was passed by holding
        // what it had (a delay's echoes, a reverb's tail), which would sound again.
        for effect in project
            .mixer
            .inserts
            .iter()
            .flat_map(|insert| &insert.effects)
        {
            if let Some(running) = self.running.get_mut(&ProcessorOwner::Effect(effect.id)) {
                if effect.on && !running.on {
                    delta.reset.push(running.slot);
                }
                running.on = effect.on;
            }
        }
        let installed: BTreeSet<ProcessorSlot> =
            delta.install.iter().map(|&(slot, _)| slot).collect();
        // The native processors whose values may have changed: the effects an edit touched, and
        // the synths of the channels one touched (a slider, a preset, an undo).
        let effects = touched.effects.iter().map(|&id| ProcessorOwner::Effect(id));
        let synths = touched
            .channels
            .iter()
            .map(|&id| ProcessorOwner::Channel(id));
        for owner in effects.chain(synths) {
            let (Some(running), Some(reference)) =
                (self.running.get_mut(&owner), wanted.get(&owner))
            else {
                continue;
            };
            if installed.contains(&running.slot) {
                continue;
            }
            let Some(factory) = native_for(&self.registry, owner, &reference.id) else {
                continue;
            };
            let values = param_values(factory.params(), &reference.params);
            for (index, (&now, &before)) in values.iter().zip(&running.values).enumerate() {
                if now != before {
                    delta.params.push((running.slot, index, now));
                }
            }
            running.values = values;
        }
        for owner in &touched.processors {
            let (Some(running), Some(reference)) = (self.running.get(owner), wanted.get(owner))
            else {
                continue;
            };
            // A processor created just now already started from the document's state.
            if installed.contains(&running.slot) {
                continue;
            }
            if let Some(host) = self.registry.host(&reference.id) {
                host.sync_state(*owner, reference);
            }
        }
        delta.removed = Vec::with_capacity(delta.remove.len() + delta.install.len());
        Ok(delta)
    }

    /// A processor for `reference`, playing for `owner`, at `sample_rate`, the values it
    /// starts with, and whether it stands in for a plugin: a native effect from the registry
    /// for a slot, a native instrument for a channel, a plugin from its format's host, or one
    /// that changes nothing in place of a processor this build cannot give (an effect passes
    /// its insert through, an instrument stays silent). A plugin that is missing or fails is
    /// noted for [`take_notices`](Self::take_notices); its reference is kept as it is.
    fn create(
        &mut self,
        owner: ProcessorOwner,
        reference: &ProcessorRef,
        sample_rate: u32,
    ) -> (Box<dyn Processor>, Vec<f32>, bool) {
        if let Some(factory) = native_for(&self.registry, owner, &reference.id) {
            let values = param_values(factory.params(), &reference.params);
            return (factory.create(sample_rate, &values), values, false);
        }
        // An instrument in an effect slot passes its insert through quietly, as an effect this
        // build does not know does.
        if let (ProcessorOwner::Effect(_), Some(_)) = (owner, self.registry.get(&reference.id)) {
            return (Box::new(PassThrough), Vec::new(), false);
        }
        let failure = match self.registry.host(&reference.id) {
            Some(host) => match host.create(owner, reference, sample_rate) {
                Ok(processor) => return (processor, Vec::new(), false),
                Err(error) => Some(error),
            },
            // A plugin id whose format this build does not host, or a channel that names a
            // native effect (or a native id this build does not have), is missing; an unknown
            // native effect passes its audio through quietly, as it always has.
            None if reference.format().is_some() || matches!(owner, ProcessorOwner::Channel(_)) => {
                Some(HostError::Missing)
            }
            None => None,
        };
        let stand_in = failure.is_some();
        if let Some(error) = failure {
            self.notices.push(plugin_notice(reference, &error));
        }
        (Box::new(PassThrough), Vec::new(), stand_in)
    }

    /// The mixer in `order`, each insert's gains settled at their values (the player ramps from
    /// the previous plan's), solo and mute folded into one audible flag.
    fn compile_mixer(&self, project: &Project, order: &[InsertId]) -> MixerPlan {
        let mixer = &project.mixer;
        let solo_audible = mixer.solo_audible();
        let order: Vec<InsertPlan> = order
            .iter()
            .filter_map(|&id| {
                let insert = mixer.get(id)?;
                let audible =
                    !insert.mute && solo_audible.get(usize::from(id.0)).copied().unwrap_or(true);
                Some(InsertPlan {
                    id,
                    fader: Ramp::settled(fader_gain(insert.fader)),
                    pan: Ramp::settled(insert.pan),
                    audible,
                    // An effect that is off is left out: its processor keeps running in its
                    // slot, settings and all, and the insert's sound passes it by.
                    effects: insert
                        .effects
                        .iter()
                        .filter(|effect| effect.on)
                        .filter_map(|effect| self.running.get(&ProcessorOwner::Effect(effect.id)))
                        .map(|running| running.slot)
                        .collect(),
                    sends: insert
                        .routes
                        .iter()
                        .map(|(&to, &amount)| SendPlan {
                            to,
                            amount: Ramp::settled(amount),
                            automation: None,
                        })
                        .collect(),
                    fader_automation: None,
                    pan_automation: None,
                })
            })
            .collect();
        let mut place = vec![0; mixer.inserts.len()];
        for (index, insert) in order.iter().enumerate() {
            if let Some(slot) = place.get_mut(usize::from(insert.id.0)) {
                *slot = index;
            }
        }
        MixerPlan {
            order,
            place,
            // `ProcessorOwner`s sort channels first, then effects by ID, so this list stays sorted
            // by ID.
            effects: self
                .running
                .iter()
                .filter_map(|(&owner, running)| match owner {
                    ProcessorOwner::Effect(id) => Some((id, running.slot)),
                    ProcessorOwner::Channel(_) => None,
                })
                .collect(),
        }
    }

    /// Every automation as playback needs it, by ID: its target resolved (inert when it is
    /// gone), its range and stored value, its clips' windows and its points (shared with the
    /// previous plan unless an edit touched them).
    fn compile_automation(&mut self, project: &Project, touched: &Touched) -> Vec<AutomationPlan> {
        let list = &project.automation.list;
        self.automation_points
            .retain(|id, _| list.contains_key(id) && !touched.automation.contains(id));
        let playlist = &project.playlist;
        list.iter()
            .map(|(&id, automation)| {
                let points = Arc::clone(
                    self.automation_points
                        .entry(id)
                        .or_insert_with(|| automation.points.as_slice().into()),
                );
                let mut windows: Vec<AutomationWindow> = playlist
                    .clips
                    .iter()
                    .filter(|(_, clip)| clip.automation() == Some(id) && project.clip_plays(clip))
                    .map(|(&clip_id, clip)| AutomationWindow {
                        start: clip.start,
                        end: clip.end(),
                        offset: clip.offset,
                        clip: clip_id,
                    })
                    .collect();
                windows.sort_by_key(|window| (window.start, window.clip));
                let mut by_end: Vec<u32> = (0..windows.len())
                    .filter_map(|index| u32::try_from(index).ok())
                    .collect();
                by_end.sort_by_key(|&index| {
                    let window = &windows[index as usize];
                    (window.end, window.start, window.clip)
                });
                let resolved = self.resolve(project, &automation.target);
                let (target, rate, lo, hi, stored) = match resolved {
                    Some(resolved) => (
                        Some(resolved.target),
                        resolved.rate,
                        resolved.lo,
                        resolved.hi,
                        resolved.stored,
                    ),
                    None => (None, Rate::Control, 0.0, 1.0, 0.0),
                };
                AutomationPlan {
                    id,
                    target,
                    rate,
                    lo,
                    hi,
                    stored,
                    windows,
                    by_end,
                    points,
                }
            })
            .collect()
    }

    /// What `target` sets now, or `None` when it is gone (its channel, insert, send or effect
    /// removed, or a parameter its processor does not have).
    fn resolve(&self, project: &Project, target: &AutomationTarget) -> Option<Resolved> {
        let audio = |target, lo, hi, stored| Resolved {
            target,
            rate: Rate::Audio,
            lo,
            hi,
            stored,
        };
        let mixer = &project.mixer;
        Some(match target {
            AutomationTarget::ChannelVolume(id) => audio(
                ParamTarget::ChannelVolume(*id),
                0.0,
                f64::from(MAX_VOLUME),
                project.channels.get(id)?.volume,
            ),
            AutomationTarget::ChannelPan(id) => audio(
                ParamTarget::ChannelPan(*id),
                -1.0,
                1.0,
                project.channels.get(id)?.pan,
            ),
            AutomationTarget::InsertFader(id) => audio(
                ParamTarget::InsertFader(*id),
                0.0,
                1.0,
                mixer.get(*id)?.fader,
            ),
            AutomationTarget::InsertPan(id) => {
                audio(ParamTarget::InsertPan(*id), -1.0, 1.0, mixer.get(*id)?.pan)
            }
            AutomationTarget::Send { from, to } => audio(
                ParamTarget::Send {
                    from: *from,
                    to: *to,
                },
                0.0,
                1.0,
                *mixer.get(*from)?.routes.get(to)?,
            ),
            AutomationTarget::EffectParam { effect, key } => {
                let (_, placed) = mixer.effect(*effect)?;
                let owner = ProcessorOwner::Effect(*effect);
                let factory = native_for(&self.registry, owner, &placed.processor.id)?;
                resolve_native(factory, &placed.processor, key, |param| {
                    ParamTarget::Effect {
                        effect: *effect,
                        param,
                    }
                })?
            }
            AutomationTarget::InstrumentParam { channel, key } => {
                let processor = project.channels.get(channel)?.processor.as_ref()?;
                let owner = ProcessorOwner::Channel(*channel);
                let factory = native_for(&self.registry, owner, &processor.id)?;
                resolve_native(factory, processor, key, |param| ParamTarget::Instrument {
                    channel: *channel,
                    param,
                })?
            }
            AutomationTarget::EffectPlugin { effect, param_id } => {
                let (_, placed) = mixer.effect(*effect)?;
                self.resolve_plugin(
                    ProcessorOwner::Effect(*effect),
                    &placed.processor,
                    *param_id,
                )?
            }
            AutomationTarget::ChannelParam { channel, param_id } => {
                let processor = project.channels.get(channel)?.processor.as_ref()?;
                self.resolve_plugin(ProcessorOwner::Channel(*channel), processor, *param_id)?
            }
        })
    }

    /// Parameter `id` of the plugin `owner` plays, by its host: its range and its value now.
    fn resolve_plugin(
        &self,
        owner: ProcessorOwner,
        reference: &ProcessorRef,
        id: u32,
    ) -> Option<Resolved> {
        let host = self.registry.host(&reference.id)?;
        let param = host
            .params(owner)
            .into_iter()
            .find(|param| param.id == id)?;
        let stored = host.value(owner, id).unwrap_or(param.default) as f32;
        Some(Resolved {
            target: ParamTarget::Plugin { owner, id },
            rate: Rate::Control,
            lo: param.min,
            hi: param.max,
            stored,
        })
    }
}

/// The native factory that makes `id` for `owner`: an effect's for a mixer slot, an
/// instrument's for a channel; `None` for a plugin, an id this build does not have, or one of
/// the other kind.
fn native_for<'a>(
    registry: &'a Registry,
    owner: ProcessorOwner,
    id: &str,
) -> Option<&'a dyn ProcessorFactory> {
    let factory = registry.get(id)?;
    let for_channel = matches!(owner, ProcessorOwner::Channel(_));
    (factory.is_instrument() == for_channel).then_some(factory)
}

/// Parameter `key` of the native processor `reference` names, which `factory` makes: the
/// target `target` gives for its index, its range, and its value now (Control rate).
fn resolve_native(
    factory: &dyn ProcessorFactory,
    reference: &ProcessorRef,
    key: &str,
    target: impl FnOnce(u16) -> ParamTarget,
) -> Option<Resolved> {
    let params = factory.params();
    let index = params.iter().position(|info| info.key == key)?;
    let info = params[index];
    Some(Resolved {
        target: target(u16::try_from(index).ok()?),
        rate: Rate::Control,
        lo: f64::from(info.min),
        hi: f64::from(info.max),
        stored: param_values(params, &reference.params)[index],
    })
}

/// What the user is told about a plugin that could not be created, or that failed.
pub fn plugin_notice(reference: &ProcessorRef, error: &HostError) -> String {
    let name = reference.display_name();
    match error {
        HostError::Missing => format!("Missing plugin: {name} ({})", reference.id),
        HostError::Failed(reason) => format!("Plugin failed: {name}: {reason}"),
    }
}

/// Runs in place of a processor this build cannot give: an effect's audio passes unchanged, and
/// an instrument's buffer stays the silence it is given, its notes swallowed. The saved
/// reference is kept as it is, so the project still round-trips.
struct PassThrough;

impl Processor for PassThrough {
    fn process(&mut self, _context: &ProcessContext<'_>, _buffer: &mut [[f32; 2]]) {}

    fn set_param(&mut self, _index: usize, _value: f32) {}

    fn reset(&mut self) {}
}

/// The playlist as a timeline of the clips that play, sorted by (start, clip ID): the pattern
/// clips, each naming its pattern's compiled events by index, so no clip copies an event list,
/// and the audio clips, each with the slot of its source.
///
/// Why it is rebuilt on every compile rather than cached like the pattern lists: it is a sort
/// of the clips (n log n), small beside decoding or compiling a pattern, and a cache would need
/// its own invalidation rules for clip, track and pattern-length changes.
fn compile_song(
    project: &Project,
    patterns: &[PatternPlan],
    sources: &BTreeMap<ClipId, InstalledSource>,
) -> SongPlan {
    let playlist = &project.playlist;
    let audible: Vec<(&ClipId, &Clip)> = playlist
        .clips
        .iter()
        .filter(|(_, clip)| project.clip_plays(clip))
        .collect();
    let mut clips: Vec<ClipPlan> = audible
        .iter()
        .filter_map(|(_, clip)| {
            let index = patterns
                .binary_search_by_key(&clip.pattern()?, |pattern| pattern.id)
                .ok()?;
            let length = patterns[index].length.0.max(1);
            Some(ClipPlan {
                start: clip.start,
                end: clip.end(),
                offset: Ticks(clip.offset.0.rem_euclid(length)),
                pattern: index,
            })
        })
        .collect();
    // The clips come in ID order and the sort is stable, so equal starts stay in ID order.
    clips.sort_by_key(|clip| clip.start);
    let longest = clips
        .iter()
        .map(|clip| clip.end.0 - clip.start.0)
        .max()
        .unwrap_or(0);
    let edges = Edges::of(&audible);
    let mut audio: Vec<AudioClipPlan> = audible
        .iter()
        .filter_map(|&(&id, clip)| {
            let ClipItem::Audio {
                channel,
                frame_offset,
                gain,
                ..
            } = clip.item
            else {
                return None;
            };
            let installed = sources.get(&id);
            let frames = installed.map(|installed| installed.frames);
            let (fade_in, fade_out) = ramps(project, &edges, (id, clip), frames);
            Some(AudioClipPlan {
                clip: id,
                start: clip.start,
                end: clip.end(),
                channel,
                source: installed.map(|installed| installed.slot),
                frame_offset,
                gain,
                fade_in,
                fade_out,
            })
        })
        .collect();
    audio.sort_by_key(|clip| clip.start);
    let audio_longest = audio
        .iter()
        .map(|clip| clip.end.0 - clip.start.0)
        .max()
        .unwrap_or(0);
    SongPlan {
        clips,
        longest: Ticks(longest),
        end: playlist.end(),
        loop_range: playlist
            .loop_range
            .filter(|range| range.on)
            .map(|range| (range.start, range.end)),
        audio,
        audio_longest: Ticks(audio_longest),
    }
}

/// The audio clips that play, by (track, start tick) and by (track, end tick): where another
/// clip may meet an edge. Why not a scan of every clip for each: a song holds up to
/// [`MAX_AUDIO_CLIPS`], and every compile asks for each one's edges.
struct Edges<'p> {
    starting: BTreeMap<(TrackId, Ticks), Vec<Placed<'p>>>,
    ending: BTreeMap<(TrackId, Ticks), Vec<Placed<'p>>>,
}

/// A clip with its ID: what tells its warp markers.
type Placed<'p> = (ClipId, &'p Clip);

impl<'p> Edges<'p> {
    fn of(audible: &[(&ClipId, &'p Clip)]) -> Self {
        let mut edges = Edges {
            starting: BTreeMap::new(),
            ending: BTreeMap::new(),
        };
        for &(&id, clip) in audible {
            if clip.audio_channel().is_some() {
                let starting = edges.starting.entry((clip.track, clip.start));
                starting.or_default().push((id, clip));
                let ending = edges.ending.entry((clip.track, clip.end()));
                ending.or_default().push((id, clip));
            }
        }
        edges
    }

    /// The clips that end where `clip` starts, on its track.
    fn before(&self, clip: &Clip) -> &[Placed<'p>] {
        self.ending
            .get(&(clip.track, clip.start))
            .map_or(&[], Vec::as_slice)
    }

    /// The clips that start where `clip` ends, on its track.
    fn after(&self, clip: &Clip) -> &[Placed<'p>] {
        self.starting
            .get(&(clip.track, clip.end()))
            .map_or(&[], Vec::as_slice)
    }
}

/// The ramps audio clip `clip` plays, (in, out) in frames: its fades, each at least the declick
/// ([`declick_frames`]) at an edge that cuts into its sound. The start cuts in when the clip
/// starts past the sound's first frame, the end when it stops before the sound's last
/// (`frames`, the source's, when it is in; a clip with none plays nothing). Why: a sound cut off
/// mid-wave steps from or to silence, a click. An edge where another clip that plays goes on
/// with the same sound ([`continues`]) is no cut, so a split's parts play the uncut clip's
/// bits. Decided here so the player only multiplies.
fn ramps(project: &Project, edges: &Edges, placed: Placed, frames: Option<u64>) -> (u64, u64) {
    let (_, clip) = placed;
    let ClipItem::Audio {
        frame_offset,
        fade_in,
        fade_out,
        ..
    } = clip.item
    else {
        return (0, 0);
    };
    let declick = declick_frames(project.sample_rate);
    let played = project.clip_frames(clip).unwrap_or(0);
    // A seam is no cut only when one clip ends there and one starts (two starting would both
    // go on at full level: a step), the one goes on with the other's sound, and no ramp from
    // either part's far edge reaches it (the seam would step from a ramped level).
    let seam = |before: Placed, after: Placed| {
        edges.after(before.1).len() == 1
            && edges.before(after.1).len() == 1
            && continues(project, before, after)
            && far_ramps_clear(project, before.1, after.1, frames, declick)
    };
    let start_cut =
        frame_offset > 0 && !matches!(edges.before(clip), [before] if seam(*before, placed));
    let end_cut = frames.is_some_and(|frames| frame_offset.saturating_add(played) < frames)
        && !matches!(edges.after(clip), [after] if seam(placed, *after));
    (
        if start_cut {
            fade_in.max(declick)
        } else {
            fade_in
        },
        if end_cut {
            fade_out.max(declick)
        } else {
            fade_out
        },
    )
}

/// Whether no ramp from the far edges of a seam reaches across it: `before`'s fade in (taken up
/// to `declick` when its start cuts into the sound, whatever meets it there) is at most its
/// frames, and `after`'s fade out (likewise at its end, `frames` its sound's) at most its. Why:
/// with a ramp reaching across the seam one side is below full level there, so the seam must
/// ramp too; a split there then plays near the uncut clip, not its bits. A ramp exactly as long
/// as its clip has reached full level at the seam (its last frame (N − 1)/N, the next clip's
/// first 1, as the uncut clip plays them), so a cut at a fade's end keeps the uncut bits.
fn far_ramps_clear(
    project: &Project,
    before: &Clip,
    after: &Clip,
    frames: Option<u64>,
    declick: u64,
) -> bool {
    let (
        ClipItem::Audio {
            frame_offset: before_offset,
            fade_in,
            ..
        },
        ClipItem::Audio {
            frame_offset: after_offset,
            fade_out,
            ..
        },
    ) = (before.item, after.item)
    else {
        return false;
    };
    let (Some(before_frames), Some(after_frames)) =
        (project.clip_frames(before), project.clip_frames(after))
    else {
        return false;
    };
    let ramp_in = if before_offset > 0 {
        fade_in.max(declick)
    } else {
        fade_in
    };
    let end_cut = frames.is_some_and(|frames| after_offset.saturating_add(after_frames) < frames);
    let ramp_out = if end_cut {
        fade_out.max(declick)
    } else {
        fade_out
    };
    ramp_in <= before_frames && ramp_out <= after_frames
}

/// Whether audio clip `after` goes on from audio clip `before`'s end with the same sound: on the
/// same track, of the same channel, with the same stretch, warp markers and gain, from
/// `before`'s end tick at the frame `before` stops at, and neither fades where they meet (a
/// fade there is a step the other edge's ramp must soften). Why the markers: two lists make two
/// stretched files, whose frames at the seam need not meet.
fn continues(project: &Project, (before_id, before): Placed, (after_id, after): Placed) -> bool {
    let (
        ClipItem::Audio {
            channel,
            frame_offset,
            gain,
            stretch,
            fade_out,
            ..
        },
        ClipItem::Audio {
            channel: next_channel,
            frame_offset: next_offset,
            gain: next_gain,
            stretch: next_stretch,
            fade_in: next_fade_in,
            ..
        },
    ) = (before.item, after.item)
    else {
        return false;
    };
    let stops = project
        .clip_frames(before)
        .and_then(|played| frame_offset.checked_add(played));
    before.track == after.track
        && channel == next_channel
        && stretch == next_stretch
        && project.playlist.warp(before_id) == project.playlist.warp(after_id)
        && gain.to_bits() == next_gain.to_bits()
        && after.start == before.end()
        && stops == Some(next_offset)
        && fade_out == 0
        && next_fade_in == 0
}

/// Where a new clip will first read its file: its frame offset, and the frame the loop start
/// plays when the loop starts inside the clip (at the project's tempo).
fn clip_hint<'p>(project: &'p Project, id: ClipId, clip: &Clip) -> ClipHint<'p> {
    let (first_frame, stretch) = match clip.item {
        ClipItem::Audio {
            frame_offset,
            stretch,
            ..
        } => (frame_offset, stretch),
        ClipItem::Pattern { .. } | ClipItem::Automation { .. } => (0, None),
    };
    let sample = |tick| time::tick_to_sample(tick, project.sample_rate, project.tempo, project.ppq);
    let loop_frame = project
        .playlist
        .loop_range
        .filter(|range| range.on && (clip.start..clip.end()).contains(&range.start))
        .and_then(|range| Some(first_frame + sample(range.start)? - sample(clip.start)?));
    ClipHint {
        first_frame,
        loop_frame,
        stretch,
        warp: project.playlist.warp(id),
    }
}

/// The files the channels' notes play, decoded whole, each with the edits it plays through:
/// every sampler's, and an audio channel's when a pattern has notes for it (a project file
/// can hold them). An audio channel without notes is left out, so a long file of one only
/// ever streams.
fn voiced_files(project: &Project) -> BTreeSet<(&Path, &SoundEdits)> {
    let noted: BTreeSet<_> = project
        .patterns
        .values()
        .flat_map(|pattern| pattern.notes.iter().map(|note| note.channel))
        .collect();
    project
        .channels
        .iter()
        .filter(|(id, channel)| match channel.kind {
            ChannelKind::Sampler => true,
            ChannelKind::Audio => noted.contains(id),
            ChannelKind::Plugin
            | ChannelKind::Instrument
            | ChannelKind::Input
            | ChannelKind::Synth => false,
        })
        .map(|(_, channel)| (channel.sample.as_path(), &channel.edits))
        .collect()
}

/// Gives each channel, insert and send the index of the automation that sets its volume, pan,
/// fader or amount, so the mixing loops read the automated values instead of the static ones.
fn attach_automation(
    automation: &[AutomationPlan],
    channels: &mut [ChannelPlan],
    mixer: &mut MixerPlan,
) {
    for (index, plan) in automation.iter().enumerate() {
        let (Some(target), Ok(index)) = (plan.target, u16::try_from(index)) else {
            continue;
        };
        match target {
            ParamTarget::ChannelVolume(id) => {
                if let Some(channel) = channel_mut(channels, id) {
                    channel.volume_automation = Some(index);
                }
            }
            ParamTarget::ChannelPan(id) => {
                if let Some(channel) = channel_mut(channels, id) {
                    channel.pan_automation = Some(index);
                }
            }
            ParamTarget::InsertFader(id) => {
                if let Some(insert) = mixer.insert_mut(id) {
                    insert.fader_automation = Some(index);
                }
            }
            ParamTarget::InsertPan(id) => {
                if let Some(insert) = mixer.insert_mut(id) {
                    insert.pan_automation = Some(index);
                }
            }
            ParamTarget::Send { from, to } => {
                if let Some(send) = mixer
                    .insert_mut(from)
                    .and_then(|insert| insert.send_mut(to))
                {
                    send.automation = Some(index);
                }
            }
            ParamTarget::Effect { .. }
            | ParamTarget::Plugin { .. }
            | ParamTarget::Instrument { .. } => {}
        }
    }
}

fn channel_mut(
    channels: &mut [ChannelPlan],
    id: crate::project::ChannelId,
) -> Option<&mut ChannelPlan> {
    let at = channels
        .binary_search_by_key(&id, |channel| channel.id)
        .ok()?;
    channels.get_mut(at)
}

/// Every tick where a live automation's window starts or ends or one of its points falls inside
/// a window, sorted, each once.
fn automation_edges(automation: &[AutomationPlan]) -> Vec<Ticks> {
    let mut edges: Vec<Ticks> = automation
        .iter()
        .filter(|automation| automation.target.is_some())
        .flat_map(|automation| {
            automation.windows.iter().flat_map(|window| {
                let inside = automation.points.iter().filter_map(move |point| {
                    let tick = window.start.0 - window.offset.0 + point.tick.0;
                    (window.start.0 < tick && tick < window.end.0).then_some(Ticks(tick))
                });
                [window.start, window.end].into_iter().chain(inside)
            })
        })
        .collect();
    edges.sort_unstable();
    edges.dedup();
    edges
}

/// `pattern`'s events of `channel` alone, in their order, as a pattern of its own: what
/// [`PlayMode::Channel`] walks. A list of its own each compile; the pattern's list stays shared.
fn channel_alone(pattern: &PatternPlan, channel: ChannelId) -> PatternPlan {
    PatternPlan {
        id: pattern.id,
        length: pattern.length,
        events: pattern
            .events
            .iter()
            .filter(|event| event.channel == channel)
            .copied()
            .collect(),
    }
}

/// A pattern's notes as events sorted by tick, each where the pattern's swing plays it
/// ([`time::swung_note`]). Notes at or past the pattern's end are kept in the document but
/// silent, so they are left out here (by their stored tick: a swung note stays inside the
/// pattern); so are negative ticks, which a valid project never has.
fn compile_pattern(project: &Project, id: PatternId, pattern: &Pattern) -> Arc<[NoteEvent]> {
    let (length, ppq) = (project.pattern_ticks(id), project.ppq);
    let mut events: Vec<NoteEvent> = pattern
        .notes
        .iter()
        .filter(|note| (Ticks(0)..length).contains(&note.start))
        .map(|note| {
            let (tick, length) =
                time::swung_note(note.start, note.length, pattern.swing_tenths, ppq);
            NoteEvent {
                tick,
                channel: note.channel,
                velocity: note.velocity,
                speed: playback_speed(note.key),
                key: note.key,
                length,
            }
        })
        .collect();
    // The player's binary search depends on the order, so it is enforced here: valid notes are
    // sorted, but a swung note can pass a hand-placed one. The sort is stable: notes that start
    // together keep their order, which fixes the order their voices are mixed in.
    events.sort_by_key(|event| event.tick);
    events.into()
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;
    use crate::edit::{self, Edit};
    use crate::plan::ProcessorSlot;
    use crate::project::{
        Automations, Channel, ChannelId, ClipId, EffectId, LoopRange, MidiLinks, Mixer, Note,
        PatternKind, Playlist, TrackId, DEFAULT_KEY, MAX_KEY,
    };
    use crate::time::MilliBpm;

    const F1: &str = include_str!("../../../tests/fixtures/f1_four_on_floor.json");

    fn note(channel: u32, start: i64, velocity: f32) -> Note {
        Note {
            channel: ChannelId(channel),
            start: Ticks(start),
            length: Ticks(0),
            velocity,
            key: DEFAULT_KEY,
        }
    }

    /// Channels with IDs 3 (kick, volume 1.0) and 7 (snare, volume 0.5), one 2-bar pattern.
    fn project(notes: Vec<Note>) -> Project {
        let channel = |name: &str, volume| Channel {
            volume,
            ..Channel::sampler(name, format!("{name}.wav"))
        };
        Project {
            sample_rate: 44100,
            tempo: MilliBpm(120_000),
            ppq: 96,
            time_signature: crate::time::TimeSignature::COMMON,
            signature_changes: Vec::new(),
            key: None,
            next_channel_id: ChannelId(8),
            channels: BTreeMap::from([
                (ChannelId(7), channel("snare", 0.5)),
                (ChannelId(3), channel("kick", 1.0)),
            ]),
            next_pattern_id: None,
            patterns: BTreeMap::from([(
                PatternId(1),
                Pattern {
                    name: "Pattern 1".into(),
                    length_bars: 2,
                    time_signature: None,
                    copied_from: None,
                    swing_tenths: time::STRAIGHT_SWING,
                    kind: PatternKind::Pattern,
                    notes,
                },
            )]),
            playlist: Playlist::default(),
            mixer: Mixer::default(),
            automation: Automations::default(),
            midi_links: MidiLinks::default(),
        }
    }

    fn compile_all(project: &Project) -> PlayPlan {
        let silent = |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0]));
        *Compiler::new()
            .compile(project, &Touched::default(), PlayMode::Song, silent)
            .expect("in-memory samples load")
            .plan
    }

    #[test]
    fn patterns_become_sorted_timelines_of_channels_and_velocities() {
        let plan = compile_all(&project(vec![
            note(7, 96, 0.5),
            note(3, 0, 0.25),
            note(7, 24, 1.0),
        ]));
        // The channel table follows ID order and carries each channel's volume as its gain.
        let channels: Vec<(u32, f32)> = plan.channels.iter().map(|c| (c.id.0, c.gain)).collect();
        assert_eq!(channels, [(3, 1.0), (7, 0.5)]);
        let pattern = &plan.patterns[0];
        assert_eq!(pattern.length, Ticks(768), "2 bars of 4 beats of 96 ticks");
        let events: Vec<(i64, u32, f32)> = pattern
            .events
            .iter()
            .map(|event| (event.tick.0, event.channel.0, event.velocity))
            .collect();
        assert_eq!(events, [(0, 3, 0.25), (24, 7, 1.0), (96, 7, 0.5)]);
    }

    // 2^((key − 60)/12): key 60 is the sample's own speed, octaves are exact powers of two, and
    // a semitone is the twelfth root of two (1.0594630943592953 correctly rounded).
    #[test]
    fn a_key_sets_the_playback_speed() {
        assert_eq!(playback_speed(60), 1.0);
        assert_eq!(playback_speed(72), 2.0);
        assert_eq!(playback_speed(48), 0.5);
        assert_eq!(playback_speed(0), 1.0 / 32.0);
        assert_eq!(playback_speed(61), 1.059_463_094_359_295_3);
        assert_eq!(playback_speed(49), 1.059_463_094_359_295_3 / 2.0);
        for key in 0..MAX_KEY {
            let step = playback_speed(key + 1) / playback_speed(key);
            assert!((step - 2f64.powf(1.0 / 12.0)).abs() < 1e-12, "key {key}");
        }
        let plan = compile_all(&project(vec![
            note(3, 0, 1.0),
            Note {
                key: 72,
                ..note(3, 24, 1.0)
            },
        ]));
        let speeds: Vec<f64> = plan.patterns[0].events.iter().map(|e| e.speed).collect();
        assert_eq!(speeds, [1.0, 2.0]);
    }

    #[test]
    fn a_muted_channel_plays_at_gain_zero() {
        let mut project = project(Vec::new());
        project.channels.get_mut(&ChannelId(3)).expect("kick").mute = true;
        let plan = compile_all(&project);
        assert_eq!(plan.channel(ChannelId(3)).map(|c| c.gain), Some(0.0));
        assert_eq!(plan.channel(ChannelId(7)).map(|c| c.gain), Some(0.5));
    }

    // Known answer (d) of tests/fixtures/gen_p31_expected.py: at 75 % the hit at 24 plays at
    // 36, past the hand-placed one at 30, which stays, so the events' order by tick flips; the
    // held note at 120 (= 96 + 24) plays at 132 with its own length; the swung hit lasts
    // 2·24 − 36 = 12 ticks, so it ends on the next step; the unmoved one stays a step hit.
    #[test]
    fn swing_plays_second_sixteenths_late_in_tick_order() {
        let fixture = include_str!("../../../tests/fixtures/p31_offgrid.json");
        let plan = compile_all(&Project::load_json(fixture).expect("loads"));
        let events: Vec<(i64, u32, i64)> = plan.patterns[0]
            .events
            .iter()
            .map(|event| (event.tick.0, event.channel.0, event.length.0))
            .collect();
        assert_eq!(events, [(30, 1, 0), (36, 1, 12), (132, 2, 48)]);
    }

    #[test]
    fn notes_outside_the_pattern_are_left_out() {
        // The pattern is 768 ticks long, so 768 and -1 are outside it.
        let notes = vec![note(3, -1, 1.0), note(3, 767, 1.0), note(3, 768, 1.0)];
        let plan = compile_all(&project(notes));
        let starts: Vec<i64> = plan.patterns[0].events.iter().map(|e| e.tick.0).collect();
        assert_eq!(starts, [767]);
    }

    /// F1 with `count` channels: all on F1's one file, or each on a file of its own.
    fn f1_with_channels(count: u32, distinct: bool) -> Project {
        let mut project = Project::load_json(F1).expect("F1 loads");
        let kick = project.channels[&ChannelId(1)].clone();
        for id in 2..=count {
            let mut channel = kick.clone();
            if distinct {
                channel.sample = format!("kick{id}.wav").into();
            }
            project.channels.insert(ChannelId(id), channel);
        }
        project
    }

    /// Compiles `project` with a counting loader and returns how many files it decoded.
    fn decode_calls(project: &Project) -> usize {
        let mut calls = 0;
        let counting = |_: &Path| {
            calls += 1;
            Ok::<_, Infallible>(SampleBuffer::from(vec![1.0]))
        };
        Compiler::new()
            .compile(project, &Touched::default(), PlayMode::Song, counting)
            .expect("loads");
        calls
    }

    #[test]
    fn twenty_channels_on_one_file_decode_it_once() {
        assert_eq!(decode_calls(&f1_with_channels(20, false)), 1);
    }

    #[test]
    fn each_distinct_file_is_decoded_once() {
        assert_eq!(decode_calls(&f1_with_channels(20, true)), 20);
    }

    const P4_LOOP: &str = include_str!("../../../tests/fixtures/p4_loop.json");

    /// The timeline as (start, end, offset, pattern index) rows.
    fn timeline(plan: &PlayPlan) -> Vec<(i64, i64, i64, usize)> {
        plan.song
            .clips
            .iter()
            .map(|clip| (clip.start.0, clip.end.0, clip.offset.0, clip.pattern))
            .collect()
    }

    // p4_loop: clip 1 = pattern 1 at 0, clip 2 = pattern 2 at 384, clip 3 = pattern 1 at 768,
    // 384 ticks each, loop 384..768 on. Pattern indices: pattern 1 is 0, pattern 2 is 1.
    #[test]
    fn the_song_timeline_is_sorted_by_start_then_clip_id() {
        let mut project = Project::load_json(P4_LOOP).expect("fixture loads");
        let plan = compile_all(&project);
        assert_eq!(plan.playing, Playing::Song);
        assert_eq!(
            timeline(&plan),
            [(0, 384, 0, 0), (384, 768, 0, 1), (768, 1152, 0, 0)]
        );
        assert_eq!(plan.song.end, Ticks(1152));
        assert_eq!(plan.song.longest, Ticks(384));
        assert_eq!(plan.song.loop_range, Some((Ticks(384), Ticks(768))));
        assert_eq!(plan.wrap(), Some((Ticks(768), Ticks(384))));
        // Clip 1 moved after the others sorts last; clip 4 on clip 2's tick sorts after it.
        let clips = &mut project.playlist.clips;
        clips.get_mut(&ClipId(1)).expect("clip 1").start = Ticks(1152);
        let copy = Clip {
            length: Ticks(1000),
            offset: Ticks(400),
            ..clips[&ClipId(3)].clone()
        };
        clips.insert(
            ClipId(4),
            Clip {
                start: Ticks(384),
                ..copy
            },
        );
        project.playlist.next_clip_id = ClipId(5);
        project.validate().expect("valid");
        let plan = compile_all(&project);
        // Clip 4's offset 400 is reduced below pattern 1's length (384) to 16.
        assert_eq!(
            timeline(&plan),
            [
                (384, 768, 0, 1),
                (384, 1384, 16, 0),
                (768, 1152, 0, 0),
                (1152, 1536, 0, 0)
            ]
        );
        assert_eq!(
            (plan.song.end, plan.song.longest),
            (Ticks(1536), Ticks(1000))
        );
    }

    // The song ends at the last clip end, muted or not; muted clips and clips on muted tracks are
    // not on the timeline. A loop that is off is not in the plan: the song end wraps.
    #[test]
    fn muted_clips_leave_the_timeline_but_not_the_song_length() {
        let mut project = Project::load_json(P4_LOOP).expect("fixture loads");
        let clips = &mut project.playlist.clips;
        clips.get_mut(&ClipId(3)).expect("clip 3").muted = true;
        clips.get_mut(&ClipId(2)).expect("clip 2").track = TrackId(2);
        project
            .playlist
            .tracks
            .get_mut(&TrackId(2))
            .expect("track 2")
            .mute = true;
        if let Some(range) = &mut project.playlist.loop_range {
            range.on = false;
        }
        let plan = compile_all(&project);
        assert_eq!(timeline(&plan), [(0, 384, 0, 0)]);
        assert_eq!(plan.song.end, Ticks(1152));
        assert_eq!(plan.song.loop_range, None);
        assert_eq!(plan.wrap(), Some((Ticks(1152), Ticks(0))));
        // No clips: an empty song never wraps, and pattern mode never does.
        project.playlist.clips.clear();
        assert_eq!(compile_all(&project).wrap(), None);
        let pattern = Compiler::new()
            .compile(
                &Project::load_json(P4_LOOP).expect("fixture loads"),
                &Touched::default(),
                PlayMode::Pattern(PatternId(1)),
                |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0])),
            )
            .expect("loads");
        assert_eq!(pattern.plan.wrap(), None);
    }

    const P5_CHAIN: &str = include_str!("../../../tests/fixtures/p5_chain.json");
    const P5_SOLO: &str = include_str!("../../../tests/fixtures/p5_solo.json");
    const P5_PAN: &str = include_str!("../../../tests/fixtures/p5_pan.json");
    const P5_DELAY_SYNC: &str = include_str!("../../../tests/fixtures/p5_delay_sync.json");

    fn load(text: &str) -> Project {
        Project::load_json(text).expect("fixture loads")
    }

    fn compile_update(compiler: &mut Compiler, project: &Project, touched: &Touched) -> PlanUpdate {
        let silent = |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0]));
        compiler
            .compile(project, touched, PlayMode::Song, silent)
            .expect("compiles")
    }

    // p5_chain: 3 → 2 → 1 → master, so 3, 2, 1 come first, then 4..16, the master last.
    #[test]
    fn the_mixer_plan_follows_the_routing_order() {
        let plan = compile_all(&load(P5_CHAIN));
        let order: Vec<u16> = plan.mixer.order.iter().map(|insert| insert.id.0).collect();
        let mut expected = vec![3, 2, 1];
        expected.extend(4..=16);
        expected.push(0);
        assert_eq!(order, expected);
        for (index, insert) in plan.mixer.order.iter().enumerate() {
            assert_eq!(plan.mixer.place[usize::from(insert.id.0)], index);
        }
        let three = &plan.mixer.order[0];
        let sends: Vec<(u16, f32)> = three
            .sends
            .iter()
            .map(|send| (send.to.0, send.amount.target()))
            .collect();
        assert_eq!(sends, [(2, 1.0)]);
        assert!(
            plan.mixer.order[16].sends.is_empty(),
            "the master sends nowhere"
        );
    }

    // p5_solo: solo {3}, insert 2 muted: 3, 4 (fed by 3), 5 (feeds 3) and the master are
    // heard; 1 and 2 are not (2 is muted as well).
    #[test]
    fn mute_and_solo_fold_into_one_audible_flag() {
        let plan = compile_all(&load(P5_SOLO));
        let mut heard: Vec<u16> = plan
            .mixer
            .order
            .iter()
            .filter(|insert| insert.audible)
            .map(|insert| insert.id.0)
            .collect();
        heard.sort_unstable();
        assert_eq!(heard, [0, 3, 4, 5]);
    }

    // p5_pan: channels 1 and 3 hard left and right, channel 4 into insert 1, whose pan is −1.
    #[test]
    fn channels_carry_their_insert_and_pan_gains() {
        let plan = compile_all(&load(P5_PAN));
        let root2 = std::f32::consts::SQRT_2;
        let channels: Vec<(u32, u16, [f32; 2])> = plan
            .channels
            .iter()
            .map(|c| (c.id.0, c.bus.0, c.pan_gains))
            .collect();
        assert_eq!(
            channels,
            [
                (1, 0, [root2, 0.0]),
                (2, 0, [1.0, 1.0]),
                (3, 0, [0.0, root2]),
                (4, 1, [1.0, 1.0])
            ]
        );
        let insert_1 = &plan.mixer.order[0];
        assert_eq!((insert_1.id.0, insert_1.pan.target()), (1, -1.0));
        assert_eq!(insert_1.fader.target(), 1.0, "unity at 0.8");
    }

    // An effect gets a processor once; a parameter edit sends only the value that changed; a
    // removal frees the slot only once the player has let it go.
    #[test]
    fn processors_are_created_once_retuned_and_removed_through_the_delta() {
        let mut project = load(P5_DELAY_SYNC);
        let mut compiler = Compiler::new();
        let first = compile_update(&mut compiler, &project, &Touched::default());
        let installed: Vec<ProcessorSlot> = first.delta.install.iter().map(|&(s, _)| s).collect();
        assert_eq!(installed, [ProcessorSlot(0)]);
        assert_eq!(first.plan.mixer.effects, [(EffectId(1), ProcessorSlot(0))]);
        assert_eq!(first.plan.mixer.order[0].effects, [ProcessorSlot(0)]);

        let mut edit = |project: &mut Project, edit| {
            let applied = crate::edit::apply(project, edit).expect("applies");
            compile_update(&mut compiler, project, &applied.touched)
        };
        let feedback = crate::edit::Edit::SetEffectParam {
            effect: EffectId(1),
            key: "feedback".into(),
            value: Some(0.75),
        };
        let retuned = edit(&mut project, feedback);
        assert!(retuned.delta.install.is_empty() && retuned.delta.remove.is_empty());
        // The delay's parameters: time, sync, feedback (index 2), mix.
        assert_eq!(retuned.delta.params, [(ProcessorSlot(0), 2, 0.75)]);

        let removed = edit(
            &mut project,
            crate::edit::Edit::RemoveEffect { id: EffectId(1) },
        );
        assert_eq!(removed.delta.remove, [ProcessorSlot(0)]);
        assert!(removed.delta.removed.capacity() >= 1);
        let again = crate::edit::Edit::AddEffect {
            insert: InsertId(1),
            slot: 0,
            id: EffectId(2),
            processor: ProcessorRef::new("dawsome.reverb"),
            on: true,
        };
        let added = edit(&mut project, again);
        let installed: Vec<ProcessorSlot> = added.delta.install.iter().map(|&(s, _)| s).collect();
        assert_eq!(installed, [ProcessorSlot(1)], "slot 0 is not back yet");
        compiler.release([ProcessorSlot(0)]);
        assert_eq!(compiler.free.first(), Some(&ProcessorSlot(0)));
    }

    // An effect switched off leaves its insert's chain and keeps its processor (no install, no
    // removal, its slot still taking live values); switched on again it is back in the chain
    // and cleared once, in the same update; an edit that leaves it on clears nothing. An effect
    // added off gets its processor but no place in the chain.
    #[test]
    fn an_effect_that_is_off_is_passed_by_and_cleared_when_switched_on() {
        use crate::edit::Edit;

        let mut project = load(P5_DELAY_SYNC);
        let mut compiler = Compiler::new();
        compile_update(&mut compiler, &project, &Touched::default());
        let mut edit = |project: &mut Project, edit| {
            let applied = crate::edit::apply(project, edit).expect("applies");
            compile_update(&mut compiler, project, &applied.touched)
        };
        let switch = |on| Edit::SetEffectOn {
            effect: EffectId(1),
            on,
        };
        let off = edit(&mut project, switch(false));
        assert!(off.plan.mixer.order[0].effects.is_empty(), "passed by");
        assert_eq!(off.plan.mixer.effects, [(EffectId(1), ProcessorSlot(0))]);
        assert!(off.delta.install.is_empty() && off.delta.remove.is_empty());
        assert!(off.delta.reset.is_empty());
        let on = edit(&mut project, switch(true));
        assert_eq!(on.plan.mixer.order[0].effects, [ProcessorSlot(0)]);
        assert!(on.delta.install.is_empty() && on.delta.remove.is_empty());
        assert_eq!(on.delta.reset, [ProcessorSlot(0)]);
        let feedback = Edit::SetEffectParam {
            effect: EffectId(1),
            key: "feedback".into(),
            value: Some(0.75),
        };
        assert!(edit(&mut project, feedback).delta.reset.is_empty());
        let added = edit(
            &mut project,
            Edit::AddEffect {
                insert: InsertId(1),
                slot: 1,
                id: EffectId(2),
                processor: ProcessorRef::new("dawsome.reverb"),
                on: false,
            },
        );
        let installed: Vec<ProcessorSlot> = added.delta.install.iter().map(|&(s, _)| s).collect();
        assert_eq!(installed, [ProcessorSlot(1)]);
        assert_eq!(added.plan.mixer.order[0].effects, [ProcessorSlot(0)]);
        let first_on = edit(
            &mut project,
            Edit::SetEffectOn {
                effect: EffectId(2),
                on: true,
            },
        );
        assert_eq!(
            first_on.plan.mixer.order[0].effects,
            [ProcessorSlot(0), ProcessorSlot(1)]
        );
        assert_eq!(first_on.delta.reset, [ProcessorSlot(1)]);
    }

    // A plugin this build could not create stands in silently, and asking for the stand-ins
    // again (after a plugin scan) creates it anew in the next compile; an unknown native
    // effect passes through quietly and is no plugin to look for.
    #[test]
    fn stand_ins_for_plugins_are_created_again_when_asked() {
        let mut project = load(P5_DELAY_SYNC);
        project.mixer.inserts[1].effects[0].processor = ProcessorRef::new("vendor.missing");
        let mut compiler = Compiler::new();
        compile_update(&mut compiler, &project, &Touched::default());
        assert!(!compiler.recreate_stand_ins(), "an unknown native effect");
        project.mixer.inserts[1].effects[0].processor = ProcessorRef::new("clap:org.example.gone");
        let first = compile_update(&mut compiler, &project, &Touched::default());
        assert_eq!(first.delta.install.len(), 1);
        assert_eq!(compiler.take_notices().len(), 1, "named as missing");
        let again = compile_update(&mut compiler, &project, &Touched::default());
        assert!(again.delta.install.is_empty(), "left alone until asked");
        assert!(compiler.recreate_stand_ins());
        let retried = compile_update(&mut compiler, &project, &Touched::default());
        assert_eq!(retried.delta.install.len(), 1);
        assert_eq!(retried.delta.remove.len(), 1, "the old stand-in goes");
    }

    // Every slot in use: 500 inserts and the master with ten effects each. Swapping one effect
    // for another needs a free slot, which the removed one becomes only once released.
    #[test]
    fn a_full_slot_table_refuses_new_effects_until_a_slot_comes_back() {
        let mut project = load(P5_DELAY_SYNC);
        project.mixer.inserts = (0..=500)
            .map(|id| crate::project::Insert::numbered(InsertId(id)))
            .collect();
        let mut next = 1;
        for insert in &mut project.mixer.inserts {
            for slot in 0..10 {
                insert.effects.push(crate::project::Effect {
                    id: EffectId(next),
                    slot,
                    processor: ProcessorRef::new("vendor.missing"),
                    on: true,
                });
                next += 1;
            }
        }
        project.mixer.next_effect_id = EffectId(next);
        project.validate().expect("valid");
        let mut compiler = Compiler::new();
        let full = compile_update(&mut compiler, &project, &Touched::default());
        assert_eq!(full.delta.install.len(), PROCESSOR_SLOTS);
        assert!(compiler.free.is_empty());
        // Effect 31 (insert 3, slot 0) replaced by a new one, `next`.
        project.mixer.inserts[3].effects[0].id = EffectId(next);
        project.mixer.next_effect_id = EffectId(next + 1);
        let silent = |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0]));
        let refused = compiler.compile(&project, &Touched::default(), PlayMode::Song, silent);
        assert!(matches!(
            refused,
            Err(CompileError::Mixer(MixerError::SlotsFull))
        ));
        assert_eq!(
            compiler.running.len(),
            PROCESSOR_SLOTS,
            "a refused compile changes nothing"
        );
        // Taking the old effect out frees nothing yet: its slot is the player's until the update
        // that removes it comes back.
        let slot = compiler.running[&ProcessorOwner::Effect(EffectId(31))].slot;
        let replacement = project.mixer.inserts[3].effects.remove(0);
        let removal = compile_update(&mut compiler, &project, &Touched::default());
        assert_eq!(removal.delta.remove, [slot]);
        project.mixer.inserts[3].effects.insert(0, replacement);
        let early = compiler.compile(&project, &Touched::default(), PlayMode::Song, silent);
        assert!(matches!(
            early,
            Err(CompileError::Mixer(MixerError::SlotsFull))
        ));
        compiler.release([slot]);
        let added = compile_update(&mut compiler, &project, &Touched::default());
        let installed: Vec<ProcessorSlot> = added.delta.install.iter().map(|&(s, _)| s).collect();
        assert_eq!(installed, [slot]);
    }

    // The incremental compiler, edit by edit: the patterns whose event lists a compile rebuilds,
    // and the ones it shares with the plan before (the same `Arc`). Known answers (c) of
    // tests/fixtures/gen_p2_expected.py and the swing of gen_p31_expected.py. Here and not in
    // tests/edits.rs because they read the plan's event lists, which only this crate can.

    mod edit_lists {
        include!("../../../tests/support/edit_lists.rs");
    }

    use edit_lists::{every_mixer_edit, every_playlist_edit};

    const P2_THREE: &str = include_str!("../../../tests/fixtures/p2_three_patterns.json");
    const P31_PLAIN: &str = include_str!("../../../tests/fixtures/p31_plain.json");
    const P31_TRIPLET: &str = include_str!("../../../tests/fixtures/p31_triplet_120.json");

    /// Pattern `pattern`'s compiled events in `update`'s plan.
    fn events(update: &PlanUpdate, pattern: u32) -> &Arc<[NoteEvent]> {
        let patterns = &update.plan().patterns;
        let index = patterns
            .binary_search_by_key(&PatternId(pattern), |p| p.id)
            .expect("pattern compiled");
        &patterns[index].events
    }

    fn ticks(events: &[NoteEvent]) -> Vec<i64> {
        events.iter().map(|event| event.tick.0).collect()
    }

    #[test]
    fn c_recompiling_after_an_edit_rebuilds_only_the_touched_pattern() {
        let mut project = load(P2_THREE);
        let mut compiler = Compiler::new();
        let mut compile = |project: &Project, touched: &Touched| {
            let silent = |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0]));
            compiler
                .compile(project, touched, PlayMode::Pattern(PatternId(1)), silent)
                .expect("in-memory samples load")
        };
        let before = compile(&project, &Touched::default());
        assert_eq!(ticks(events(&before, 1)), [0, 96, 192, 288]);

        let step_2 = Edit::ToggleStep {
            pattern: PatternId(1),
            channel: ChannelId(1),
            step: 2,
        };
        let applied = edit::apply(&mut project, step_2).expect("toggles");
        assert_eq!(applied.touched.patterns, BTreeSet::from([PatternId(1)]));
        let after = compile(&project, &applied.touched);
        let pattern_1 = ticks(events(&after, 1));
        assert_eq!(pattern_1, [0, 48, 96, 192, 288]);
        let samples: Vec<u64> = pattern_1
            .iter()
            .map(|&tick| {
                time::tick_to_sample(Ticks(tick), 44100, project.tempo, 96).expect("in range")
            })
            .collect();
        assert_eq!(samples, [0, 11025, 22050, 44100, 66150]);
        assert_eq!(ticks(events(&after, 2)), [48, 144]);
        assert!(events(&after, 3).is_empty());
        assert!(!Arc::ptr_eq(events(&before, 1), events(&after, 1)));
        assert!(Arc::ptr_eq(events(&before, 2), events(&after, 2)));
        assert!(Arc::ptr_eq(events(&before, 3), events(&after, 3)));

        // Channel and tempo edits recompile no pattern.
        let mut previous = after;
        let edits = [
            Edit::SetChannelVolume {
                channel: ChannelId(1),
                value: 0.5,
            },
            Edit::SetTempo {
                mbpm: MilliBpm(140_000),
            },
        ];
        for edit in edits {
            let applied = edit::apply(&mut project, edit.clone()).expect("applies");
            let next = compile(&project, &applied.touched);
            for pattern in 1..=3 {
                assert!(
                    Arc::ptr_eq(events(&previous, pattern), events(&next, pattern)),
                    "{edit:?} recompiled pattern {pattern}"
                );
            }
            previous = next;
        }
    }

    // `Touched.playlist` never recompiles a pattern list.
    #[test]
    fn playlist_edits_recompile_no_pattern() {
        let silent = |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0]));
        for edit in every_playlist_edit() {
            let mut project = load(P4_LOOP);
            let mut compiler = Compiler::new();
            let before = compiler
                .compile(&project, &Touched::default(), PlayMode::Song, silent)
                .expect("in-memory samples load");
            let applied = edit::apply(&mut project, edit.clone()).expect("applies");
            let after = compiler
                .compile(&project, &applied.touched, PlayMode::Song, silent)
                .expect("in-memory samples load");
            for pattern in 1..=3 {
                assert!(
                    Arc::ptr_eq(events(&before, pattern), events(&after, pattern)),
                    "{edit:?} recompiled pattern {pattern}"
                );
            }
        }
    }

    // Mixer and effect edits never recompile a pattern's event list.
    #[test]
    fn mixer_edits_recompile_no_pattern() {
        let silent = |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0]));
        for (edit, _) in every_mixer_edit() {
            let mut project = load(P5_DELAY_SYNC);
            let mut compiler = Compiler::new();
            let mode = PlayMode::Pattern(PatternId(1));
            let before = compiler
                .compile(&project, &Touched::default(), mode, silent)
                .expect("compiles");
            let applied = edit::apply(&mut project, edit.clone()).expect("applies");
            let after = compiler
                .compile(&project, &applied.touched, mode, silent)
                .expect("compiles");
            assert!(
                Arc::ptr_eq(events(&before, 1), events(&after, 1)),
                "{edit:?} recompiled pattern 1"
            );
        }
    }

    // Known answers (gen_p31): the straight 16 steps set to 66.7 % are p31_triplet_120.json byte
    // for byte (the two files differ in the swing alone), and the step's inverse gives
    // p31_plain.json's bytes back. The edit touches its pattern, so a recompile swings that
    // pattern's events: the second 16th of each pair at 48p + 32, the stored notes still on 24k.
    #[test]
    fn a_patterns_swing_is_set_and_undone_byte_for_byte() {
        let swing = |swing_tenths| Edit::SetPatternSwing {
            pattern: PatternId(1),
            swing_tenths,
        };
        let json = |project: &Project| project.to_json().expect("serializes");
        let mut project = load(P31_PLAIN);
        let mut compiler = Compiler::new();
        let mode = PlayMode::Pattern(PatternId(1));
        let silent = |_: &Path| Ok::<_, Infallible>(SampleBuffer::from(vec![0.0]));
        let before = compiler
            .compile(&project, &Touched::default(), mode, silent)
            .expect("compiles");
        let applied = edit::apply(&mut project, swing(667)).expect("in range");
        assert_eq!(json(&project), P31_TRIPLET.trim_end());
        assert_eq!(applied.touched.patterns, BTreeSet::from([PatternId(1)]));
        assert_eq!(applied.inverse, swing(500));
        let after = compiler
            .compile(&project, &applied.touched, mode, silent)
            .expect("compiles");
        let straight: Vec<i64> = (0..16).map(|k| 24 * k).collect();
        let swung: Vec<i64> = (0..8).flat_map(|p| [48 * p, 48 * p + 32]).collect();
        assert_eq!(ticks(events(&before, 1)), straight);
        assert_eq!(ticks(events(&after, 1)), swung);
        edit::apply(&mut project, applied.inverse).expect("undoes");
        assert_eq!(json(&project), P31_PLAIN.trim_end());
    }
}
