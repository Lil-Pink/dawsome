//! Transients: the frames where a sound's clear hits start (drums, plucks), found offline in the
//! sound a channel plays (its file through its edits), for the marks drawn on a selected audio
//! clip and the markers a quantize places. Soft or legato material gives few or wrong marks;
//! markers can always be placed by hand.
//!
//! The rule, block by block (gen_p39_expected.py restates it): the energy of each [`BLOCK`]
//! frames, every side's squares summed (why not a mix to one side: a click whose sides are in
//! opposite phase would sum to nothing); a block whose energy is not finite (a NaN or an infinity
//! in it) is no onset and counts 0 in every mean; a block is an onset when its energy is above
//! [`RISE`] times the mean of the [`HISTORY`] blocks before it plus [`FLOOR`], and at least
//! [`GAP`] blocks after the onset before it; its frame is the first of that block and the next
//! whose magnitude (the largest of its sides', a value not finite counting 0) reaches a quarter
//! of their peak. Every sum is taken in frame order, side by side, so the generator gives the
//! same frames bit for bit.
//!
//! Find hits reads the same rule at another rise: [`Energies`] holds what the rule needs of a
//! sound that no rise changes (each block's energy, the mean it is held to and the frame its hit
//! would be at), made once off the window's thread, and [`Energies::pick`] the hits for a rise,
//! cheap enough to run as a slider moves. A sensitivity from 0 to 100 picks the rise
//! ([`rise_at`]); 50 is [`RISE`] itself, so the hits there are these onsets.

use dawsome_engine::dsp::edits::rising_zero_crossing_in;
use dawsome_engine::dsp::sampler::SampleBuffer;
use dawsome_engine::project::MAX_SENSITIVITY;

/// Frames each energy is taken over.
pub const BLOCK: usize = 128;

/// The blocks before a block whose mean energy it is held to (those before the sound count as
/// silence).
pub const HISTORY: usize = 16;

/// How many times the mean before it a block's energy must be. Why 2.5: a step up of 6 dB (4
/// times the energy) is a hit, one of 2 dB (1.6 times) is not; 2.5 lies between them by the
/// same factor either way.
pub const RISE: f64 = 2.5;

/// The energy a block must be above besides: a block of 128 frames at -60 dBFS RMS, so noise in
/// a quiet passage is no hit.
pub const FLOOR: f64 = 1.28e-4;

/// The fewest blocks from one onset to the next (64 ms at 48 kHz): a hit's own ringing is not
/// another.
pub const GAP: usize = 24;

/// The rise a Find hits sensitivity `sensitivity` (0 to [`MAX_SENSITIVITY`], more past it
/// counting as it) holds a block to: 210 / (s + 20) − 0.5. Why this curve: it gives [`RISE`]
/// exactly at 50 (210 / 70 is 3 and 3 − 0.5 is 2.5, each exact in f64), 10 at 0 (a block ten
/// times the mean before it: only the clearest hits) and 1.25 at 100 (a rise of 1 dB; at 1 or
/// under, the small wobble of any steady sound would be a hit); it falls ever more slowly
/// towards that end, as a rise in dB does, and is +, −, ÷ alone, so every platform and the
/// generator give its bits. Known answers: `gen_p42_expected.py`'s "rise".
pub fn rise_at(sensitivity: u8) -> f64 {
    210.0 / (f64::from(sensitivity.min(MAX_SENSITIVITY)) + 20.0) - 0.5
}

/// A hit [`Energies::pick`] found: its frame (as the onsets are) and its strength, the energy of
/// its block over the mean it was held to plus [`FLOOR`]: finite, and of two hits out of silence
/// the louder is the stronger. What keeps the strongest when there are too many.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub frame: u64,
    pub strength: f64,
}

/// One block of a sound as the onset rule reads it: its energy, the mean of the blocks before
/// it it is held to, and the frame its hit would be at (none for a block at or under the floor,
/// or not finite: no rise makes one a hit).
#[derive(Debug, Clone, Copy)]
struct Block {
    level: f64,
    mean: f64,
    frame: Option<u64>,
}

/// What the onset rule needs of a sound that no rise changes, one entry per block of [`BLOCK`]
/// frames: made once for a sound (a three-minute stereo sound is 67,500 blocks, 1.6 MB), then
/// [`pick`](Self::pick) gives the hits for any rise.
#[derive(Debug, Clone, Default)]
pub struct Energies {
    blocks: Vec<Block>,
}

impl Energies {
    /// Those of the interleaved `samples` of `channels` sides. Read in place, block by block.
    pub fn of_samples(samples: &[f32], channels: u8) -> Self {
        let sides = usize::from(channels.max(1));
        let span = BLOCK * sides;
        let energy: Vec<f64> = samples
            .chunks(span)
            .map(|block| {
                block.iter().fold(0.0, |sum, &value| {
                    let value = f64::from(value);
                    sum + value * value
                })
            })
            .collect();
        let blocks = energy
            .iter()
            .enumerate()
            .map(|(index, &level)| {
                let before = energy[index.saturating_sub(HISTORY)..index]
                    .iter()
                    .filter(|level| level.is_finite())
                    .fold(0.0, |sum, level| sum + level);
                // At or under the floor a block is no hit at any rise (a rise times a mean is
                // never under 0), so only those over it need the frame their hit would be at.
                let frame = (level.is_finite() && level > FLOOR).then(|| {
                    let start = index * span;
                    let window = &samples[start..(start + 2 * span).min(samples.len())];
                    let magnitudes = || window.chunks(sides).map(magnitude);
                    let quarter = magnitudes().fold(0.0_f64, f64::max) * 0.25;
                    // The loudest frame reaches its own quarter, so there is always one.
                    let offset = magnitudes().position(|level| level >= quarter).unwrap_or(0);
                    (index * BLOCK + offset) as u64
                });
                Block {
                    level,
                    mean: before / HISTORY as f64,
                    frame,
                }
            })
            .collect();
        Self { blocks }
    }

    /// The hits at `rise` (at least 0), rising by frame: each block above `rise` times the mean
    /// before it plus [`FLOOR`], [`GAP`] blocks at least after the hit before it.
    pub fn pick(&self, rise: f64) -> Vec<Hit> {
        let mut found = Vec::new();
        let mut last: Option<usize> = None;
        for (index, block) in self.blocks.iter().enumerate() {
            if last.is_some_and(|last| index - last < GAP) {
                continue;
            }
            let Some(frame) = block.frame else {
                continue;
            };
            if block.level <= rise * block.mean + FLOOR {
                continue;
            }
            found.push(Hit {
                frame,
                strength: block.level / (block.mean + FLOOR),
            });
            last = Some(index);
        }
        found
    }

    /// Whether some block is over [`FLOOR`] (and finite): a sound, not silence, whether or not
    /// any rise finds a hit in it. What tempo detection's length guess asks of a sound.
    pub fn sounding(&self) -> bool {
        self.blocks.iter().any(|block| block.frame.is_some())
    }
}

/// `hits` as Find hits places slice markers at them on the sound of the interleaved `samples`
/// of `channels` sides: each frame snapped to the nearest rising zero crossing within `reach`
/// frames ([`rising_zero_crossing_in`], as a hand-placed marker snaps), with its strength; what
/// `dawsome_engine::edit::sound_edits::found_markers` keeps of them. The onsets themselves (the
/// transient marks, warp markers, Quantize audio) are never snapped.
pub fn snapped(hits: &[Hit], samples: &[f32], channels: u8, reach: u64) -> Vec<(u64, f64)> {
    let sides = usize::from(channels.max(1));
    hits.iter()
        .map(|hit| {
            let frame = rising_zero_crossing_in(samples, sides, hit.frame, reach);
            (frame, hit.strength)
        })
        .collect()
}

/// The onsets of `sound`, rising, in its frames.
pub fn of(sound: &SampleBuffer) -> Vec<u64> {
    of_samples(sound.samples(), sound.channels())
}

/// The onsets of the interleaved `samples` of `channels` sides: a sound held as frames to edit
/// rather than as a [`SampleBuffer`] (the sample editor's): the hits at [`RISE`].
pub fn of_samples(samples: &[f32], channels: u8) -> Vec<u64> {
    let hits = Energies::of_samples(samples, channels).pick(RISE);
    hits.into_iter().map(|hit| hit.frame).collect()
}

/// The largest magnitude of one frame's sides, a value not finite counting 0.
fn magnitude(frame: &[f32]) -> f64 {
    frame
        .iter()
        .map(|&value| f64::from(value))
        .filter(|value| value.is_finite())
        .fold(0.0, |peak, value| peak.max(value.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_and_an_empty_sound_hold_no_onset() {
        assert!(of(&SampleBuffer::mono(vec![0.0; 10_000])).is_empty());
        assert!(of(&SampleBuffer::mono(Vec::new())).is_empty());
        // Below the floor: a block at about -66 dBFS.
        assert!(of(&SampleBuffer::mono(vec![0.0005; 10_000])).is_empty());
    }

    // A click in the sound's last, short block is found there.
    #[test]
    fn a_click_in_the_last_short_block_is_found() {
        let mut values = vec![0.0; 1000];
        values[990] = 0.5;
        assert_eq!(of(&SampleBuffer::mono(values)), [990]);
    }

    // A click on the right side alone of a stereo sound is found, at its frame.
    #[test]
    fn a_click_on_one_side_is_found() {
        let mut values = vec![0.0; 2 * 4000];
        values[2 * 3000 + 1] = -0.5;
        assert_eq!(of(&SampleBuffer::stereo(values)), [3000]);
    }

    // The sensitivity's rise, its ends and its middle exact (gen_p42's "rise" holds every one).
    #[test]
    fn the_sensitivity_picks_the_rise_with_its_middle_on_the_onsets_own() {
        assert_eq!(rise_at(50).to_bits(), RISE.to_bits());
        assert_eq!((rise_at(0), rise_at(100)), (10.0, 1.25));
        assert_eq!(rise_at(200), rise_at(100), "past 100 counts as 100");
        assert!((0..100).all(|s| rise_at(s) > rise_at(s + 1)));
    }

    // How long `pick` takes on a three-minute stereo sound (48 kHz, music-like: a busy noise
    // under clicks), the energies made once: what the slider pays each move. Printed, not held
    // (a time is the machine's); `cargo test -p dawsome-media --release pick_takes -- --ignored
    // --nocapture`.
    #[test]
    #[ignore = "a timing to print, not a check"]
    fn pick_takes_microseconds_on_three_minutes() {
        let frames = 3 * 60 * 48_000;
        let mut seed = 1_u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f32::from(u16::try_from(seed >> 16).unwrap_or(0)) / 65536.0 - 0.5
        };
        let values: Vec<f32> = (0..2 * frames)
            .map(|at| noise() * if (at / 2) % 12_000 < 300 { 1.0 } else { 0.2 })
            .collect();
        let made = std::time::Instant::now();
        let energies = Energies::of_samples(&values, 2);
        let made = made.elapsed();
        let runs = 50;
        let started = std::time::Instant::now();
        let mut found = 0;
        for run in 0..runs {
            found += energies
                .pick(rise_at(u8::try_from(run * 2).unwrap_or(100)))
                .len();
        }
        let each = started.elapsed() / runs;
        println!("energies made in {made:?}; pick {each:?} a run ({found} hits in all)");
    }
}
