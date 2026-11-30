//! Clips cut on the playlist, each command one undo step: Split ([`at`]: the clips a tick falls
//! inside, cut there), Chop at the snap ([`chop`]: audio clips cut at every bar, beat or step
//! line of the song's meter map inside each) and Split at markers ([`at_markers`]: audio clips
//! cut at the slice markers of their sounds), all through [`at_ticks`], which cuts each clip at
//! its own ticks. Pure, as `takes.rs` is.
//!
//! A clip cut at t1 < ... < tk keeps its ID as its first piece, which keeps its start and ends at
//! t1; each later piece is a new clip from its tick to the next (the last to the old end) that
//! plays on from where the one before stops: an audio clip's frame offset moved by
//! s(t) − s(start) (stretched frames on a stretched clip; s from the absolute ticks, so nothing
//! drifts), a pattern's or an automation's offset by the ticks. Why a pattern clip's offset is not
//! reduced by the pattern's length: the piece then plays what the whole clip did after t even
//! once the pattern is made longer or shorter. The fade in stays on the first piece and the fade
//! out on the last: the cuts themselves are no fade, the declick's seam rule keeps pieces left
//! touching at the uncut clip's bits (while at most two clips sound together at a cut: the
//! player sums the clips sounding in a block by their start, and a later piece's start moves it
//! after clips that overlap it, so with three or more sounding a sample's sum can differ in its
//! last bits, about 1e-7 of full scale, far below hearing; gen_p41's "layered" case holds it to
//! that); Chop therefore leaves uncut a line inside a fade, which a
//! piece's fade could not carry on, while Split cuts where asked (the fade then ends at the
//! cut). Warp markers map the whole sound and a clip is a window on
//! it, so every piece plays through the very list the clip had.
//!
//! Chop and Split at markers also leave uncut a cut closer than the declick
//! ([`declick_frames`], 2 ms) to the cut kept before it, or to an edge of the clip that cuts
//! into its sound, and count it. Why: a piece shorter than the declick ramps both its seams
//! once moved, and a first or last piece shorter than its own edge's ramp makes the seam ramp
//! too (the compiler's far-ramp rule), so pieces left in place would no longer play the uncut
//! clip's bits. A tick is shorter than 2 ms only when 60000 / (BPM · ppq) < 2: past 312.5 BPM at
//! ppq 96 (past 31.25 at ppq 960), so a chop at ppq 96 and slower tempos never meets it; slice
//! markers can lie anywhere. A cut on a line cut already (the clip's own start tick, or the tick
//! of the cut kept before it, as two slice markers in one tick give) is counted apart from the
//! close ones: it is no cut whatever its distance in frames.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use super::Edit;
use crate::project::{declick_frames, ChannelId, Clip, ClipId, ClipItem, Project, MAX_AUDIO_CLIPS};
use crate::time::{self, MeterMap, MeterUnit, Ticks};
use crate::warp;

/// The most pieces one chop makes of one clip. Why: a three-minute clip by step at 120 BPM is
/// 1440 clips in one undo step, which no one asked for on purpose.
pub const MAX_CHOP_PIECES: usize = 256;

/// Why a split or a chop changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitRefused {
    /// The song would hold more than [`MAX_AUDIO_CLIPS`] audio clips.
    TooManyAudioClips,
    /// A chop would cut `clip` into `pieces` pieces, more than [`MAX_CHOP_PIECES`].
    TooManyPieces { clip: ClipId, pieces: usize },
}

/// One cut command's edit and the clips it leaves.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    /// One transaction: the cut clips resized (a fade out taken off each), then the later
    /// pieces placed, then their warp markers.
    pub edit: Edit,
    /// The clips cut, each its own first piece.
    pub cut: BTreeSet<ClipId>,
    /// The later pieces, new IDs from the playlist's `next_clip_id`.
    pub added: BTreeSet<ClipId>,
}

impl Cut {
    /// Every piece: the clips cut and the ones added.
    pub fn pieces(&self) -> BTreeSet<ClipId> {
        self.cut.union(&self.added).copied().collect()
    }
}

/// The lines Chop at the snap cuts at: the bars or beats of the song's meter map, or every step
/// (a sixteenth, `ppq / 4` ticks, from tick 0). Snap None chops by step, as Quantize audio
/// quantizes to steps: single ticks would make a piece of every tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChopBy {
    Bar,
    Beat,
    Step,
}

impl ChopBy {
    /// The line after the one at or before `tick` in `meter`.
    fn next(self, meter: &MeterMap, tick: Ticks) -> Ticks {
        match self {
            ChopBy::Bar => meter.snap_next(tick, MeterUnit::Bar),
            ChopBy::Beat => meter.snap_next(tick, MeterUnit::Beat),
            ChopBy::Step => {
                let step = time::step_to_ticks(1, meter.ppq()).0.max(1);
                Ticks(
                    tick.0
                        .div_euclid(step)
                        .saturating_add(1)
                        .saturating_mul(step),
                )
            }
        }
    }

    /// The lines strictly inside `start..end`, in order. Ends where the map gives no later line
    /// (a meter map always does; the stop keeps a file a build would refuse from looping).
    pub fn lines(
        self,
        meter: &MeterMap,
        start: Ticks,
        end: Ticks,
    ) -> impl Iterator<Item = Ticks> + '_ {
        iter::successors(Some(start), move |&tick| {
            Some(self.next(meter, tick)).filter(|&next| next > tick)
        })
        .skip(1)
        .take_while(move |&tick| tick < end)
    }
}

/// Split: each clip of `ids` that `tick` falls strictly inside, cut there; the new IDs are the
/// right parts. `Ok(None)` when `tick` falls inside none of them.
pub fn at(
    project: &Project,
    ids: &BTreeSet<ClipId>,
    tick: Ticks,
) -> Result<Option<(Edit, BTreeSet<ClipId>)>, SplitRefused> {
    let cuts = ids.iter().map(|&id| (id, vec![tick])).collect();
    Ok(at_ticks(project, &cuts)?.map(|cut| (cut.edit, cut.added)))
}

/// What a chop did: its cut, `None` when no clip was cut (no step), and how many lines it left
/// uncut because they fall inside a fade, and because they lie too close to another cut or to an
/// edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Chopped {
    pub cut: Option<Cut>,
    pub inside_fades: usize,
    pub too_close: usize,
}

/// Chop at the snap: every audio clip of `ids` cut at each `by` line strictly inside it, read
/// from the song's meter map (other clips are passed over), but for the lines [`Kept`] leaves
/// uncut and counts: one strictly inside the clip's fade in or fade out (a line at a fade's end
/// is cut), and one too close. Why the fades: a piece's fade in starts from silence and its fade
/// out ends in it, so a fade cannot go on into the next piece, and pieces left in place must play
/// the uncut clip's bits. `frames` gives the frames of a channel's sound, when known (whether a
/// clip's end cuts into it). Refused, with nothing changed, when a clip would make more than
/// [`MAX_CHOP_PIECES`] pieces (the first such clip by ID, and its count) or the song more than
/// [`MAX_AUDIO_CLIPS`] audio clips.
pub fn chop(
    project: &Project,
    ids: &BTreeSet<ClipId>,
    by: ChopBy,
    frames: impl Fn(ChannelId) -> Option<u64>,
) -> Result<Chopped, SplitRefused> {
    let meter = project.meter_map();
    let mut cuts = BTreeMap::new();
    let (mut inside_fades, mut too_close) = (0, 0);
    for &id in ids {
        let Some(clip) = project.playlist.clips.get(&id) else {
            continue;
        };
        let Some(channel) = clip.audio_channel() else {
            continue;
        };
        let lines = by.lines(&meter, clip.start, clip.end());
        let kept = Kept::of(project, clip, lines, frames(channel));
        // A chop's lines are each once and strictly inside the clip, so none is on a cut.
        debug_assert_eq!(kept.on_a_cut, 0);
        inside_fades += kept.inside_fades;
        too_close += kept.too_close;
        let ticks = kept.ticks(id)?;
        if !ticks.is_empty() {
            cuts.insert(id, ticks);
        }
    }
    Ok(Chopped {
        cut: at_ticks(project, &cuts)?,
        inside_fades,
        too_close,
    })
}

/// What Split at markers did: its cut (`None`: no step), the slice markers of the cut clips'
/// sounds (counted for each clip), those inside what a clip plays, and of those the ones left
/// uncut inside a fade, too close, and on a line cut already.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerSplit {
    pub cut: Option<Cut>,
    pub markers: usize,
    pub inside: usize,
    pub inside_fades: usize,
    pub too_close: usize,
    pub on_a_cut: usize,
}

/// Why Split at markers cut nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NothingCut {
    /// The selected audio clips' sounds hold no slice marker.
    NoMarkers,
    /// None of their markers lies inside what a clip plays.
    NoneInside,
    /// Every marker inside was left uncut: inside a fade, or too close.
    AllLeftUncut,
}

impl MarkerSplit {
    /// Why it cut nothing; `None` when it cut.
    pub fn nothing(&self) -> Option<NothingCut> {
        if self.cut.is_some() {
            None
        } else if self.markers == 0 {
            Some(NothingCut::NoMarkers)
        } else if self.inside == 0 {
            Some(NothingCut::NoneInside)
        } else {
            Some(NothingCut::AllLeftUncut)
        }
    }
}

/// Split at markers: every audio clip of `ids` cut at the slice markers of its channel's sound
/// that it plays strictly inside, each at the last tick at or before the song frame it plays at
/// ([`time::last_tick_at_or_before`]: a piece starts at its marker or under a tick before it, so
/// its hit's attack stays whole; a marker in the clip's first tick makes no cut, two on one tick
/// cut once), but for those [`Kept`] leaves uncut. The markers are the sound's slice markers,
/// placed by hand and found alike
/// ([`SoundEdits::slice_markers`](crate::project::SoundEdits::slice_markers)). A marker is a frame of the sound: a clip not stretched plays it at that
/// frame of its window, a stretched one at the frame [`warp::out_of_source`] gives through its
/// warp markers, else on the straight line from (0, 0) to (S, T) (S the sound's frames as
/// `frames` gives them; a stretched clip whose sound's length is not known is passed over).
/// Refused as [`chop`] is.
pub fn at_markers(
    project: &Project,
    ids: &BTreeSet<ClipId>,
    frames: impl Fn(ChannelId) -> Option<u64>,
) -> Result<MarkerSplit, SplitRefused> {
    let mut split = MarkerSplit {
        cut: None,
        markers: 0,
        inside: 0,
        inside_fades: 0,
        too_close: 0,
        on_a_cut: 0,
    };
    let mut cuts = BTreeMap::new();
    for &id in ids {
        let Some(clip) = project.playlist.clips.get(&id) else {
            continue;
        };
        let Some(channel) = clip.audio_channel() else {
            continue;
        };
        let Some(sound) = project.channels.get(&channel) else {
            continue;
        };
        let markers = sound.edits.slice_markers();
        split.markers += markers.len();
        let ticks = marker_ticks(project, id, clip, &markers, frames(channel));
        split.inside += ticks.len();
        let kept = Kept::of(project, clip, ticks, frames(channel));
        split.inside_fades += kept.inside_fades;
        split.too_close += kept.too_close;
        split.on_a_cut += kept.on_a_cut;
        let ticks = kept.ticks(id)?;
        if !ticks.is_empty() {
            cuts.insert(id, ticks);
        }
    }
    split.cut = at_ticks(project, &cuts)?;
    Ok(split)
}

/// The tick audio clip `id` (`clip`) is cut at for each of `markers` (frames of its sound,
/// `frames` long when known) that it plays strictly inside, in the markers' order.
fn marker_ticks(
    project: &Project,
    id: ClipId,
    clip: &Clip,
    markers: &[u64],
    frames: Option<u64>,
) -> Vec<Ticks> {
    let ClipItem::Audio {
        frame_offset,
        stretch,
        ..
    } = clip.item
    else {
        return Vec::new();
    };
    let sample =
        |at: Ticks| time::tick_to_sample(at, project.sample_rate, project.tempo, project.ppq);
    let (Some(start), Some(end)) = (sample(clip.start), sample(clip.end())) else {
        return Vec::new();
    };
    let played = end.saturating_sub(start);
    // The frame of what the clip plays (its stretched file, when stretched) the marker plays at.
    let file_frame = |marker: u64| match (stretch, project.playlist.warps.get(&id)) {
        (None, _) => Some(marker),
        (Some(stretch), Some(warp)) => Some(warp::out_of_source(
            &warp.markers,
            warp.source_frames,
            stretch.frames,
            marker,
        )),
        (Some(stretch), None) => Some(warp::out_of_source(&[], frames?, stretch.frames, marker)),
    };
    markers
        .iter()
        .filter_map(|&marker| {
            let at = file_frame(marker)?.checked_sub(frame_offset)?;
            let song = start.checked_add(at).filter(|_| 0 < at && at < played)?;
            time::last_tick_at_or_before(song, project.sample_rate, project.tempo, project.ppq)
        })
        .collect()
}

/// The cuts one audio clip keeps of the ticks offered it in order, and those it leaves uncut
/// and counts: a tick that is the clip's start tick or the tick of the cut kept before it is on
/// a cut (that line is cut already); a tick strictly inside the clip's fade in or fade out (fewer frames from its start
/// than its fade in, or from its end than its fade out) is inside a fade; one fewer than the
/// declick's frames ([`declick_frames`]) after the cut kept before it (or after the clip's start,
/// when that cuts into the sound: a frame offset past 0), or before the clip's end when that
/// cuts into it (the clip stops before the last frame of what it plays: the stretched file's, else
/// the sound's, counted as cutting while that length is not known), or otherwise not strictly
/// inside the clip, is too close. Ticks past the cap's are counted only, not kept: the refusal says how many
/// pieces the cut would have made.
#[derive(Debug, Default)]
struct Kept {
    ticks: Vec<Ticks>,
    more: usize,
    inside_fades: usize,
    too_close: usize,
    on_a_cut: usize,
}

impl Kept {
    /// `ticks` (in order) as audio clip `clip` keeps them, `frames` its sound's length when
    /// known; nothing kept for a clip that is no audio clip or no sample places.
    fn of(
        project: &Project,
        clip: &Clip,
        ticks: impl IntoIterator<Item = Ticks>,
        frames: Option<u64>,
    ) -> Self {
        let mut kept = Self::default();
        let ClipItem::Audio {
            frame_offset,
            fade_in,
            fade_out,
            stretch,
            ..
        } = clip.item
        else {
            return kept;
        };
        let sample =
            |at: Ticks| time::tick_to_sample(at, project.sample_rate, project.tempo, project.ppq);
        let (Some(start), Some(end)) = (sample(clip.start), sample(clip.end())) else {
            return kept;
        };
        let declick = declick_frames(project.sample_rate);
        let plays = stretch.map(|stretch| stretch.frames).or(frames);
        let played = end.saturating_sub(start);
        let end_cuts = plays.is_none_or(|plays| frame_offset.saturating_add(played) < plays);
        // The frame the next cut keeps the declick from: the last cut kept, else a start that
        // cuts into the sound.
        let mut last = (frame_offset > 0).then_some(start);
        let mut last_tick = None;
        for tick in ticks {
            if tick == clip.start || last_tick == Some(tick) {
                kept.on_a_cut += 1;
                continue;
            }
            let inside = clip.start < tick && tick < clip.end();
            let Some(at) = sample(tick).filter(|_| inside) else {
                kept.too_close += 1;
                continue;
            };
            let (from_start, to_end) = (at.saturating_sub(start), end.saturating_sub(at));
            if from_start < fade_in || to_end < fade_out {
                kept.inside_fades += 1;
            } else if last.is_some_and(|last| at.saturating_sub(last) < declick)
                || (end_cuts && to_end < declick)
            {
                kept.too_close += 1;
            } else {
                last = Some(at);
                last_tick = Some(tick);
                if kept.ticks.len() < MAX_CHOP_PIECES {
                    kept.ticks.push(tick);
                } else {
                    kept.more += 1;
                }
            }
        }
        kept
    }

    /// The ticks kept, refused for clip `clip` when they would cut it into more than
    /// [`MAX_CHOP_PIECES`] pieces.
    fn ticks(self, clip: ClipId) -> Result<Vec<Ticks>, SplitRefused> {
        if self.ticks.len() == MAX_CHOP_PIECES {
            let pieces = self.ticks.len() + self.more + 1;
            return Err(SplitRefused::TooManyPieces { clip, pieces });
        }
        Ok(self.ticks)
    }
}

/// The one step that cuts each clip of `cuts` at its ticks, each strictly inside it (any other
/// tick is passed over, and a clip with none is left alone): the first pieces resized, then the
/// later ones placed from `next_clip_id` in the order of the cut clips' IDs and then their ticks,
/// then their warp markers. Refused when the song would hold more than [`MAX_AUDIO_CLIPS`] audio
/// clips; `Ok(None)` when no clip is cut.
pub fn at_ticks(
    project: &Project,
    cuts: &BTreeMap<ClipId, Vec<Ticks>>,
) -> Result<Option<Cut>, SplitRefused> {
    let mut edits = Vec::new();
    let mut pieces = Vec::new();
    let mut marked = Vec::new();
    let mut cut = BTreeSet::new();
    for (&id, ticks) in cuts {
        let Some(clip) = project.playlist.clips.get(&id) else {
            continue;
        };
        let mut ticks: Vec<Ticks> = ticks
            .iter()
            .copied()
            .filter(|&tick| clip.start < tick && tick < clip.end())
            .collect();
        ticks.sort_unstable();
        ticks.dedup();
        let Some(later) = later_pieces(project, clip, &ticks) else {
            continue;
        };
        edits.push(Edit::ResizeClip {
            id,
            length: Ticks(ticks[0].0 - clip.start.0),
        });
        if let ClipItem::Audio {
            fade_in, fade_out, ..
        } = clip.item
        {
            // The stored fade in stays whole, even past the first piece's end (the render's
            // min(1, k / N) holds it), so an undo and the generators' rule agree.
            if fade_out > 0 {
                edits.push(Edit::RestoreClipFades {
                    clip: id,
                    fade_in,
                    fade_out: 0,
                });
            }
        }
        let warp = project.playlist.warps.get(&id);
        marked.extend(iter::repeat_n(warp.cloned(), later.len()));
        pieces.extend(later);
        cut.insert(id);
    }
    if pieces.is_empty() {
        return Ok(None);
    }
    let audio = |clips: &mut dyn Iterator<Item = &Clip>| {
        clips.filter(|clip| clip.audio_channel().is_some()).count()
    };
    let held = audio(&mut project.playlist.clips.values());
    if held + audio(&mut pieces.iter()) > MAX_AUDIO_CLIPS {
        return Err(SplitRefused::TooManyAudioClips);
    }
    let first = project.playlist.next_clip_id;
    // IDs past u32's end are left out here; the placing edit refuses them.
    let added: BTreeSet<ClipId> = (0..pieces.len())
        .filter_map(|k| first.0.checked_add(u32::try_from(k).ok()?))
        .map(ClipId)
        .collect();
    edits.push(Edit::PlaceClips {
        first,
        clips: pieces,
    });
    let warps = added
        .iter()
        .zip(marked)
        .filter_map(|(&clip, warp)| Some((clip, warp?)));
    edits.extend(warps.map(|(clip, warp)| Edit::SetClipWarp {
        clip,
        warp: Some(warp),
    }));
    Ok(Some(Cut {
        edit: Edit::Transaction(edits),
        cut,
        added,
    }))
}

/// The pieces of `clip` after its first, cut at `ticks` (sorted, each strictly inside it): each
/// from its tick to the next or the clip's end. `None` when there is no tick, or an audio piece's
/// frame offset would not fit (or a tick no sample: past the song's longest).
fn later_pieces(project: &Project, clip: &Clip, ticks: &[Ticks]) -> Option<Vec<Clip>> {
    let sample =
        |at: Ticks| time::tick_to_sample(at, project.sample_rate, project.tempo, project.ppq);
    let start = sample(clip.start)?;
    let last = ticks.len().checked_sub(1)?;
    let ends = ticks.iter().skip(1).copied().chain([clip.end()]);
    let mut pieces = Vec::with_capacity(ticks.len());
    for (index, (&from, to)) in ticks.iter().zip(ends).enumerate() {
        let mut piece = Clip {
            start: from,
            length: Ticks(to.0 - from.0),
            ..clip.clone()
        };
        match &mut piece.item {
            ClipItem::Audio {
                frame_offset,
                fade_in,
                fade_out,
                ..
            } => {
                let moved = sample(from)?.checked_sub(start)?;
                *frame_offset = frame_offset.checked_add(moved)?;
                *fade_in = 0;
                if index < last {
                    *fade_out = 0;
                }
            }
            ClipItem::Pattern { .. } | ClipItem::Automation { .. } => {
                piece.offset = Ticks(clip.offset.0.saturating_add(from.0 - clip.start.0));
            }
        }
        pieces.push(piece);
    }
    Some(pieces)
}
