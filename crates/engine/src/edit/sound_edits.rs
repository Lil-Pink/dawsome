//! A sound's edits as the sample editor makes them: [`Edit::SetChannelEdits`] itself, and the
//! edits that one step makes of an op appended to a channel's list ([`append`]), of the list
//! taken back to the file ([`revert`]), of its slice markers added, moved, removed or cleared
//! ([`add_marker`], [`move_marker`], [`remove_marker`], [`clear_markers`]) and of those Find hits
//! places ([`find_hits`], [`clear_found_hits`]; a found marker moved becomes a hand-placed one,
//! the marker edits reading both lists). An op that
//! changes the sound's length (a crop, a delete) moves every audio clip of the channel by its
//! frame map in the same transaction, so each keeps playing the audio it played; a stretched
//! clip keeps its ratio. Every op carries the slice markers by its frame map. Pure, as
//! `takes.rs` is: the caller says how many frames the sound has, which the document does not
//! hold (media knows it).

use std::collections::BTreeMap;
use std::mem;

use super::{channel_mut, Applied, Edit, EditError};
use crate::dsp::edits::marker_snap_reach;
use crate::project::{
    declick_frames, ChannelId, Clip, ClipItem, ClipStretch, EditsSource, FoundHits, Project,
    SoundEdits, SoundOp, MAX_SENSITIVITY, MAX_SLICE_MARKERS,
};

/// Gives `channel` the edit list `edits`; the inverse gives it the list it had. Refused for a
/// channel that plays no file of its own and for a list no sound can hold.
pub(super) fn set(
    project: &mut Project,
    channel: ChannelId,
    edits: SoundEdits,
) -> Result<Applied, EditError> {
    let warped =
        project.playlist.warps.keys().any(|id| {
            project.playlist.clips.get(id).and_then(Clip::audio_channel) == Some(channel)
        });
    let shown = channel_mut(project, channel)?;
    if !shown.plays_a_file() {
        return Err(EditError::NoSoundFile(channel.0));
    }
    // Why refused rather than the markers moved: markers pin frames of the sound, and carrying
    // them through a crop or a delete is a feature of its own. A sound's length follows from its
    // crops and deletes alone, in order (every other op keeps the length and the frames' places),
    // so a list with the same ones leaves the markers where they were.
    if warped && length_ops(&shown.edits) != length_ops(&edits) {
        return Err(EditError::WarpedSoundLength(channel.0));
    }
    let old = mem::replace(&mut shown.edits, edits);
    if let Some(problem) = shown.edits_problem() {
        shown.edits = old;
        return Err(problem.into());
    }
    Ok(Applied::channel(
        Edit::SetChannelEdits {
            channel,
            edits: old,
        },
        channel,
    ))
}

/// The ops of `edits` that change the sound's length, in order.
fn length_ops(edits: &SoundEdits) -> Vec<&SoundOp> {
    edits
        .ops
        .iter()
        .filter(|op| matches!(op, SoundOp::Crop { .. } | SoundOp::Delete { .. }))
        .collect()
}

/// The one step that appends `op` to `channel`'s list, its sound `frames` frames long as the
/// list leaves it now (a first op keeping that length and the project's rate as the list's
/// source): [`Edit::SetChannelEdits`] with the longer list, and when the op changes
/// the length, a transaction of it first (so it names the step) and then a
/// [`Edit::TrimAudioClip`] or [`Edit::SetClipStretch`] for every clip of the channel whose
/// window moves. Refused for a channel that plays no file of its own and for a delete that
/// would leave no frame.
pub fn append(
    project: &Project,
    channel: ChannelId,
    op: SoundOp,
    frames: u64,
) -> Result<Edit, EditError> {
    let shown = project
        .channels
        .get(&channel)
        .ok_or(EditError::UnknownChannel(channel.0))?;
    if !shown.plays_a_file() {
        return Err(EditError::NoSoundFile(channel.0));
    }
    let after = op.frames_after(frames);
    if after == 0 && frames > 0 {
        return Err(EditError::NoFramesLeft(channel.0));
    }
    // The first op keeps what it found: the sound's length and the project's rate then, which
    // tell a file changed on disk since.
    let mut edits = shown.edits.with(op, frames);
    if shown.edits.is_empty() {
        edits.source = Some(EditsSource {
            frames,
            rate: project.sample_rate,
        });
    }
    let set = Edit::SetChannelEdits { channel, edits };
    let moved = moved_clips(project, channel, |clip| {
        clip.step(frames, after, |frame| op.map_frame(frames, frame))
    });
    Ok(one_step(set, moved))
}

/// The one step that takes `channel`'s list back to no op, the file as it is, `frames` frames
/// long: every clip of the channel moved back through the list's crops and deletes, last first,
/// so it plays the audio it played where the file holds it (a frame a delete closed up on going
/// back to the first frame after the ones it took out), and its slice markers likewise
/// ([`SoundOp::unmap_marker`]); a marker an op dropped stays dropped, and the undo gives it back.
pub fn revert(project: &Project, channel: ChannelId, frames: u64) -> Result<Edit, EditError> {
    let shown = project
        .channels
        .get(&channel)
        .ok_or(EditError::UnknownChannel(channel.0))?;
    if !shown.plays_a_file() {
        return Err(EditError::NoSoundFile(channel.0));
    }
    // The sound's length before each op: lengths[i] before op i, the last after them all.
    let mut lengths = vec![frames];
    for op in &shown.edits.ops {
        let last = lengths[lengths.len() - 1];
        lengths.push(op.frames_after(last));
    }
    let back = |mut markers: Vec<u64>| {
        for (index, op) in shown.edits.ops.iter().enumerate().rev() {
            let before = lengths[index];
            let back = markers
                .iter()
                .map(|&marker| op.unmap_marker(before, marker));
            markers = SoundEdits::settled(back, before);
        }
        markers
    };
    let markers = back(shown.edits.markers.clone());
    let found_hits = shown.edits.found_hits.as_ref().map(|found| FoundHits {
        sensitivity: found.sensitivity,
        frames: SoundEdits::apart(back(found.frames.clone()), &markers),
    });
    let set = Edit::SetChannelEdits {
        channel,
        edits: SoundEdits {
            markers,
            found_hits,
            ..SoundEdits::default()
        },
    };
    let moved = moved_clips(project, channel, |mut clip| {
        for (index, op) in shown.edits.ops.iter().enumerate().rev() {
            let (before, after) = (lengths[index], lengths[index + 1]);
            clip = clip.step(after, before, |frame| op.unmap_frame(before, frame));
        }
        clip
    });
    Ok(one_step(set, moved))
}

/// The one step that adds a slice marker at frame `frame` of `channel`'s sound, `frames` frames
/// long as its list leaves it. Refused for a frame not strictly inside the sound, for one marked
/// already (by hand or found), and while the sound holds [`MAX_SLICE_MARKERS`] of both.
pub fn add_marker(
    project: &Project,
    channel: ChannelId,
    frame: u64,
    frames: u64,
) -> Result<Edit, EditError> {
    let edits = file_edits(project, channel)?;
    inside(channel, frame, frames)?;
    if marks(edits, frame) {
        return Err(EditError::MarkerExists {
            channel: channel.0,
            frame,
        });
    }
    if edits.markers.len() + edits.found_frames().len() >= MAX_SLICE_MARKERS {
        return Err(EditError::TooManyMarkers { channel: channel.0 });
    }
    let markers = edits.markers.iter().copied().chain([frame]);
    Ok(marked(channel, edits, markers, edits.found_hits.clone()))
}

/// The one step that moves `channel`'s slice marker at frame `from` to frame `to`, its sound
/// `frames` frames long: a found one becomes a hand-placed one there (taken from the found list,
/// what Find hits found at it kept). Refused when no marker is at `from`, when `to` is where it
/// is already, not strictly inside the sound, or another marker's.
pub fn move_marker(
    project: &Project,
    channel: ChannelId,
    from: u64,
    to: u64,
    frames: u64,
) -> Result<Edit, EditError> {
    let edits = file_edits(project, channel)?;
    held(channel, edits, from)?;
    if from == to {
        return Err(EditError::NothingToChange);
    }
    inside(channel, to, frames)?;
    if marks(edits, to) {
        return Err(EditError::MarkerExists {
            channel: channel.0,
            frame: to,
        });
    }
    let kept = edits
        .markers
        .iter()
        .copied()
        .filter(|&marker| marker != from);
    Ok(marked(
        channel,
        edits,
        kept.chain([to]),
        without(edits, from),
    ))
}

/// The one step that removes `channel`'s slice marker at frame `frame`, placed by hand or found.
/// Refused when there is none there.
pub fn remove_marker(project: &Project, channel: ChannelId, frame: u64) -> Result<Edit, EditError> {
    let edits = file_edits(project, channel)?;
    held(channel, edits, frame)?;
    let kept = edits
        .markers
        .iter()
        .copied()
        .filter(|&marker| marker != frame);
    Ok(marked(channel, edits, kept, without(edits, frame)))
}

/// The one step that removes every slice marker of `channel`'s sound, placed by hand and found
/// (what Find hits found goes with them). Refused when it has neither.
pub fn clear_markers(project: &Project, channel: ChannelId) -> Result<Edit, EditError> {
    let edits = file_edits(project, channel)?;
    if edits.markers.is_empty() && edits.found_hits.is_none() {
        return Err(EditError::NothingToChange);
    }
    Ok(marked(channel, edits, [], None))
}

/// What Find hits keeps of the hits it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The found slice markers kept, sorted.
    pub frames: Vec<u64>,
    /// How many there were before the cap: hits on frames of their own, at least the declick's
    /// 2 ms from the sound's start and end and clear of the hand-placed markers' reach.
    pub found: usize,
}

impl Found {
    /// Whether the cap left some out: more were found than kept.
    pub fn capped(&self) -> bool {
        self.found > self.frames.len()
    }
}

/// The found slice markers of `hits` (each a frame, snapped already, and its strength) on a
/// sound of `frames` frames at `rate` whose hand-placed markers are `hand` (sorted): two hits on
/// one frame are one (the stronger strength kept); a frame closer than the declick's 2 ms
/// ([`declick_frames`]) to the sound's start or end, or within the snap's reach
/// ([`marker_snap_reach`]) of a hand-placed marker (whose marker stands for it), is passed over;
/// past [`MAX_SLICE_MARKERS`] less the hand's, the strongest are kept, the earlier of equal
/// strength. Known answers: `gen_p42_expected.py`'s "found".
///
/// The edge rule lives here, the one place Find hits' hits become markers and the sound's
/// length is known, and nowhere else: a piece cut there would be under the declick's length,
/// which Split at markers passes over anyway (`<`, as its keeper compares, so a hit exactly 2 ms
/// in stays). An op carries found markers as it carries the hand's, wherever they land.
pub fn found_markers(
    hits: impl IntoIterator<Item = (u64, f64)>,
    hand: &[u64],
    rate: u32,
    frames: u64,
) -> Found {
    let reach = marker_snap_reach(rate);
    // At least 1: a frame on the sound's start or end is no slice whatever the rate.
    let edge = declick_frames(rate).max(1);
    let mut strongest: BTreeMap<u64, f64> = BTreeMap::new();
    for (frame, strength) in hits {
        strongest
            .entry(frame)
            .and_modify(|kept| *kept = kept.max(strength))
            .or_insert(strength);
    }
    let near_hand = |frame: u64| {
        let from = hand.partition_point(|&marker| marker < frame.saturating_sub(reach));
        hand.get(from)
            .is_some_and(|&marker| marker <= frame.saturating_add(reach))
    };
    let mut left: Vec<(u64, f64)> = strongest
        .into_iter()
        .filter(|&(frame, _)| {
            edge <= frame && frames.saturating_sub(frame) >= edge && !near_hand(frame)
        })
        .collect();
    let found = left.len();
    let room = MAX_SLICE_MARKERS.saturating_sub(hand.len());
    if left.len() > room {
        left.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        left.truncate(room);
        left.sort_unstable_by_key(|&(frame, _)| frame);
    }
    Found {
        frames: left.into_iter().map(|(frame, _)| frame).collect(),
        found,
    }
}

/// The one step Find hits makes at `sensitivity` ("Find hits"): `channel`'s found slice markers
/// replaced by those [`found_markers`] keeps of `hits` on its sound, `frames` frames long at the
/// project's rate, the hand-placed ones untouched; with what it kept. Refused for a channel that
/// plays no file of its own and for a sensitivity past [`MAX_SENSITIVITY`].
pub fn find_hits(
    project: &Project,
    channel: ChannelId,
    sensitivity: u8,
    hits: impl IntoIterator<Item = (u64, f64)>,
    frames: u64,
) -> Result<(Edit, Found), EditError> {
    let edits = file_edits(project, channel)?;
    if sensitivity > MAX_SENSITIVITY {
        return Err(EditError::SensitivityOutOfRange(sensitivity));
    }
    let found = found_markers(hits, &edits.markers, project.sample_rate, frames);
    let found_hits = Some(FoundHits {
        sensitivity,
        frames: found.frames.clone(),
    });
    let markers = edits.markers.iter().copied();
    Ok((marked(channel, edits, markers, found_hits), found))
}

/// The one step that takes away what Find hits found on `channel`'s sound ("Clear found hits"):
/// its found slice markers and the sensitivity, the hand-placed ones kept. Refused when Find
/// hits has not run on it.
pub fn clear_found_hits(project: &Project, channel: ChannelId) -> Result<Edit, EditError> {
    let edits = file_edits(project, channel)?;
    if edits.found_hits.is_none() {
        return Err(EditError::NothingToChange);
    }
    Ok(marked(channel, edits, edits.markers.iter().copied(), None))
}

/// Whether `frame` is a slice marker of `edits`, placed by hand or found.
fn marks(edits: &SoundEdits, frame: u64) -> bool {
    edits.markers.binary_search(&frame).is_ok()
        || edits.found_frames().binary_search(&frame).is_ok()
}

/// What Find hits found on `edits`, less the found marker at `frame` (if it is one).
fn without(edits: &SoundEdits, frame: u64) -> Option<FoundHits> {
    edits.found_hits.as_ref().map(|found| FoundHits {
        sensitivity: found.sensitivity,
        frames: found
            .frames
            .iter()
            .copied()
            .filter(|&marker| marker != frame)
            .collect(),
    })
}

/// The edit list of `channel`, a channel that plays a file of its own.
fn file_edits(project: &Project, channel: ChannelId) -> Result<&SoundEdits, EditError> {
    let shown = project
        .channels
        .get(&channel)
        .ok_or(EditError::UnknownChannel(channel.0))?;
    if !shown.plays_a_file() {
        return Err(EditError::NoSoundFile(channel.0));
    }
    Ok(&shown.edits)
}

/// Refuses a marker at `frame` unless it lies strictly inside a sound of `frames` frames.
fn inside(channel: ChannelId, frame: u64, frames: u64) -> Result<(), EditError> {
    if 0 < frame && frame < frames {
        Ok(())
    } else {
        Err(EditError::MarkerOutOfRange {
            channel: channel.0,
            frame,
            frames,
        })
    }
}

/// Refuses a marker edit at `frame` when `edits` holds no marker there, by hand or found.
fn held(channel: ChannelId, edits: &SoundEdits, frame: u64) -> Result<(), EditError> {
    if marks(edits, frame) {
        Ok(())
    } else {
        Err(EditError::NoMarker {
            channel: channel.0,
            frame,
        })
    }
}

/// [`Edit::SetChannelEdits`] with `edits`' ops and what they found, `markers` (each already
/// checked against the sound) sorted, and `found_hits`, less any frame `markers` holds.
fn marked(
    channel: ChannelId,
    edits: &SoundEdits,
    markers: impl IntoIterator<Item = u64>,
    found_hits: Option<FoundHits>,
) -> Edit {
    let markers = SoundEdits::settled(markers, u64::MAX);
    let found_hits = found_hits.map(|found| FoundHits {
        sensitivity: found.sensitivity,
        frames: SoundEdits::apart(found.frames, &markers),
    });
    Edit::SetChannelEdits {
        channel,
        edits: SoundEdits {
            ops: edits.ops.clone(),
            source: edits.source,
            markers,
            found_hits,
        },
    }
}

/// `set` alone, or a transaction of it and then `moved`.
fn one_step(set: Edit, moved: Vec<Edit>) -> Edit {
    if moved.is_empty() {
        set
    } else {
        Edit::Transaction([set].into_iter().chain(moved).collect())
    }
}

/// An audio clip's window onto its channel's sound: where it starts and how it is stretched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    frame_offset: u64,
    stretch: Option<ClipStretch>,
}

impl Window {
    /// The window on a sound of `before` frames that becomes one of `after` frames, a frame of
    /// it moving as `map` says: the offset mapped; a stretched clip's offset (stretched frames)
    /// taken to its sound's frame first (floor) and back after (floor), its length made
    /// `frames × after / before`, half up, at least 1, so its ratio stays.
    fn step(self, before: u64, after: u64, map: impl Fn(u64) -> u64) -> Self {
        if before == after {
            return Self {
                frame_offset: map(self.frame_offset),
                ..self
            };
        }
        let Some(stretch) = self.stretch else {
            return Self {
                frame_offset: map(self.frame_offset),
                ..self
            };
        };
        let (total, before, after) = (
            u128::from(stretch.frames),
            u128::from(before),
            u128::from(after),
        );
        let frames = ((2 * total * after + before) / (2 * before)).max(1);
        let source = u128::from(self.frame_offset) * before / total;
        let mapped = u128::from(map(u64::try_from(source).unwrap_or(u64::MAX)));
        let offset = mapped * frames / after.max(1);
        Self {
            frame_offset: u64::try_from(offset).unwrap_or(u64::MAX),
            stretch: Some(ClipStretch {
                frames: u64::try_from(frames).unwrap_or(u64::MAX),
                ..stretch
            }),
        }
    }
}

/// The edits that move every audio clip of `channel` whose window `step` changes, in clip
/// order: a [`Edit::TrimAudioClip`] for a clip not stretched, a [`Edit::SetClipStretch`] for one
/// that is. Each clip keeps its start and its length in ticks.
fn moved_clips(
    project: &Project,
    channel: ChannelId,
    step: impl Fn(Window) -> Window,
) -> Vec<Edit> {
    let mut moved = Vec::new();
    for (&id, clip) in &project.playlist.clips {
        let ClipItem::Audio {
            channel: played,
            frame_offset,
            stretch,
            ..
        } = clip.item
        else {
            continue;
        };
        if played != channel {
            continue;
        }
        let window = Window {
            frame_offset,
            stretch,
        };
        let new = step(window);
        if new == window {
            continue;
        }
        moved.push(match new.stretch {
            None => Edit::TrimAudioClip {
                clip: id,
                start: clip.start,
                length: clip.length,
                frame_offset: new.frame_offset,
            },
            Some(_) => Edit::SetClipStretch {
                clip: id,
                stretch: new.stretch,
                frame_offset: new.frame_offset,
                length: clip.length,
            },
        });
    }
    moved
}
