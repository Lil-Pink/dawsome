//! Slice to keys: the one step that makes a sound's slices playable from keys. A new sampler
//! channel "<name> slices" of the same file, with the sound's edit list whole (its ops and both
//! lists of slice markers), the source's volume and pan, and its keys playing the slices
//! ([`SliceMode::Keys`]) one at a time (cut itself); a new pattern "<name> slices" with one note
//! per slice on its key, at the tick its first frame lands on, so the pattern plays the sound
//! back slice by slice; opened from an audio clip, one clip of that pattern where the clip
//! starts, on the first track below it with room. The source channel is untouched. Pure, as
//! `sound_edits.rs` is: the caller says how many frames the sound has (media knows).
//!
//! Why the source's volume and pan rather than a new channel's: the slices are the source's
//! sound, played back, and the pattern's notes are at full velocity, so the pattern sounds as
//! the source did (an audio clip plays its sound at its channel's volume, unscaled).
//!
//! Known answers: `tests/fixtures/gen_p43_expected.py`.

use super::takes::bars_holding;
use super::{Edit, EditError};
use crate::dsp::instrument::{FIRST_SLICE_KEY, SLICE_KEYS};
use crate::project::{
    ChannelId, Clip, ClipId, Note, Project, SliceMode, Sound, TrackId, MAX_PATTERNS,
};
use crate::time::{self, Ticks};

/// The notes' velocity: full, so each slice plays at the level of the sound.
const SLICE_VELOCITY: f32 = 1.0;

/// The first frame of each slice of a sound of `frames` frames with these slice markers: 0, then
/// each marker strictly inside the sound, in order.
pub fn slice_starts(markers: &[u64], frames: u64) -> Vec<u64> {
    std::iter::once(0)
        .chain(
            markers
                .iter()
                .copied()
                .filter(|&marker| 0 < marker && marker < frames),
        )
        .collect()
}

/// The step Slice to keys makes of `channel`'s sound, `frames` frames long as its list leaves
/// it, opened from the audio clip `clip` (none: from the channel): one transaction of the
/// channel's add and settings, the pattern's add and notes, and the clip's place (a track added
/// first when no track below the clip's has room). Refused for a channel that plays no file of
/// its own, a sound with no slice marker inside it and one of more than [`SLICE_KEYS`] slices.
///
/// The notes' ticks are the slices' times in the sound at speed 1 at the project's tempo, from
/// slice 0: a stretched or warped clip's own timing is not followed.
pub fn slice_to_keys(
    project: &Project,
    channel: ChannelId,
    frames: u64,
    clip: Option<ClipId>,
) -> Result<Edit, EditError> {
    let source = project
        .channels
        .get(&channel)
        .ok_or(EditError::UnknownChannel(channel.0))?;
    if !source.plays_a_file() {
        return Err(EditError::NoSoundFile(channel.0));
    }
    let starts = slice_starts(&source.edits.slice_markers(), frames);
    if starts.len() < 2 {
        return Err(EditError::NoSliceMarkers(channel.0));
    }
    if starts.len() > SLICE_KEYS {
        return Err(EditError::TooManySlices(starts.len()));
    }
    if project.patterns.len() >= MAX_PATTERNS {
        return Err(EditError::TooManyPatterns);
    }
    let id = project.next_channel_id;
    let name = format!("{} slices", source.name);
    let tick_at = |frame: u64| {
        time::last_tick_at_or_before(frame, project.sample_rate, project.tempo, project.ppq)
            .ok_or(EditError::SlicesPastTheEnd)
    };
    let ticks = starts
        .iter()
        .map(|&start| tick_at(start))
        .collect::<Result<Vec<Ticks>, EditError>>()?;
    let end = tick_at(frames)?;
    let step = Ticks(i64::from(project.ppq / 4));
    let notes: Vec<Note> = ticks
        .iter()
        .enumerate()
        .map(|(index, &tick)| {
            let length = match ticks.get(index + 1) {
                Some(next) => Ticks(next.0 - tick.0),
                None => Ticks((end.0 - tick.0).max(step.0)),
            };
            Note {
                channel: id,
                start: tick,
                length,
                velocity: SLICE_VELOCITY,
                // At most 64 slices: keys 60 to 123.
                key: FIRST_SLICE_KEY + u8::try_from(index).unwrap_or(u8::MAX - FIRST_SLICE_KEY),
            }
        })
        .collect();
    let reach = notes
        .iter()
        .map(|note| note.start.0 + note.length.0)
        .max()
        .unwrap_or(0);
    let bar = project.time_signature.bar_ticks(project.ppq);
    let bars = bars_holding(Ticks(reach), bar);
    let pattern = project
        .next_pattern_id()
        .ok_or(EditError::PatternIdsExhausted)?;
    let sound = Sound {
        cut_itself: true,
        slices: SliceMode::Keys,
        ..Sound::default()
    };
    let mut edits = vec![
        Edit::AddSamplerChannel {
            id,
            name: name.clone(),
            sample: source.sample.clone(),
        },
        Edit::SetChannelVolume {
            channel: id,
            value: source.volume,
        },
        Edit::SetChannelPan {
            channel: id,
            value: source.pan,
        },
        Edit::RouteChannel {
            channel: id,
            insert: source.insert,
        },
        Edit::SetChannelSound { channel: id, sound },
        Edit::SetChannelEdits {
            channel: id,
            edits: source.edits.clone(),
        },
        Edit::AddPattern {
            id: pattern,
            name,
            bars,
            copied_from: None,
        },
        Edit::ReplaceNotes {
            pattern,
            remove: Vec::new(),
            add: notes,
        },
    ];
    if let Some(clip) = clip {
        let placed = project
            .playlist
            .clips
            .get(&clip)
            .ok_or(EditError::UnknownClip(clip.0))?;
        let length = project.time_signature.bars_to_ticks(bars, project.ppq);
        let start = placed.start;
        let end = Ticks(start.0 + length.0);
        let track = match track_below(project, placed.track, start, end) {
            Some(track) => track,
            None => {
                let added = project.playlist.next_track_id;
                edits.push(Edit::AddTrack {
                    id: added,
                    name: format!("Track {}", added.0),
                });
                added
            }
        };
        edits.push(Edit::PlaceClips {
            first: project.playlist.next_clip_id,
            clips: vec![Clip::of_pattern(pattern, track, start, length)],
        });
    }
    Ok(Edit::Transaction(edits))
}

/// The first track below `track`, in track order, that holds no clip over `start..end`.
fn track_below(project: &Project, track: TrackId, start: Ticks, end: Ticks) -> Option<TrackId> {
    project
        .playlist
        .tracks
        .keys()
        .copied()
        .skip_while(|&id| id != track)
        .skip(1)
        .find(|&below| {
            !project
                .playlist
                .clips
                .values()
                .any(|clip| clip.track == below && clip.start < end && clip.end() > start)
        })
}
