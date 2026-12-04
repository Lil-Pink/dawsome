//! The piano roll's note helpers (Chord, Arpeggiate, Strum, the scale step): pure functions from
//! the notes a helper acts on to the notes it takes out and puts in, which the app commits as one
//! `ReplaceNotes` (one undo step) and never with a change of the pattern's length. Integer keys
//! and ticks, no iced types; the one source of chance, Arpeggiate's Random, is a seed the caller
//! keeps. Known answers: `tests/fixtures/gen_p46_expected.py`.
//!
//! With nothing selected the app acts on the channel's notes that start inside the pattern; a
//! note kept past a shortened pattern's end is left exactly as it is.
//!
//! The invariant every helper keeps, given the pattern's `end` (its length in ticks): it never
//! changes the pattern's length, never puts a note's START at or after `end` unless the note it
//! comes from already started there, and never removes or replaces a note that starts at or
//! after `end` unless that note was among the acted notes. Why: notes past the end are hidden
//! and silent, kept so a pattern shortened and lengthened again loses nothing; a helper the user
//! applied to what they see must not change what they cannot.
//!
//! Two notes of a channel never share a tick and key (the document refuses it). A helper that
//! would land two there keeps one ([`settled`]), and a note of the channel it lands on is
//! replaced, unless the invariant keeps that note: then Arpeggiate's step there is dropped; for
//! a note Strum or the scale step would move there, the note it comes from stays exactly where
//! it was, counted as left; and a chord any of whose notes would land there is not made, its
//! whole start left as it is, counted in `blocked`. Why: an acted note is never lost to a note
//! the user cannot see.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::project::{ChannelId, Note};
use crate::time::Ticks;

/// The most notes one Apply of a helper puts in. Why: each undo step keeps both note lists,
/// about 1.3 MB at this many, and 500 steps are kept.
pub const HELPER_CAP: usize = 20_000;

/// `notes` with no two on one channel, tick and key: of those that would share, the longest
/// stays, then the loudest, then the first given. Sorted as the pattern keeps notes (tick,
/// channel, key).
pub fn settled(notes: Vec<Note>) -> Vec<Note> {
    let mut indexed: Vec<(usize, Note)> = notes.into_iter().enumerate().collect();
    indexed.sort_by(|(a_index, a), (b_index, b)| {
        a.order_key()
            .cmp(&b.order_key())
            .then(b.length.cmp(&a.length))
            .then(b.velocity.total_cmp(&a.velocity))
            .then(a_index.cmp(b_index))
    });
    let mut kept: Vec<Note> = Vec::with_capacity(indexed.len());
    for (_, note) in indexed {
        if kept.last().map(Note::order_key) != Some(note.order_key()) {
            kept.push(note);
        }
    }
    kept
}

/// A scale chords are stacked in: its root's pitch class (0 = C) and its steps, ascending
/// semitones above the root (7 for most, 6 for the blues scale, 5 for a pentatonic).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyScale {
    pub root: u8,
    pub steps: &'static [u8],
}

impl KeyScale {
    /// Semitones from the root to scale degree `x` counted from 0, an octave on per length.
    fn degree(self, x: usize) -> i32 {
        let n = self.steps.len();
        i32::from(self.steps[x % n]) + 12 * (x / n) as i32
    }
}

/// A chord stacked in the key: the scale degrees above the root it takes, the root's 0 first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stack {
    Triad,
    Seventh,
    Sus2,
    Sus4,
    Add9,
    Sixth,
}

impl Stack {
    pub const ALL: [Stack; 6] = [
        Stack::Triad,
        Stack::Seventh,
        Stack::Sus2,
        Stack::Sus4,
        Stack::Add9,
        Stack::Sixth,
    ];

    pub const fn degrees(self) -> &'static [usize] {
        match self {
            Stack::Triad => &[0, 2, 4],
            Stack::Seventh => &[0, 2, 4, 6],
            Stack::Sus2 => &[0, 1, 4],
            Stack::Sus4 => &[0, 3, 4],
            Stack::Add9 => &[0, 2, 4, 8],
            Stack::Sixth => &[0, 2, 4, 5],
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Stack::Triad => "Triad",
            Stack::Seventh => "Seventh",
            Stack::Sus2 => "Sus2",
            Stack::Sus4 => "Sus4",
            Stack::Add9 => "Add9",
            Stack::Sixth => "Sixth",
        }
    }
}

/// A chord of fixed semitones above its root, whatever the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    Major,
    Minor,
    Dim,
    Aug,
    Sus2,
    Sus4,
    Maj7,
    Seventh,
    Min7,
    Power,
    Octave,
}

impl Shape {
    pub const ALL: [Shape; 11] = [
        Shape::Major,
        Shape::Minor,
        Shape::Dim,
        Shape::Aug,
        Shape::Sus2,
        Shape::Sus4,
        Shape::Maj7,
        Shape::Seventh,
        Shape::Min7,
        Shape::Power,
        Shape::Octave,
    ];

    pub const fn semitones(self) -> &'static [i32] {
        match self {
            Shape::Major => &[0, 4, 7],
            Shape::Minor => &[0, 3, 7],
            Shape::Dim => &[0, 3, 6],
            Shape::Aug => &[0, 4, 8],
            Shape::Sus2 => &[0, 2, 7],
            Shape::Sus4 => &[0, 5, 7],
            Shape::Maj7 => &[0, 4, 7, 11],
            Shape::Seventh => &[0, 4, 7, 10],
            Shape::Min7 => &[0, 3, 7, 10],
            Shape::Power => &[0, 7, 12],
            Shape::Octave => &[0, 12],
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Shape::Major => "Major",
            Shape::Minor => "Minor",
            Shape::Dim => "Dim",
            Shape::Aug => "Aug",
            Shape::Sus2 => "Sus2",
            Shape::Sus4 => "Sus4",
            Shape::Maj7 => "Maj7",
            Shape::Seventh => "7",
            Shape::Min7 => "m7",
            Shape::Power => "Power",
            Shape::Octave => "Octave",
        }
    }
}

impl fmt::Display for Stack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Which chord: stacked in the key, or a fixed shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordKind {
    InKey(Stack),
    Shape(Shape),
}

impl ChordKind {
    /// How many notes it stacks before any fold: the inversions run 0 to this less 1.
    pub fn notes(self) -> usize {
        match self {
            ChordKind::InKey(stack) => stack.degrees().len(),
            ChordKind::Shape(shape) => shape.semitones().len(),
        }
    }
}

/// What the Chord helper makes of each root: the chord, its inversion (held to the chord's
/// notes less 1) and whether it is spread open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    pub kind: ChordKind,
    pub inversion: u8,
    pub open: bool,
}

/// The keys of the chord on `root`, low to high; `None` when it is stacked in the key and the
/// root is outside `scale` (or there is no scale). The lowest `inversion` keys go an octave up;
/// open voicing takes the second and the fourth up an octave; then any key past 127 comes down
/// by octaves until it is not, and a key met twice is kept once.
pub fn chord_keys(root: u8, chord: Chord, scale: Option<KeyScale>) -> Option<Vec<u8>> {
    let root_key = i32::from(root);
    let mut keys: Vec<i32> = match chord.kind {
        ChordKind::Shape(shape) => shape.semitones().iter().map(|s| root_key + s).collect(),
        ChordKind::InKey(stack) => {
            let scale = scale?;
            let class = (root_key - i32::from(scale.root)).rem_euclid(12);
            let i = scale
                .steps
                .iter()
                .position(|&step| i32::from(step) == class)?;
            let base = scale.degree(i);
            stack
                .degrees()
                .iter()
                .map(|&d| root_key + scale.degree(i + d) - base)
                .collect()
        }
    };
    keys.sort_unstable();
    let m = keys.len();
    let raised = usize::from(chord.inversion).min(m.saturating_sub(1));
    for key in &mut keys[..raised] {
        *key += 12;
    }
    keys.sort_unstable();
    if chord.open {
        for j in [1, 3] {
            if let Some(key) = keys.get_mut(j) {
                *key += 12;
            }
        }
        keys.sort_unstable();
    }
    let folded: BTreeSet<u8> = keys
        .into_iter()
        .map(|mut key| {
            while key > 127 {
                key -= 12;
            }
            key as u8
        })
        .collect();
    Some(folded.into_iter().collect())
}

/// What a helper changes: the notes it takes out and puts in, both in the pattern's order, how
/// many chords it made and how many of what it was given it left as they were (Chord: roots
/// outside the key; Arpeggiate and Strum: lone notes and step hits; Strum and the scale step:
/// a note whose move would land on a hidden note too), and, for Strum and the scale step, how
/// many of the acted notes merged into another on one tick and key (A♯ and B stepping up to C
/// in C major: one stays). Of those two, acted = left + moved notes put in + merged. Chord
/// counts apart, in `blocked`, the starts it left because a chord note would land on a note
/// past the pattern's end that was not acted on. Arpeggiate counts in `short` the chords it
/// played whose run has fewer steps than the chord has keys (see [`arpeggiate`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Helped {
    pub remove: Vec<Note>,
    pub add: Vec<Note>,
    pub chords: usize,
    pub left: usize,
    pub merged: usize,
    pub blocked: usize,
    pub short: usize,
}

/// Why a helper made no change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It would put in `add` notes, more than [`HELPER_CAP`].
    TooMany { add: usize },
    /// The scale step would take the note at `key` below key 0 or above 127: nothing moves.
    PastKeyboard { key: u8 },
}

/// Chord: each start of `acted` on `channel` becomes the chord on its lowest note, the root,
/// which every chord note copies the start, length and velocity of; the other notes at that
/// start are replaced. A root outside the key leaves its start as it is, counted in `left`. A
/// note of `channel_notes` (the channel's notes in the pattern) not acted on, on a chord note's
/// tick and key, is replaced, unless it starts at or after `end`: then the whole start is left
/// as it is, counted in `blocked` (only a selected root past the end meets one). Notes of
/// another channel among `acted` are left as they are.
/// Chord notes end where their root ended (a root already running past the pattern's end
/// included), and the app commits it as a `ReplaceNotes` alone, so a pattern never grows.
/// `end`: the pattern's end, for the module's invariant.
pub fn chord(
    channel_notes: &[Note],
    acted: &[Note],
    channel: ChannelId,
    chord: Chord,
    scale: Option<KeyScale>,
    end: Ticks,
) -> Result<Helped, Refused> {
    let mut starts: BTreeMap<Ticks, Vec<&Note>> = BTreeMap::new();
    for note in acted.iter().filter(|note| note.channel == channel) {
        starts.entry(note.start).or_default().push(note);
    }
    let hidden = hidden_places(channel_notes, acted, end);
    let mut helped = Helped::default();
    for group in starts.values() {
        let Some(root) = group.iter().min_by_key(|note| note.key) else {
            continue;
        };
        let Some(keys) = chord_keys(root.key, chord, scale) else {
            helped.left += 1;
            continue;
        };
        if keys
            .iter()
            .any(|&key| hidden.contains(&(root.start, root.channel, key)))
        {
            helped.blocked += 1;
            continue;
        }
        helped.chords += 1;
        helped.remove.extend(group.iter().map(|&note| note.clone()));
        helped.add.extend(keys.into_iter().map(|key| Note {
            key,
            ..(*root).clone()
        }));
    }
    finish(helped, channel_notes, acted, end)
}

/// The cap, then the landings, then one note per channel, tick and key, both lists in the
/// pattern's order.
fn finish(
    mut helped: Helped,
    channel_notes: &[Note],
    acted: &[Note],
    end: Ticks,
) -> Result<Helped, Refused> {
    if helped.add.len() > HELPER_CAP {
        return Err(Refused::TooMany {
            add: helped.add.len(),
        });
    }
    land(&mut helped, channel_notes, acted, end);
    helped.add = settled(std::mem::take(&mut helped.add));
    helped.remove.sort_by_key(Note::order_key);
    Ok(helped)
}

/// The order Arpeggiate plays a chord's ladder in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArpPattern {
    Up,
    Down,
    /// Up then down, the top and the bottom once each.
    UpDown,
    DownUp,
    /// Every note of the chord on every step.
    Chord,
    /// Each pass over the ladder a shuffle of it, drawn from the seed.
    Random,
}

impl ArpPattern {
    pub const ALL: [ArpPattern; 6] = [
        ArpPattern::Up,
        ArpPattern::Down,
        ArpPattern::UpDown,
        ArpPattern::DownUp,
        ArpPattern::Chord,
        ArpPattern::Random,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            ArpPattern::Up => "Up",
            ArpPattern::Down => "Down",
            ArpPattern::UpDown => "Up-down",
            ArpPattern::DownUp => "Down-up",
            ArpPattern::Chord => "Chord",
            ArpPattern::Random => "Random",
        }
    }
}

/// How far apart Arpeggiate's steps are: a fixed note value. Why not the roll's snap: its Line
/// follows the zoom, and a run must not change with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArpRate {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl ArpRate {
    pub const ALL: [ArpRate; 6] = [
        ArpRate::Quarter,
        ArpRate::Eighth,
        ArpRate::EighthTriplet,
        ArpRate::Sixteenth,
        ArpRate::SixteenthTriplet,
        ArpRate::ThirtySecond,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            ArpRate::Quarter => "1/4",
            ArpRate::Eighth => "1/8",
            ArpRate::EighthTriplet => "1/8T",
            ArpRate::Sixteenth => "1/16",
            ArpRate::SixteenthTriplet => "1/16T",
            ArpRate::ThirtySecond => "1/32",
        }
    }

    /// Its ticks at `ppq` a quarter note (at 96: 96, 48, 32, 24, 16, 12), at least 1.
    pub fn ticks(self, ppq: u16) -> Ticks {
        let parts = match self {
            ArpRate::Quarter => 1,
            ArpRate::Eighth => 2,
            ArpRate::EighthTriplet => 3,
            ArpRate::Sixteenth => 4,
            ArpRate::SixteenthTriplet => 6,
            ArpRate::ThirtySecond => 8,
        };
        Ticks((i64::from(ppq) / parts).max(1))
    }
}

impl fmt::Display for ArpPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for ArpRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The gates Arpeggiate offers, in percent of a step.
pub const GATE_RANGE: std::ops::RangeInclusive<u8> = 5..=100;
/// The octaves its ladder spans.
pub const OCTAVE_RANGE: std::ops::RangeInclusive<u8> = 1..=4;

/// What Arpeggiate makes of each chord: the order, the step, how much of the step each note
/// sounds (percent, held to [`GATE_RANGE`]), the octaves (held to [`OCTAVE_RANGE`]) and Random's
/// seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Arpeggio {
    pub pattern: ArpPattern,
    pub rate: ArpRate,
    pub gate: u8,
    pub octaves: u8,
    pub seed: u32,
}

impl Default for Arpeggio {
    /// Up in sixteenths at half a step, one octave, seed 0.
    fn default() -> Self {
        Self {
            pattern: ArpPattern::Up,
            rate: ArpRate::Sixteenth,
            gate: 50,
            octaves: 1,
            seed: 0,
        }
    }
}

/// The ladder index step `i` of `pattern` plays, `n` keys on the ladder (at least 1); none for
/// Chord and Random, which [`arpeggiate`] works out apart.
fn ladder_index(pattern: ArpPattern, i: usize, n: usize) -> Option<usize> {
    let up_down = || {
        if n < 2 {
            return 0;
        }
        let period = 2 * n - 2;
        let j = i % period;
        if j < n {
            j
        } else {
            period - j
        }
    };
    match pattern {
        ArpPattern::Up => Some(i % n),
        ArpPattern::Down => Some(n - 1 - i % n),
        ArpPattern::UpDown => Some(up_down()),
        ArpPattern::DownUp => Some(n - 1 - up_down()),
        ArpPattern::Chord | ArpPattern::Random => None,
    }
}

/// SplitMix64's own increment, 2^64 over the golden ratio: Random multiplies a chord's ordinal
/// by it so the ordinals spread over the draw's whole input.
const GOLDEN_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// Pass `cycle` of Random over a ladder of `n` for the chord of `ordinal` (0, 1, 2 … in start
/// order among the chords played): a Fisher–Yates shuffle of 0..n from the top, each swap's
/// partner drawn by SplitMix64 from `(seed << 32) ^ (cycle << 16) ^ place ^ ordinal · gamma`.
/// Why the ordinal: without it every chord of one size replayed the same order; at 0 it adds
/// nothing, so a lone chord draws as it did.
fn shuffled(n: usize, seed: u32, cycle: usize, ordinal: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    let chord = (ordinal as u64).wrapping_mul(GOLDEN_GAMMA);
    for m in (1..n).rev() {
        let drawn = crate::jam::splitmix64(
            (u64::from(seed) << 32) ^ ((cycle as u64) << 16) ^ m as u64 ^ chord,
        );
        let j = (drawn % (m as u64 + 1)) as usize;
        order.swap(m, j);
    }
    order
}

/// Arpeggiate: the acted notes of `channel` sharing a start, two or more of them sounding
/// (longer than 0), are a chord, played as a run of `arp`'s steps from that start to the
/// latest end among them; the last step is cut at that end, so a run never passes its chord.
/// A chord starting before `end` (the pattern's) puts no step at or past it: its run stops
/// there, the last step still cut at the chord's end, which may lie past `end` as a held
/// note's may; one starting at or past it (only a selection reaches it) runs over its span.
/// Each step note takes the velocity of the note whose key it plays (an octave or more up on
/// the ladder). A lone note and a step hit are left as they are, counted in `left`. Chords that
/// overlap are each played over their own span; step notes that would share a tick and key keep
/// one ([`settled`]); a note of `channel_notes` not acted on there is replaced. `ppq` makes the
/// rate's ticks. A chord whose run has fewer steps (after the cut at `end`) than it has distinct
/// keys, before the octaves, is counted in `short`: it is played all the same, but cannot sound
/// each key once. Never for the Chord pattern, which sounds every key on every step.
pub fn arpeggiate(
    channel_notes: &[Note],
    acted: &[Note],
    channel: ChannelId,
    arp: Arpeggio,
    ppq: u16,
    end: Ticks,
) -> Result<Helped, Refused> {
    let mut starts: BTreeMap<Ticks, Vec<&Note>> = BTreeMap::new();
    for note in acted.iter().filter(|note| note.channel == channel) {
        starts.entry(note.start).or_default().push(note);
    }
    let rate = arp.rate.ticks(ppq).0;
    let gate = i64::from(arp.gate.clamp(*GATE_RANGE.start(), *GATE_RANGE.end()));
    let octaves = arp
        .octaves
        .clamp(*OCTAVE_RANGE.start(), *OCTAVE_RANGE.end());
    let length = ((rate * gate + 50) / 100).max(1);
    let steps = |start: i64, end: i64| (end - start + rate - 1) / rate;
    let mut helped = Helped::default();
    // Each chord: its start, its sounding notes by key, its end and where its steps stop.
    let mut chords: Vec<(i64, Vec<&Note>, i64, i64)> = Vec::new();
    for (&start, group) in &starts {
        let mut sounding: Vec<&Note> = group
            .iter()
            .copied()
            .filter(|note| note.length.0 > 0)
            .collect();
        if sounding.len() < 2 {
            helped.left += group.len();
            continue;
        }
        helped.left += group.len() - sounding.len();
        sounding.sort_by_key(|note| note.key);
        let last = start.0 + sounding.iter().map(|note| note.length.0).max().unwrap_or(0);
        let stop = if start < end { last.min(end.0) } else { last };
        // Sorted by key, so each run of one key is one distinct key.
        let keys = sounding.chunk_by(|a, b| a.key == b.key).count();
        if arp.pattern != ArpPattern::Chord && steps(start.0, stop) < keys as i64 {
            helped.short += 1;
        }
        chords.push((start.0, sounding, last, stop));
    }
    helped.chords = chords.len();
    // Counted before any note is made: a whole keyboard at 1/32 over many bars would build
    // millions of notes only to refuse them.
    let total = chords
        .iter()
        .fold(0usize, |total, (start, sounding, _, stop)| {
            let per_step = match arp.pattern {
                ArpPattern::Chord => sounding.len(),
                _ => 1,
            };
            let count = usize::try_from(steps(*start, *stop)).unwrap_or(usize::MAX);
            total.saturating_add(count.saturating_mul(per_step))
        });
    if total > HELPER_CAP {
        return Err(Refused::TooMany { add: total });
    }
    for (ordinal, (start, sounding, last, stop)) in chords.into_iter().enumerate() {
        // The ladder: each key once, played by the source note of the lowest octave added.
        let mut ladder: BTreeMap<u8, &Note> = BTreeMap::new();
        for octave in 0..octaves {
            for &note in &sounding {
                let key = u16::from(note.key) + 12 * u16::from(octave);
                if key <= 127 {
                    ladder.entry(key as u8).or_insert(note);
                }
            }
        }
        let ladder: Vec<(u8, &Note)> = ladder.into_iter().collect();
        let n = ladder.len();
        let mut order = Vec::new();
        for i in 0..usize::try_from(steps(start, stop)).unwrap_or(0) {
            let at = start + i as i64 * rate;
            let step = |(key, source): (u8, &Note)| Note {
                key,
                start: Ticks(at),
                length: Ticks(length.min(last - at)),
                ..source.clone()
            };
            match arp.pattern {
                ArpPattern::Chord => helped
                    .add
                    .extend(sounding.iter().map(|&note| step((note.key, note)))),
                ArpPattern::Random => {
                    if i % n == 0 {
                        order = shuffled(n, arp.seed, i / n, ordinal);
                    }
                    helped.add.push(step(ladder[order[i % n]]));
                }
                pattern => {
                    let index = ladder_index(pattern, i, n).unwrap_or(0);
                    helped.add.push(step(ladder[index]));
                }
            }
        }
        helped.remove.extend(sounding.into_iter().cloned());
    }
    finish(helped, channel_notes, acted, end)
}

/// The order Strum starts a chord's notes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StrumDirection {
    LowToHigh,
    HighToLow,
    /// Low to high on the first chord, high to low on the second, and so on.
    Alternate,
}

impl StrumDirection {
    pub const ALL: [StrumDirection; 3] = [
        StrumDirection::LowToHigh,
        StrumDirection::HighToLow,
        StrumDirection::Alternate,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            StrumDirection::LowToHigh => "Low to high",
            StrumDirection::HighToLow => "High to low",
            StrumDirection::Alternate => "Alternate",
        }
    }
}

impl fmt::Display for StrumDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The delays Strum offers between one note and the next, in ticks.
pub const DELAY_RANGE: std::ops::RangeInclusive<u8> = 1..=48;
/// Its curve: above 0 the gaps shrink (the strum speeds up), below 0 they grow.
pub const CURVE_RANGE: std::ops::RangeInclusive<i8> = -100..=100;

/// What Strum makes of each chord: the order, the delay (ticks, held to [`DELAY_RANGE`]), the
/// curve (held to [`CURVE_RANGE`]) and whether each note keeps its end (else its length).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Strum {
    pub direction: StrumDirection,
    pub delay: u8,
    pub curve: i8,
    pub keep_ends: bool,
}

impl Default for Strum {
    /// Low to high, 4 ticks, no curve, ends kept.
    fn default() -> Self {
        Self {
            direction: StrumDirection::LowToHigh,
            delay: 4,
            curve: 0,
            keep_ends: true,
        }
    }
}

/// How late the `j`-th of `m` strummed notes starts after the first, `delay` ticks apart on
/// average, bent by `curve`: `(2·num + den) div (2·den)` with `num = d·(100·j·(m−1) +
/// c·j·(m−1−j))` and `den = 100·(m−1)`, rounded half up. The first is at 0, the last at
/// `delay·(m−1)` whatever the curve, and none comes before the one ahead of it (num grows by
/// `d·(100·(m−1) + c·(m−2−2j)) > 0`, as `|m−2−2j| < m−1`).
pub fn strum_offset(j: usize, m: usize, delay: u8, curve: i8) -> i64 {
    if m < 2 {
        return 0;
    }
    let (j, m) = (j as i64, m as i64);
    let (d, c) = (i64::from(delay), i64::from(curve));
    let num = d * (100 * j * (m - 1) + c * j * (m - 1 - j));
    let den = 100 * (m - 1);
    (2 * num + den).div_euclid(2 * den)
}

/// Strum: the acted notes of `channel` sharing a start, two or more sounding, are a chord whose
/// notes start one after another in `strum`'s order ([`strum_offset`]); step hits and lone
/// notes are left, counted in `left`. The first stays; the others start after where the chord
/// plays (its start as `swing_tenths` swings it, `ppq` making the steps), never past their own
/// end less a tick with Keep ends (which ends each where it played to) nor, for a chord starting
/// before `end`, at or past `end`; and never past any later note's such limit, so no note starts
/// before one ahead of it in the strum (two share a start only where those limits force it). A
/// start swing would move (an odd 16th of a swung pattern) is stepped a tick on (back at its
/// limit), so each note plays where it is stored and the strum keeps its order, stored and
/// played. Keep ends off keeps each note's length. Landings as every helper's. Strummed again,
/// notes that no longer start together are left alone; two exceptions, both harmless: notes a
/// limit piled on one tick (a chord at the pattern's end) and the first notes of a strum whose
/// rounded offsets are equal (a delay of 1 and a strong curve) still start together, so a second
/// Strum finds them a chord again and strums them once more.
pub fn strum(
    channel_notes: &[Note],
    acted: &[Note],
    channel: ChannelId,
    strum: Strum,
    ppq: u16,
    swing_tenths: u16,
    end: Ticks,
) -> Result<Helped, Refused> {
    let delay = strum.delay.clamp(*DELAY_RANGE.start(), *DELAY_RANGE.end());
    let curve = strum.curve.clamp(*CURVE_RANGE.start(), *CURVE_RANGE.end());
    let mut starts: BTreeMap<Ticks, Vec<&Note>> = BTreeMap::new();
    for note in acted.iter().filter(|note| note.channel == channel) {
        starts.entry(note.start).or_default().push(note);
    }
    let swung = |tick: i64| crate::time::swung(Ticks(tick), swing_tenths, ppq).0;
    let mut helped = Helped::default();
    // Each chord note with where it goes (the first where it was).
    let mut moves: Vec<(Note, Note)> = Vec::new();
    for (&start, group) in &starts {
        let mut sounding: Vec<&Note> = group
            .iter()
            .copied()
            .filter(|note| note.length.0 > 0)
            .collect();
        if sounding.len() < 2 {
            helped.left += group.len();
            continue;
        }
        helped.left += group.len() - sounding.len();
        let low_to_high = match strum.direction {
            StrumDirection::LowToHigh => true,
            StrumDirection::HighToLow => false,
            StrumDirection::Alternate => helped.chords % 2 == 0,
        };
        helped.chords += 1;
        sounding.sort_by_key(|note| note.key);
        if !low_to_high {
            sounding.reverse();
        }
        let m = sounding.len();
        let play = swung(start.0);
        // Each note's latest start: its own (its end less a tick with Keep ends; before the
        // pattern's end for a chord inside), then the least of it and every later note's, so a
        // short note later in the strum holds back the ones before it rather than start ahead
        // of them.
        let mut limits: Vec<i64> = sounding
            .iter()
            .map(|note| {
                let mut limit = i64::MAX;
                if strum.keep_ends {
                    limit = limit.min(play + note.length.0 - 1);
                }
                if start < end {
                    limit = limit.min(end.0 - 1);
                }
                limit
            })
            .collect();
        for j in (0..m - 1).rev() {
            limits[j] = limits[j].min(limits[j + 1]);
        }
        for (j, &note) in sounding.iter().enumerate() {
            if j == 0 {
                moves.push((note.clone(), note.clone()));
                continue;
            }
            let limit = limits[j];
            let mut at = (play + strum_offset(j, m, delay, curve)).min(limit);
            if swung(at) != at {
                at = if at < limit { at + 1 } else { at - 1 };
            }
            let length = if strum.keep_ends {
                play + note.length.0 - at
            } else {
                note.length.0
            };
            let moved = Note {
                start: Ticks(at),
                length: Ticks(length),
                ..note.clone()
            };
            moves.push((note.clone(), moved));
        }
    }
    finish_moved(helped, moves, channel_notes, acted, end)
}

/// Where the scale step takes `key`, one step of `scale` up or down: a key in the scale to the
/// next one of it (B to C across the octave); any other by as many semitones as the scale's key
/// just below it moves. `None` for a scale of no steps.
pub fn stepped_key(key: u8, scale: KeyScale, up: bool) -> Option<i32> {
    let n = scale.steps.len();
    let key = i32::from(key);
    // The scale's key at or below `key`: at most 11 below, as every scale holds its root.
    let index = (0..12).find_map(|down| {
        let class = (key - down - i32::from(scale.root)).rem_euclid(12);
        scale
            .steps
            .iter()
            .position(|&step| i32::from(step) == class)
    })?;
    let degree = |x: i32| -> i32 {
        let n = n as i32;
        i32::from(scale.steps[x.rem_euclid(n) as usize]) + 12 * x.div_euclid(n)
    };
    let index = index as i32;
    let next = if up { index + 1 } else { index - 1 };
    Some(key + degree(next) - degree(index))
}

/// The scale step: every acted note of `channel` one step of `scale` up or down
/// ([`stepped_key`]), its start, length and velocity kept; landings as every helper's. When one
/// would pass key 0 or 127 nothing moves: refused with the first such note's key.
pub fn scale_step(
    channel_notes: &[Note],
    acted: &[Note],
    channel: ChannelId,
    scale: KeyScale,
    up: bool,
    end: Ticks,
) -> Result<Helped, Refused> {
    let mut moves: Vec<(Note, Note)> = Vec::new();
    for note in acted.iter().filter(|note| note.channel == channel) {
        let key = stepped_key(note.key, scale, up)
            .and_then(|key| u8::try_from(key).ok())
            .filter(|&key| key <= 127)
            .ok_or(Refused::PastKeyboard { key: note.key })?;
        let moved = Note {
            key,
            ..note.clone()
        };
        moves.push((note.clone(), moved));
    }
    finish_moved(Helped::default(), moves, channel_notes, acted, end)
}

/// Strum's and the scale step's end: `moves` pairs each acted note with where it goes. A move
/// onto a note starting at or past `end` that was not acted on keeps its source exactly where
/// it was, counted in `left` (the module's invariant, and no note there before is lost; a run
/// of Arpeggiate drops its step there instead); the others land as every helper's. An acted
/// note that ends on one tick and key with another (two moves there, or a move onto a note
/// left) is counted in `merged`, and a note left that a move lands on is no longer left.
fn finish_moved(
    mut helped: Helped,
    moves: Vec<(Note, Note)>,
    channel_notes: &[Note],
    acted: &[Note],
    end: Ticks,
) -> Result<Helped, Refused> {
    if moves.len() > HELPER_CAP {
        return Err(Refused::TooMany { add: moves.len() });
    }
    let acted_places: BTreeSet<_> = acted.iter().map(Note::order_key).collect();
    let hidden = hidden_places(channel_notes, acted, end);
    let mut kept = BTreeSet::new();
    for (source, moved) in moves {
        if hidden.contains(&moved.order_key()) {
            kept.insert(source.order_key());
        } else {
            helped.remove.push(source);
            helped.add.push(moved);
        }
    }
    let sources = helped.remove.len();
    land(&mut helped, channel_notes, acted, end);
    // What the landing took out past the sources: the acted notes among them were left as they
    // were and are now merged into the move on them.
    let landed_left = helped.remove[sources..]
        .iter()
        .filter(|note| acted_places.contains(&note.order_key()))
        .count();
    let moved = helped.add.len();
    helped.add = settled(std::mem::take(&mut helped.add));
    helped.merged = moved - helped.add.len() + landed_left;
    helped.left = helped.left + kept.len() - landed_left;
    helped.remove.sort_by_key(Note::order_key);
    Ok(helped)
}

/// Where the notes of `channel_notes` the invariant keeps lie: those starting at or after `end`
/// that are not among `acted`.
fn hidden_places(
    channel_notes: &[Note],
    acted: &[Note],
    end: Ticks,
) -> BTreeSet<(Ticks, ChannelId, u8)> {
    let acted: BTreeSet<_> = acted.iter().map(Note::order_key).collect();
    channel_notes
        .iter()
        .filter(|note| note.start >= end && !acted.contains(&note.order_key()))
        .map(Note::order_key)
        .collect()
}

/// Takes out, too, every note of `channel_notes` an added note lands on that is not taken out
/// already: the added note replaces it. A note starting at or past `end` that was not acted on
/// is kept instead (the module's invariant), and the added notes on it are dropped.
fn land(helped: &mut Helped, channel_notes: &[Note], acted: &[Note], end: Ticks) {
    let mut taken: BTreeSet<_> = helped.remove.iter().map(Note::order_key).collect();
    let acted: BTreeSet<_> = acted.iter().map(Note::order_key).collect();
    let mut by_place: BTreeMap<_, &Note> = BTreeMap::new();
    for note in channel_notes {
        by_place.insert(note.order_key(), note);
    }
    let mut kept = BTreeSet::new();
    for note in &helped.add {
        let Some(&landed_on) = by_place.get(&note.order_key()) else {
            continue;
        };
        let place = landed_on.order_key();
        if taken.contains(&place) {
            continue;
        }
        if landed_on.start >= end && !acted.contains(&place) {
            kept.insert(place);
        } else {
            taken.insert(place);
            helped.remove.push(landed_on.clone());
        }
    }
    if !kept.is_empty() {
        helped.add.retain(|note| !kept.contains(&note.order_key()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(start: i64, length: i64, key: u8) -> Note {
        nv(start, length, key, 1.0)
    }

    fn nv(start: i64, length: i64, key: u8, velocity: f32) -> Note {
        Note {
            channel: ChannelId(1),
            start: Ticks(start),
            length: Ticks(length),
            velocity,
            key,
        }
    }

    // Of notes that would share a tick and key the longest stays, then the loudest, then the
    // first given; the rest come back in the pattern's order (moved from the app's note_ops,
    // its cases kept).
    #[test]
    fn settled_keeps_the_longest_then_the_loudest_then_the_first() {
        let kept = settled(vec![n(0, 24, 60), n(0, 48, 60), nv(0, 48, 60, 0.5)]);
        assert_eq!(kept, [n(0, 48, 60)]);
        let kept = settled(vec![nv(24, 24, 61, 0.5), nv(24, 24, 61, 0.7), n(0, 0, 62)]);
        assert_eq!(kept, [n(0, 0, 62), nv(24, 24, 61, 0.7)]);
        assert_eq!(settled(Vec::new()), []);
    }

    // Up-down's index by hand: 3 keys go 0 1 2 1; 2 keys 0 1 as Up; 1 key (no chord reaches it:
    // its keys are distinct and none above 127 at octave 0) always 0. Down-up mirrors them.
    #[test]
    fn up_down_turns_at_the_top_and_the_bottom_once() {
        let run = |pattern, n| -> Vec<usize> {
            (0..6)
                .map(|i| ladder_index(pattern, i, n).expect("an index"))
                .collect()
        };
        assert_eq!(run(ArpPattern::UpDown, 3), [0, 1, 2, 1, 0, 1]);
        assert_eq!(run(ArpPattern::UpDown, 2), [0, 1, 0, 1, 0, 1]);
        assert_eq!(run(ArpPattern::UpDown, 1), [0; 6]);
        assert_eq!(run(ArpPattern::DownUp, 3), [2, 1, 0, 1, 2, 1]);
        assert_eq!(run(ArpPattern::DownUp, 1), [0; 6]);
    }

    // The cap: one note past it is refused with the count; at it, applied.
    #[test]
    fn a_chord_past_the_cap_is_refused() {
        let roots: Vec<Note> = (0..5001).map(|t| n(t, 1, 60)).collect();
        let seventh = Chord {
            kind: ChordKind::Shape(Shape::Maj7),
            inversion: 0,
            open: false,
        };
        assert_eq!(
            chord(&roots, &roots, ChannelId(1), seventh, None, Ticks(1 << 40)),
            Err(Refused::TooMany { add: 20_004 })
        );
        let helped = chord(
            &roots[..5000],
            &roots[..5000],
            ChannelId(1),
            seventh,
            None,
            Ticks(1 << 40),
        );
        assert_eq!(helped.map(|helped| helped.add.len()), Ok(HELPER_CAP));
    }

    // A chord's keys are counted once each, so two notes on one key (which no saved project
    // holds, one note per channel, tick and key, but the function takes any notes) are one
    // key: 60, 60 and 64 at 1/16 are 2 keys, short over one step (24 ticks), not over two (48).
    #[test]
    fn a_short_chord_counts_each_key_once() {
        let short = |length: i64| {
            let chord = [n(0, length, 60), n(0, length / 2, 60), n(0, length, 64)];
            arpeggiate(
                &chord,
                &chord,
                ChannelId(1),
                Arpeggio::default(),
                96,
                Ticks(384),
            )
            .map(|helped| (helped.chords, helped.short))
        };
        assert_eq!(short(24), Ok((1, 1)));
        assert_eq!(short(48), Ok((1, 0)));
    }
}
