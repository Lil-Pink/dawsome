//! A sound's edits: the ordered list of operations a sampler's or an audio channel's sound file
//! plays through (crop, delete, silence, fades, gain, normalize, reverse), so a sound is shaped
//! while its file stays as it is. Positions are frames at the project's rate (as a clip's
//! `frame_offset` is) in the sound as the ops before leave it; gains are whole hundredths of a
//! dB, so a list is exact data that orders and hashes, a cache key as it is.
//! [`crate::dsp::edits`] applies a list to a sound's frames.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// The most ops one sound's list holds.
pub const MAX_SOUND_EDITS: usize = 1000;

/// A gain op's range, in hundredths of a dB: −48 dB to +24 dB.
pub const EDIT_GAIN_RANGE: RangeInclusive<i32> = -4800..=2400;

/// Where a normalize puts the loudest value, in hundredths of a dB: −48 dB to full scale.
pub const NORMALIZE_RANGE: RangeInclusive<i32> = -4800..=0;

/// The most slice markers one sound holds, placed by hand and found together.
pub const MAX_SLICE_MARKERS: usize = 256;

/// The highest sensitivity Find hits takes (0 finds the fewest hits, this the most).
pub const MAX_SENSITIVITY: u8 = 100;

/// The sensitivity Find hits starts at: the one the transient marks and Quantize audio use.
pub const DEFAULT_SENSITIVITY: u8 = 50;

/// A sound's edits, applied in order as an undo history replays. Written
/// `"edits":{"ops":[...],"source":{"frames":..,"rate":..},"markers":[...],"found_hits":{..}}`
/// after the channel's sound settings, only when it holds an op, a slice marker or what Find
/// hits found ([`nothing_to_write`]). An object, so what a later build keeps beside the ops has
/// a place without changing this shape; fields it does not know are read past, since none of
/// them plays (a build before `source`, `markers` or `found_hits` reads past them too: they are
/// what the list saw and where it is marked, not what it does).
///
/// Two lists are one (equal, ordered and hashed alike, one cache key) when their ops are:
/// `source` says what the file was when the list began, `markers` and `found_hits` where it is
/// marked, which change nothing that plays. Why it matters: compile keys, cache names, the waveform looks and
/// the DAWproject export all key on what plays, and a marker moved must not make the sound anew.
/// Never read the markers (or `source`) from a map key: keys compare by ops alone, so a map keeps
/// the first key it was given and a later list of the same ops finds that one, its markers too
/// (`a_map_keyed_by_lists_keeps_the_first_keys_markers`). No caller does: the compiler's sound
/// keys, media's edited cache and the waveform looks read a key's ops alone.
///
/// [`nothing_to_write`]: Self::nothing_to_write
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SoundEdits {
    #[serde(default)]
    pub ops: Vec<SoundOp>,
    /// The sound as the list's first op found it, written with that op: what tells a file
    /// changed on disk since (the sample editor says so; the ops still apply, by frame). None
    /// in a list from before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<EditsSource>,
    /// The slice markers: frames of the sound as the ops leave it where a slice begins, sorted,
    /// each once, each strictly inside the sound (its start and end are a slice's edges
    /// already), at most [`MAX_SLICE_MARKERS`]. Marks only: nothing plays them. Each op appended
    /// carries them by its frame map ([`SoundOp::map_marker`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<u64>,
    /// The slice markers Find hits placed, beside those placed by hand (`markers`), and the
    /// sensitivity it found them at: written once Find hits has run, even when it found none,
    /// so the sensitivity stays. Frames as `markers`' are, none of them also a hand-placed one;
    /// the sound's slice markers are both lists together ([`slice_markers`]).
    ///
    /// [`slice_markers`]: Self::slice_markers
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found_hits: Option<FoundHits>,
}

/// What Find hits found in a sound: the slice markers it placed and the sensitivity it found
/// them at, 0 to [`MAX_SENSITIVITY`]. Marks only, like the hand-placed markers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundHits {
    pub sensitivity: u8,
    #[serde(default)]
    pub frames: Vec<u64>,
}

/// What a sound's edit list found when its first op was made: the sound's length in `frames`
/// at `rate`, the project's rate then (the rate its frames, and the ops' positions, count in).
/// A file that is now another length at the project's rate, or a project at another rate, is
/// not the sound the ops were made on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditsSource {
    pub frames: u64,
    pub rate: u32,
}

impl PartialEq for SoundEdits {
    fn eq(&self, other: &Self) -> bool {
        self.ops == other.ops
    }
}

impl Eq for SoundEdits {}

impl Hash for SoundEdits {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ops.hash(state);
    }
}

impl PartialOrd for SoundEdits {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SoundEdits {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ops.cmp(&other.ops)
    }
}

/// One edit of a sound, over the frames `[from, to)` of the sound as the ops before it leave
/// it. A range reaching past the sound's end is cut to it, and an op wholly past it does
/// nothing, so a file that changed on disk still plays sensibly. An op or a field this build
/// does not know is refused by its name: read past, it would play the sound otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SoundOp {
    /// Keeps the range alone.
    Crop { from: u64, to: u64 },
    /// Takes the range out; the rest closes up.
    Delete { from: u64, to: u64 },
    /// Sets the range to silence, its length kept.
    Silence { from: u64, to: u64 },
    /// Rises from silence over the range: frame k of N is scaled by k/N.
    FadeIn { from: u64, to: u64 },
    /// Falls to silence over the range: frame k of N is scaled by (N − 1 − k)/N.
    FadeOut { from: u64, to: u64 },
    /// Scales the range by `centi_db` hundredths of a dB, in [`EDIT_GAIN_RANGE`].
    Gain { from: u64, to: u64, centi_db: i32 },
    /// Scales the range so its loudest value (on either side) lands on `centi_db` hundredths of
    /// a dB, in [`NORMALIZE_RANGE`]: full scale when not written. A silent range stays as it is.
    Normalize {
        from: u64,
        to: u64,
        #[serde(default, skip_serializing_if = "is_zero")]
        centi_db: i32,
    },
    /// Plays the range backwards.
    Reverse { from: u64, to: u64 },
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// The first marker of `markers` at frame 0 or not after the one before it, by its place.
fn out_of_place(markers: &[u64]) -> Option<(usize, u64)> {
    let after = |index: usize| index.checked_sub(1).map_or(0, |before| markers[before]);
    markers
        .iter()
        .enumerate()
        .find(|&(index, &frame)| frame <= after(index))
        .map(|(index, &frame)| (index, frame))
}

/// What makes a list one no sound can hold, by the op it is in (counted from 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditsProblem {
    /// More ops than [`MAX_SOUND_EDITS`].
    TooMany(usize),
    /// An op over no frames: `to` is not past `from`.
    EmptyRange { index: usize, from: u64, to: u64 },
    /// A gain or a normalize's target outside its range.
    Gain { index: usize, centi_db: i32 },
    /// More slice markers than [`MAX_SLICE_MARKERS`], placed by hand and found together.
    TooManyMarkers(usize),
    /// A slice marker at frame 0, or not after the one before it (out of order, or twice).
    MarkerOutOfPlace { index: usize, frame: u64 },
    /// A found slice marker at frame 0, or not after the one before it.
    FoundOutOfPlace { index: usize, frame: u64 },
    /// A frame that is a slice marker in both lists.
    MarkedTwice(u64),
    /// Find hits' sensitivity past [`MAX_SENSITIVITY`].
    Sensitivity(u8),
}

impl SoundOp {
    /// The frames the op names, `[from, to)`, as written.
    pub fn span(&self) -> (u64, u64) {
        match *self {
            SoundOp::Crop { from, to }
            | SoundOp::Delete { from, to }
            | SoundOp::Silence { from, to }
            | SoundOp::FadeIn { from, to }
            | SoundOp::FadeOut { from, to }
            | SoundOp::Gain { from, to, .. }
            | SoundOp::Normalize { from, to, .. }
            | SoundOp::Reverse { from, to } => (from, to),
        }
    }

    /// What an undo step of this op is called.
    pub fn name(&self) -> &'static str {
        match self {
            SoundOp::Crop { .. } => "Crop",
            SoundOp::Delete { .. } => "Delete part",
            SoundOp::Silence { .. } => "Silence",
            SoundOp::FadeIn { .. } => "Fade in",
            SoundOp::FadeOut { .. } => "Fade out",
            SoundOp::Gain { .. } => "Gain",
            SoundOp::Normalize { .. } => "Normalize",
            SoundOp::Reverse { .. } => "Reverse",
        }
    }

    /// The frames the op works on in a sound of `frames` frames: its range cut to the sound's
    /// end, empty (`lo == hi`) when the op does nothing there.
    pub fn cut(&self, frames: u64) -> (u64, u64) {
        let (from, to) = self.span();
        let (lo, hi) = (from.min(frames), to.min(frames));
        (lo, hi.max(lo))
    }

    /// The frames a sound of `frames` frames has after the op.
    pub fn frames_after(&self, frames: u64) -> u64 {
        let (lo, hi) = self.cut(frames);
        match self {
            SoundOp::Crop { .. } if lo < hi => hi - lo,
            SoundOp::Delete { .. } => frames - (hi - lo),
            _ => frames,
        }
    }

    /// Where frame `frame` of a sound of `frames` frames is after the op, so what played from
    /// there plays on from where it went: a crop moves the frames it keeps to its start (those
    /// before it to 0, those after it to its end), a delete closes the gap (the frames it takes
    /// out to where it was); every other op moves nothing.
    pub fn map_frame(&self, frames: u64, frame: u64) -> u64 {
        let (lo, hi) = self.cut(frames);
        if lo == hi {
            return frame;
        }
        match self {
            SoundOp::Crop { .. } => frame.clamp(lo, hi) - lo,
            SoundOp::Delete { .. } if frame < lo => frame,
            SoundOp::Delete { .. } => frame.max(hi) - (hi - lo),
            _ => frame,
        }
    }

    /// Where frame `frame` of the sound after the op (of `frames` frames before it) was before
    /// it: the frame [`map_frame`](Self::map_frame) takes there; for the frame a delete closed
    /// up on, the first frame after the ones it took out, whose audio plays there now.
    pub fn unmap_frame(&self, frames: u64, frame: u64) -> u64 {
        let (lo, hi) = self.cut(frames);
        if lo == hi {
            return frame;
        }
        match self {
            SoundOp::Crop { .. } => frame.saturating_add(lo),
            SoundOp::Delete { .. } if frame < lo => frame,
            SoundOp::Delete { .. } => frame.saturating_add(hi - lo),
            _ => frame,
        }
    }

    /// Where a slice marker at `marker` of a sound of `frames` frames is after the op: where
    /// [`map_frame`](Self::map_frame) takes its frame, but inside a reverse's range, where the
    /// marker mirrors to `lo + hi − marker`. Why the mirror: a marker is the edge between two
    /// frames, and a reverse turns round the frames between its range's edges, so each slice
    /// keeps its own audio. A marker it takes onto the sound's start or end is
    /// [`settled`](SoundEdits::settled) away.
    pub fn map_marker(&self, frames: u64, marker: u64) -> u64 {
        match *self {
            SoundOp::Reverse { .. } => self.mirror(frames, marker),
            _ => self.map_frame(frames, marker),
        }
    }

    /// Where a slice marker at `marker` of the sound after the op (of `frames` frames before
    /// it) was before it: [`unmap_frame`](Self::unmap_frame)'s frame, or the reverse's mirror,
    /// its own inverse.
    pub fn unmap_marker(&self, frames: u64, marker: u64) -> u64 {
        match *self {
            SoundOp::Reverse { .. } => self.mirror(frames, marker),
            _ => self.unmap_frame(frames, marker),
        }
    }

    /// `marker` mirrored about the middle of the op's range on a sound of `frames` frames, when
    /// it lies strictly inside it; else where it is.
    fn mirror(&self, frames: u64, marker: u64) -> u64 {
        let (lo, hi) = self.cut(frames);
        if lo < marker && marker < hi {
            lo + hi - marker
        } else {
            marker
        }
    }

    fn problem(&self, index: usize) -> Option<EditsProblem> {
        let (from, to) = self.span();
        if to <= from {
            return Some(EditsProblem::EmptyRange { index, from, to });
        }
        match *self {
            SoundOp::Gain { centi_db, .. } if !EDIT_GAIN_RANGE.contains(&centi_db) => {
                Some(EditsProblem::Gain { index, centi_db })
            }
            SoundOp::Normalize { centi_db, .. } if !NORMALIZE_RANGE.contains(&centi_db) => {
                Some(EditsProblem::Gain { index, centi_db })
            }
            _ => None,
        }
    }
}

impl SoundEdits {
    /// Whether the list holds no op: the sound plays its file as it is.
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// Whether the list has nothing the project file keeps: no op, no slice marker and nothing
    /// Find hits found. What decides whether a channel writes its edits, and whether a project
    /// needs [`EDITS_FORMAT_VERSION`](crate::project::EDITS_FORMAT_VERSION). Why apart from
    /// [`is_empty`](Self::is_empty): a list of markers alone plays the file as it is, but is
    /// written.
    pub fn nothing_to_write(&self) -> bool {
        self.ops.is_empty() && self.markers.is_empty() && self.found_hits.is_none()
    }

    /// Whether the two lists are the same in every field, the slice markers (both lists) and
    /// what the first op found too: what the document holds, where `==` asks only whether they
    /// play alike.
    pub fn same_document(&self, other: &Self) -> bool {
        self.ops == other.ops
            && self.source == other.source
            && self.markers == other.markers
            && self.found_hits == other.found_hits
    }

    /// The sound's slice markers, placed by hand and found together, sorted: what Split at
    /// markers cuts at and the sample editor draws. Every reader of "the sound's slice markers"
    /// reads this, so neither list is forgotten.
    pub fn slice_markers(&self) -> Vec<u64> {
        let mut all = self.markers.clone();
        all.extend_from_slice(self.found_frames());
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The slice markers Find hits placed (none before it has run).
    pub fn found_frames(&self) -> &[u64] {
        self.found_hits
            .as_ref()
            .map_or(&[], |found| found.frames.as_slice())
    }

    /// The list with `op` after its own (what it found of the sound kept), its slice markers
    /// (both lists) carried through it as [`settled`](Self::settled) says, a found one taken
    /// onto a hand-placed one dropped (the hand's stands), the sound `frames` frames long before
    /// it.
    pub fn with(&self, op: SoundOp, frames: u64) -> Self {
        let mut ops = self.ops.clone();
        ops.push(op);
        let after = op.frames_after(frames);
        let carry =
            |list: &[u64]| Self::settled(list.iter().map(|&m| op.map_marker(frames, m)), after);
        let markers = carry(&self.markers);
        let found_hits = self.found_hits.as_ref().map(|found| FoundHits {
            sensitivity: found.sensitivity,
            frames: Self::apart(carry(&found.frames), &markers),
        });
        Self {
            ops,
            source: self.source,
            markers,
            found_hits,
        }
    }

    /// `found` (sorted) less the frames `hand` (sorted) holds: where both lists would mark one
    /// frame, the hand-placed marker stands.
    pub fn apart(found: Vec<u64>, hand: &[u64]) -> Vec<u64> {
        found
            .into_iter()
            .filter(|frame| hand.binary_search(frame).is_err())
            .collect()
    }

    /// The list of `markers` a sound of `frames` frames holds: those strictly inside it, sorted,
    /// two at one frame made one. Why each op ends in it: a marker an op takes onto the sound's
    /// start or end (a crop's outside) marks an edge there is already, and two an op takes
    /// together (a delete closing up) mark one edge.
    pub fn settled(markers: impl IntoIterator<Item = u64>, frames: u64) -> Vec<u64> {
        let mut settled: Vec<u64> = markers
            .into_iter()
            .filter(|&marker| 0 < marker && marker < frames)
            .collect();
        settled.sort_unstable();
        settled.dedup();
        settled
    }

    /// Whether the sound it plays through is not the one its first op was made on: `frames`
    /// long at `rate` now, where the list found another length or rate. A list that kept
    /// nothing of it (one from before it was kept) never says so.
    pub fn file_changed(&self, frames: u64, rate: u32) -> bool {
        self.source
            .is_some_and(|source| source != EditsSource { frames, rate })
    }

    /// The first thing that makes the list one no sound can hold: too many ops, an op over no
    /// frames, a gain out of its range, too many slice markers (both lists together), a marker
    /// of either list at frame 0 or not after the one before it, a frame in both lists, Find
    /// hits' sensitivity past [`MAX_SENSITIVITY`]. (A marker past the sound's end the list
    /// cannot tell: it does not hold the sound's length; the marker edits refuse one.)
    pub fn problem(&self) -> Option<EditsProblem> {
        if self.ops.len() > MAX_SOUND_EDITS {
            return Some(EditsProblem::TooMany(self.ops.len()));
        }
        let found = self.found_frames();
        let marked = self.markers.len() + found.len();
        if marked > MAX_SLICE_MARKERS {
            return Some(EditsProblem::TooManyMarkers(marked));
        }
        if let Some(sensitivity) = self
            .found_hits
            .as_ref()
            .map(|found| found.sensitivity)
            .filter(|&sensitivity| sensitivity > MAX_SENSITIVITY)
        {
            return Some(EditsProblem::Sensitivity(sensitivity));
        }
        let mut ops = self.ops.iter().enumerate();
        ops.find_map(|(index, op)| op.problem(index))
            .or_else(|| {
                out_of_place(&self.markers)
                    .map(|(index, frame)| EditsProblem::MarkerOutOfPlace { index, frame })
            })
            .or_else(|| {
                out_of_place(found)
                    .map(|(index, frame)| EditsProblem::FoundOutOfPlace { index, frame })
            })
            .or_else(|| {
                found
                    .iter()
                    .find(|frame| self.markers.binary_search(frame).is_ok())
                    .map(|&frame| EditsProblem::MarkedTwice(frame))
            })
    }

    /// The list's ops as the project file writes them, `{"ops":[...]}`: the text a cache of
    /// what it makes is keyed by (what it found of the file is not how it plays).
    pub fn key_text(&self) -> String {
        #[derive(Serialize)]
        struct Ops<'a> {
            ops: &'a [SoundOp],
        }
        // A list of integers and names always serializes.
        serde_json::to_string(&Ops { ops: &self.ops }).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The file's shape: an object of ops, each named, its fields in order, a normalize's target
    // only when set; ops of another build refused by their names, fields beside the ops read
    // past.
    #[test]
    fn a_list_writes_its_ops_by_name_and_refuses_ones_it_does_not_know() {
        let edits = SoundEdits {
            ops: vec![
                SoundOp::Crop {
                    from: 12000,
                    to: 36000,
                },
                SoundOp::Gain {
                    from: 0,
                    to: 24000,
                    centi_db: -300,
                },
                SoundOp::Normalize {
                    from: 0,
                    to: 8,
                    centi_db: 0,
                },
                SoundOp::FadeIn { from: 0, to: 480 },
            ],
            source: None,
            markers: Vec::new(),
            found_hits: None,
        };
        let text = edits.key_text();
        assert_eq!(
            text,
            r#"{"ops":[{"crop":{"from":12000,"to":36000}},{"gain":{"from":0,"to":24000,"centi_db":-300}},{"normalize":{"from":0,"to":8}},{"fade_in":{"from":0,"to":480}}]}"#
        );
        assert_eq!(
            serde_json::from_str::<SoundEdits>(&text).expect("reads"),
            edits
        );
        let error = serde_json::from_str::<SoundEdits>(r#"{"ops":[{"warble":{"from":0,"to":8}}]}"#)
            .expect_err("an op of another build");
        assert!(error.to_string().contains("warble"), "{error}");
        let error =
            serde_json::from_str::<SoundEdits>(r#"{"ops":[{"crop":{"from":0,"to":8,"curve":1}}]}"#)
                .expect_err("a field of another build");
        assert!(error.to_string().contains("curve"), "{error}");
        let marked: SoundEdits =
            serde_json::from_str(r#"{"ops":[{"reverse":{"from":0,"to":8}}],"markers":[4]}"#)
                .expect("markers are read past");
        assert_eq!(marked.ops, [SoundOp::Reverse { from: 0, to: 8 }]);
    }

    // What Find hits found: written after the hand's markers, both lists the sound's slice
    // markers, read past by a build before it. `Older` is 0.1.6's `SoundEdits` as it was
    // (`git show 45da533:crates/engine/src/project/edits.rs`: no `deny_unknown_fields` on it,
    // only on `SoundOp`), so this is that reader's own read of the field.
    #[test]
    fn found_hits_are_written_after_the_markers_and_read_past_by_an_older_build() {
        #[derive(Deserialize)]
        struct Older {
            #[serde(default)]
            ops: Vec<SoundOp>,
            #[serde(default)]
            markers: Vec<u64>,
        }
        let edits = SoundEdits {
            ops: Vec::new(),
            source: None,
            markers: vec![12000],
            found_hits: Some(FoundHits {
                sensitivity: 50,
                frames: vec![6000, 18000],
            }),
        };
        let text = serde_json::to_string(&edits).expect("writes");
        assert_eq!(
            text,
            r#"{"ops":[],"markers":[12000],"found_hits":{"sensitivity":50,"frames":[6000,18000]}}"#
        );
        assert_eq!(edits.slice_markers(), [6000, 12000, 18000]);
        assert!(!edits.nothing_to_write() && edits.is_empty());
        let older: Older = serde_json::from_str(&text).expect("an older build reads past it");
        assert_eq!((older.ops.len(), older.markers), (0, vec![12000]));
        let none = SoundEdits {
            found_hits: Some(FoundHits {
                sensitivity: 0,
                frames: Vec::new(),
            }),
            ..SoundEdits::default()
        };
        assert!(!none.nothing_to_write(), "the sensitivity alone is kept");
        assert!(!none.same_document(&SoundEdits::default()));
        assert_eq!(none, SoundEdits::default(), "and plays as no list");
    }

    // What a list's first op found of the sound: written after the ops, read back; a list
    // from before it reads with none. Two lists of the same ops are one (equal, hashed alike)
    // whatever they found, and the cache's text is the ops alone, as it was. A sound of another
    // length, or a project at another rate, is a changed file; a list that kept nothing never
    // says so; an op more keeps what the list found.
    #[test]
    fn a_lists_source_is_what_its_first_op_found_of_the_sound() {
        use std::collections::hash_map::DefaultHasher;
        let ops = vec![SoundOp::Crop {
            from: 1000,
            to: 2000,
        }];
        let found = SoundEdits {
            ops: ops.clone(),
            source: Some(EditsSource {
                frames: 72_000,
                rate: 44_100,
            }),
            markers: Vec::new(),
            found_hits: None,
        };
        let text = serde_json::to_string(&found).expect("writes");
        assert_eq!(
            text,
            r#"{"ops":[{"crop":{"from":1000,"to":2000}}],"source":{"frames":72000,"rate":44100}}"#
        );
        let read: SoundEdits = serde_json::from_str(&text).expect("reads");
        assert_eq!(read.source, found.source);
        let before: SoundEdits =
            serde_json::from_str(r#"{"ops":[{"crop":{"from":1000,"to":2000}}]}"#).expect("reads");
        assert_eq!(before.source, None);
        assert_eq!(before, found, "one list");
        let hash = |edits: &SoundEdits| {
            let mut hasher = DefaultHasher::new();
            edits.hash(&mut hasher);
            hasher.finish()
        };
        assert_eq!(hash(&before), hash(&found));
        assert_eq!(
            found.key_text(),
            r#"{"ops":[{"crop":{"from":1000,"to":2000}}]}"#
        );
        assert_eq!(found.key_text(), before.key_text());
        assert!(!found.file_changed(72_000, 44_100));
        assert!(found.file_changed(48_000, 44_100), "another length");
        assert!(found.file_changed(72_000, 48_000), "another rate");
        assert!(
            !before.file_changed(48_000, 44_100),
            "a list that kept nothing"
        );
        let more = found.with(SoundOp::Reverse { from: 0, to: 10 }, 72_000);
        assert_eq!((more.ops.len(), more.source), (2, found.source));
    }

    // Slice markers are no part of a list's identity, so a map keyed by lists keeps the first
    // key it was given: a lookup with the same ops and other markers finds that entry, its key
    // still holding the first markers, and an insert keeps the old key with the new value. Why
    // pinned: nothing may read markers out of a map key (the comment at the type).
    #[test]
    fn a_map_keyed_by_lists_keeps_the_first_keys_markers() {
        use std::collections::{BTreeMap, HashMap};
        let ops = vec![SoundOp::Reverse { from: 0, to: 10 }];
        let first = SoundEdits {
            ops: ops.clone(),
            source: None,
            markers: vec![3],
            found_hits: None,
        };
        let later = SoundEdits {
            ops,
            source: None,
            markers: vec![7],
            found_hits: None,
        };
        let mut map = HashMap::new();
        map.insert(first.clone(), "made");
        let (key, value) = map.get_key_value(&later).expect("found by its ops");
        assert_eq!((key.markers.as_slice(), *value), (&[3][..], "made"));
        let mut tree = BTreeMap::new();
        tree.insert(first, 1);
        tree.insert(later, 2);
        let (key, value) = tree.iter().next().expect("one entry");
        assert_eq!(
            (tree.len(), key.markers.as_slice(), *value),
            (1, &[3][..], 2)
        );
    }

    // The frame maps, by hand: crop [a, b) moves f < a to 0, a <= f < b to f - a and
    // f >= b to b - a; delete [a, b) keeps f < a, moves a <= f < b to a and f >= b back by
    // b - a. A range past the end is cut to it.
    #[test]
    fn a_crop_and_a_delete_move_frames_as_the_spec_says() {
        let crop = SoundOp::Crop { from: 10, to: 20 };
        let moved: Vec<u64> = [0, 9, 10, 15, 19, 20, 30]
            .iter()
            .map(|&f| crop.map_frame(100, f))
            .collect();
        assert_eq!(moved, [0, 0, 0, 5, 9, 10, 10]);
        assert_eq!(crop.frames_after(100), 10);
        let delete = SoundOp::Delete { from: 10, to: 20 };
        let moved: Vec<u64> = [0, 9, 10, 15, 19, 20, 30]
            .iter()
            .map(|&f| delete.map_frame(100, f))
            .collect();
        assert_eq!(moved, [0, 9, 10, 10, 10, 10, 20]);
        assert_eq!(delete.frames_after(100), 90);
        assert_eq!(delete.unmap_frame(100, 10), 20);
        assert_eq!(crop.unmap_frame(100, 5), 15);
        // Past the end: cut to the sound's 15 frames; wholly past it, nothing.
        assert_eq!(crop.frames_after(15), 5);
        assert_eq!(SoundOp::Crop { from: 20, to: 30 }.frames_after(15), 15);
        assert_eq!(SoundOp::Delete { from: 20, to: 30 }.map_frame(15, 14), 14);
        assert_eq!(SoundOp::Silence { from: 0, to: 9 }.map_frame(15, 3), 3);
    }

    #[test]
    fn a_list_out_of_bounds_is_named() {
        let edits = |ops: Vec<SoundOp>| SoundEdits {
            ops,
            source: None,
            markers: Vec::new(),
            found_hits: None,
        };
        assert_eq!(edits(Vec::new()).problem(), None);
        assert_eq!(
            edits(vec![SoundOp::Silence { from: 4, to: 4 }]).problem(),
            Some(EditsProblem::EmptyRange {
                index: 0,
                from: 4,
                to: 4
            })
        );
        let loud = SoundOp::Gain {
            from: 0,
            to: 4,
            centi_db: 2401,
        };
        assert_eq!(
            edits(vec![SoundOp::Reverse { from: 0, to: 4 }, loud]).problem(),
            Some(EditsProblem::Gain {
                index: 1,
                centi_db: 2401
            })
        );
        let over = SoundOp::Normalize {
            from: 0,
            to: 4,
            centi_db: 1,
        };
        assert!(edits(vec![over]).problem().is_some());
        let quiet = SoundOp::Gain {
            from: 0,
            to: 4,
            centi_db: -4800,
        };
        assert_eq!(edits(vec![quiet]).problem(), None);
        let many = edits(vec![
            SoundOp::Reverse { from: 0, to: 4 };
            MAX_SOUND_EDITS + 1
        ]);
        assert_eq!(many.problem(), Some(EditsProblem::TooMany(1001)));
        assert_eq!(
            edits(vec![SoundOp::Reverse { from: 0, to: 4 }; MAX_SOUND_EDITS]).problem(),
            None
        );
    }
}
