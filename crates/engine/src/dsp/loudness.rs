//! Loudness and peaks as ITU-R BS.1770-5 and EBU Tech 3341 and 3342 define them: momentary
//! (400 ms) and short-term (3 s) loudness, the integrated loudness of a whole programme (gated)
//! in LUFS, the loudness range in LU, the true peak in dBTP and the sample peak in dBFS.
//!
//! Two halves, so the per-sample work can run on the audio thread and the rest elsewhere:
//! - [`Measurer`]: frames in, a [`Record`] out every 10 ms (the K-weighted power and the peaks
//!   of that stretch). Fixed arrays only: nothing touches the heap from construction on, and the
//!   state moves sample by sample, so the records are the same bits for any block split.
//! - [`Programme`]: records in, readings out. Momentary and short-term come from the latest
//!   records; the integrated loudness and the loudness range gate every 100 ms block of the
//!   programme, which it keeps, so it allocates and never runs on the audio thread.
//!
//! [`Loudness`] is both together, for a render, where every frame is programme.
//!
//! Three rules beyond the documents' text: a NaN or infinite sample is counted and measured as
//! silence (in the filters it would never leave, and it would hide every peak); a side's true
//! peak is never below its sample peak (the interpolator's phases fall between the samples, so
//! a lone peak, or one on the last frames, reads lower through them alone); and a filter's two
//! states are set to 0.0 together once both are under 1e-30 in size, so silence after a sound
//! reads and costs what silence does.
//!
//! At 48 kHz the K-weighting is BS.1770-5's Tables 1 and 2 (to within 1e-14). At other rates it
//! is the 48 kHz filter's analog prototype derived again for the rate, as the meters built on
//! the same public reference do, not a filter fitted to the tables' response. For any steady
//! tone from 20 Hz to 20 kHz it reads within 0.01 LU of that response at 44.1 and 48 kHz and up
//! to 0.05 LU low at 88.2 kHz and above; below 44.1 kHz it reads high, by up to 0.1 LU at
//! 22.05 kHz, 0.3 LU at 11.025 kHz and 0.51 LU at 8 kHz (where a tone near 1.2 kHz reads up to
//! 0.04 LU low instead). tests/fixtures/gen_p40_expected.py computes these bounds and fails
//! when they no longer hold.
//!
//! Known answers: tests/fixtures/gen_p40_expected.py, which implements the same text in Python
//! (the EBU cases and the cases beyond them). All arithmetic is f64 in the order written there.

use std::f64::consts::PI;

/// Records a second: each holds 10 ms of frames.
pub const RECORDS_PER_SECOND: u32 = 100;

/// Records in a momentary window (400 ms) and in a short-term window (3 s), EBU Tech 3341 2.2.
const MOMENTARY: usize = 40;
const SHORT_TERM: usize = 300;
/// Records between two gating blocks (100 ms: blocks of 400 ms overlapping by 75 %,
/// BS.1770-5 Annex 1) and between two short-term values for the range (10 a second, Tech 3342
/// 3.1).
const HOP: u64 = 10;

/// BS.1770-5 eq. (2): the offset that cancels the K-weighting's gain at 997 Hz.
const OFFSET: f64 = -0.691;
/// BS.1770-5 eq. (6) and Tech 3342 3.1: the absolute gate, LUFS.
const ABSOLUTE_GATE: f64 = -70.0;
/// BS.1770-5 eq. (6): the relative gate, LU below the absolute-gated loudness.
const RELATIVE_GATE: f64 = -10.0;
/// Tech 3342 3.1: the loudness range's relative gate and its percentiles.
const RANGE_GATE: f64 = -20.0;
const RANGE_LOW: usize = 10;
const RANGE_HIGH: usize = 95;

/// The K-weighting's two stages as fitted analog filters (ebur128.c, MIT; see
/// licenses/THIRD_PARTY.md), whose bilinear transform gives BS.1770-5 Tables 1 and 2 at
/// 48 kHz; at other rates it is close to the tables' response, not equal to it (module doc).
const SHELF_F0: f64 = 1681.974450955533;
const SHELF_G: f64 = 3.999843853973347;
const SHELF_Q: f64 = 0.7071752369554196;
const SHELF_VB_EXPONENT: f64 = 0.4996667741545416;
const HIGH_PASS_F0: f64 = 38.13547087602444;
const HIGH_PASS_Q: f64 = 0.5003270373238773;

/// Taps per phase of the true-peak interpolator.
const TAPS: usize = 12;
/// BS.1770-5 Annex 2 section 3: the 48-tap, 4-phase interpolating FIR, each phase's column top
/// to bottom. Every tap is a multiple of 1/8192, exact in f64. No 12.04 dB attenuation: "not
/// necessary if the calculations are performed in floating point".
const PHASES: [[f64; TAPS]; 4] = [
    [
        0.0017089843750,
        0.0109863281250,
        -0.0196533203125,
        0.0332031250000,
        -0.0594482421875,
        0.1373291015625,
        0.9721679687500,
        -0.1022949218750,
        0.0476074218750,
        -0.0266113281250,
        0.0148925781250,
        -0.0083007812500,
    ],
    [
        -0.0291748046875,
        0.0292968750000,
        -0.0517578125000,
        0.0891113281250,
        -0.1665039062500,
        0.4650878906250,
        0.7797851562500,
        -0.2003173828125,
        0.1015625000000,
        -0.0582275390625,
        0.0330810546875,
        -0.0189208984375,
    ],
    [
        -0.0189208984375,
        0.0330810546875,
        -0.0582275390625,
        0.1015625000000,
        -0.2003173828125,
        0.7797851562500,
        0.4650878906250,
        -0.1665039062500,
        0.0891113281250,
        -0.0517578125000,
        0.0292968750000,
        -0.0291748046875,
    ],
    [
        -0.0083007812500,
        0.0148925781250,
        -0.0266113281250,
        0.0476074218750,
        -0.1022949218750,
        0.9721679687500,
        0.1373291015625,
        -0.0594482421875,
        0.0332031250000,
        -0.0196533203125,
        0.0109863281250,
        0.0017089843750,
    ],
];
/// From this rate up, every other phase (2x over-sampling) is enough (BS.1770-5 Annex 2).
const TWO_TIMES_FROM: u32 = 96_000;
/// A filter's two states are set to 0.0 together once both are under this in size. Why: after a
/// sound the state decays into subnormal numbers that never reach zero, and arithmetic on them
/// is slow on most processors. 1e-30 is 600 dB under full scale, far below anything the
/// readings can show.
const TINY: f64 = 1e-30;

/// 10 ms of measurement: what the audio thread hands on. 40 bytes, `Copy`, so a ring of them
/// costs nothing to fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    /// The sum over the record's frames of yL² + yR², y the K-weighted signal (both channels
    /// weigh 1.0).
    pub power: f64,
    pub frames: u32,
    /// The largest |x| of each side.
    pub sample_peak: [f32; 2],
    /// The largest |interpolated x| of each side, never below its sample peak.
    pub true_peak: [f32; 2],
    /// Samples, both sides together, that were NaN or infinite and were measured as 0.0.
    pub non_finite: u32,
    /// The first record after the measurer started or restarted: a new run begins, and no
    /// window spans the two.
    pub start: bool,
    /// A partial record that ended a run: its peaks count, its power does not (no window takes
    /// a part of a record).
    pub last: bool,
    /// Every frame of the record was programme (the transport played): only such records feed
    /// the integrated loudness and the loudness range.
    pub playing: bool,
}

/// One biquad's coefficients, run in transposed direct form II.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

impl Biquad {
    fn run(&self, state: &mut [f64; 2], x: f64) -> f64 {
        let y = self.b[0] * x + state[0];
        let next = [
            self.b[1] * x - self.a[0] * y + state[1],
            self.b[2] * x - self.a[1] * y,
        ];
        // Both states to 0.0 together, only once both are under TINY: zeroing one alone kicks
        // the other's slow mode back up, and the pair never settles. A select, not a jump, the
        // same for any block split.
        let settled = next[0].abs() < TINY && next[1].abs() < TINY;
        *state = if settled { [0.0; 2] } else { next };
        y
    }
}

/// Both K-weighting stages at `rate`: the bilinear transform of the fitted shelf and high-pass.
fn k_weighting(rate: u32) -> [Biquad; 2] {
    let rate = f64::from(rate);
    let k = (PI * SHELF_F0 / rate).tan();
    let vh = 10f64.powf(SHELF_G / 20.0);
    let vb = vh.powf(SHELF_VB_EXPONENT);
    let a0 = 1.0 + k / SHELF_Q + k * k;
    let shelf = Biquad {
        b: [
            (vh + vb * k / SHELF_Q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / SHELF_Q + k * k) / a0,
        ],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / SHELF_Q + k * k) / a0],
    };
    let k = (PI * HIGH_PASS_F0 / rate).tan();
    let d = 1.0 + k / HIGH_PASS_Q + k * k;
    let high_pass = Biquad {
        b: [1.0, -2.0, 1.0],
        a: [2.0 * (k * k - 1.0) / d, (1.0 - k / HIGH_PASS_Q + k * k) / d],
    };
    [shelf, high_pass]
}

/// One side's running state: both filters' and the interpolator's history, newest first.
#[derive(Clone, Copy, Default)]
struct Side {
    shelf: [f64; 2],
    high_pass: [f64; 2],
    history: [f64; TAPS],
}

/// The per-sample half: K-weighting, true peak and sample peak, bucketed into 10 ms records.
///
/// Record k of a run holds frames `[B_k, B_k+1)` after the (re)start, `B_k = floor(k·rate/100)`
/// in integer arithmetic: 480 frames at 48 kHz, 441 at 44.1 kHz, 220 and 221 in turn at
/// 22.05 kHz. Why integer: exact at every rate, as the tick-to-sample rule is.
pub struct Measurer {
    rate: u32,
    weighting: [Biquad; 2],
    /// 1 below 96 kHz (four phases), 2 from it (phases 0 and 2).
    phase_step: usize,
    sides: [Side; 2],
    /// The record being filled, counted from the (re)start, its length and the frames in it.
    record: u64,
    length: u32,
    filled: u32,
    power: f64,
    sample_peak: [f32; 2],
    true_peak: [f64; 2],
    non_finite: u32,
    start: bool,
    playing: bool,
}

impl Measurer {
    /// A measurer at `rate` frames a second, started. A project's rate is 8 000 to 384 000;
    /// a rate under 100 is taken as 100, where a record would otherwise hold no frame.
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(RECORDS_PER_SECOND);
        let mut measurer = Self {
            rate,
            weighting: k_weighting(rate),
            phase_step: if rate < TWO_TIMES_FROM { 1 } else { 2 },
            sides: [Side::default(); 2],
            record: 0,
            length: 0,
            filled: 0,
            power: 0.0,
            sample_peak: [0.0; 2],
            true_peak: [0.0; 2],
            non_finite: 0,
            start: true,
            playing: true,
        };
        measurer.restart();
        measurer
    }

    /// Starts again: the filters and the interpolator from silence, a new grid, and the next
    /// record a run's `start`. Whatever was in the record being filled is dropped.
    pub fn restart(&mut self) {
        self.sides = [Side::default(); 2];
        self.record = 0;
        self.length = self.record_length(0);
        self.filled = 0;
        self.power = 0.0;
        self.sample_peak = [0.0; 2];
        self.true_peak = [0.0; 2];
        self.non_finite = 0;
        self.start = true;
        self.playing = true;
    }

    /// Measures `frames`, handing each record to `emit` as it fills. `playing`: these frames
    /// are programme (the transport plays); a record is played only when all its frames were.
    pub fn process(
        &mut self,
        mut frames: &[[f32; 2]],
        playing: bool,
        emit: &mut impl FnMut(Record),
    ) {
        while !frames.is_empty() {
            let room = (self.length - self.filled) as usize;
            let (now, rest) = frames.split_at(room.min(frames.len()));
            self.accumulate(now);
            // At most a record's frames, 3 841 at 384 kHz.
            self.filled += now.len() as u32;
            self.playing &= playing;
            if self.filled == self.length {
                emit(self.close(false));
            }
            frames = rest;
        }
    }

    /// Ends the run: the partial record, if any frames are in it, goes to `emit` as `last`;
    /// then [`Measurer::restart`].
    pub fn finish(&mut self, emit: &mut impl FnMut(Record)) {
        if self.filled > 0 {
            emit(self.close(true));
        }
        self.restart();
    }

    fn accumulate(&mut self, frames: &[[f32; 2]]) {
        let [shelf, high_pass] = self.weighting;
        let mut power = self.power;
        for frame in frames {
            let mut weighted = [0.0f64; 2];
            for (side, (&sample, state)) in frame.iter().zip(&mut self.sides).enumerate() {
                let finite = sample.is_finite();
                self.non_finite += u32::from(!finite);
                let sample = if finite { sample } else { 0.0 };
                let x = f64::from(sample);
                let y = high_pass.run(&mut state.high_pass, shelf.run(&mut state.shelf, x));
                weighted[side] = y;
                self.sample_peak[side] = self.sample_peak[side].max(sample.abs());
                state.history.copy_within(..TAPS - 1, 1);
                state.history[0] = x;
                let mut peak = self.true_peak[side];
                for phase in PHASES.iter().step_by(self.phase_step) {
                    let mut u = 0.0;
                    for (tap, past) in phase.iter().zip(&state.history) {
                        u += tap * past;
                    }
                    peak = peak.max(u.abs());
                }
                self.true_peak[side] = peak;
            }
            power += weighted[0] * weighted[0] + weighted[1] * weighted[1];
        }
        self.power = power;
    }

    /// The record filled so far, its state cleared for the next one. A side's true peak is
    /// taken as at least its sample peak here, once a record, so it is the same for any split.
    fn close(&mut self, last: bool) -> Record {
        // Held at f32's largest value: the interpolated peak of samples near it can lie above,
        // and would narrow to infinity.
        let true_peak = [0, 1].map(|side| {
            let peak = self.true_peak[side].max(f64::from(self.sample_peak[side]));
            peak.min(f64::from(f32::MAX)) as f32
        });
        let record = Record {
            power: self.power,
            frames: self.filled,
            sample_peak: self.sample_peak,
            true_peak,
            non_finite: self.non_finite,
            start: self.start,
            last,
            playing: self.playing,
        };
        self.record += 1;
        self.length = self.record_length(self.record);
        self.filled = 0;
        self.power = 0.0;
        self.sample_peak = [0.0; 2];
        self.true_peak = [0.0; 2];
        self.non_finite = 0;
        self.start = false;
        self.playing = true;
        record
    }

    /// The frames of record `k`: `B_k+1 − B_k`, at least 1 from a rate of 100.
    fn record_length(&self, k: u64) -> u32 {
        let edge = |k: u64| u128::from(k) * u128::from(self.rate) / u128::from(RECORDS_PER_SECOND);
        // Two edges differ by at most rate/100 + 1, 3 841 at 384 kHz.
        (edge(k + 1) - edge(k)) as u32
    }
}

/// What a programme read: `None` stands for −∞ (silence) and for a gate nothing passed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub integrated_lufs: Option<f64>,
    pub loudness_range_lu: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
    pub sample_peak_dbfs: Option<f64>,
    /// Every frame measured, partial records too.
    pub frames: u64,
    pub seconds: f64,
    /// Samples that were not numbers (NaN or infinite), measured as silence.
    pub non_finite_samples: u64,
}

/// The reading half: records in, loudness and peaks out.
///
/// Within a run (the records from one `start` to the next) the last 300 whole records are kept
/// in a ring; `z(n)` is the sum of the last n records' powers over the sum of their frames.
/// Momentary is `z(40)` once the run holds 40 records, short-term `z(300)` once it holds 300.
/// Every 10 played records in a row (and 40 or more), `z(40)` is a gating block; every 10 (and
/// 300 or more), `z(300)` a short-term value for the range. A record that was not played breaks
/// the row, so blocks and windows never take one, nor span two runs.
pub struct Programme {
    rate: u32,
    recent: [(f64, u32); SHORT_TERM],
    /// Where the next record goes in `recent`.
    next: usize,
    /// Whole records in this run, and how many of the latest were played in a row.
    count: u64,
    streak: u64,
    momentary: Option<f64>,
    short_term: Option<f64>,
    /// `z` of every gating block and every short-term value for the range, since the reset.
    blocks: Vec<f64>,
    windows: Vec<f64>,
    sample_peak: f32,
    true_peak: f32,
    frames: u64,
    non_finite: u64,
}

impl Programme {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate.max(RECORDS_PER_SECOND),
            recent: [(0.0, 0); SHORT_TERM],
            next: 0,
            count: 0,
            streak: 0,
            momentary: None,
            short_term: None,
            blocks: Vec::new(),
            windows: Vec::new(),
            sample_peak: 0.0,
            true_peak: 0.0,
            frames: 0,
            non_finite: 0,
        }
    }

    pub fn absorb(&mut self, record: Record) {
        self.frames += u64::from(record.frames);
        self.non_finite += u64::from(record.non_finite);
        self.sample_peak = record
            .sample_peak
            .into_iter()
            .fold(self.sample_peak, f32::max);
        self.true_peak = record.true_peak.into_iter().fold(self.true_peak, f32::max);
        if record.start {
            self.count = 0;
            self.streak = 0;
            self.momentary = None;
            self.short_term = None;
        }
        if record.last {
            return;
        }
        self.recent[self.next] = (record.power, record.frames);
        self.next = (self.next + 1) % SHORT_TERM;
        self.count += 1;
        self.streak = if record.playing { self.streak + 1 } else { 0 };
        let row = self.streak.is_multiple_of(HOP);
        if self.count >= MOMENTARY as u64 {
            let z = self.window(MOMENTARY);
            self.momentary = loudness(z);
            if row && self.streak >= MOMENTARY as u64 {
                self.blocks.push(z);
            }
        }
        if self.count >= SHORT_TERM as u64 {
            let z = self.window(SHORT_TERM);
            self.short_term = loudness(z);
            if row && self.streak >= SHORT_TERM as u64 {
                self.windows.push(z);
            }
        }
    }

    /// `z(n)`: the last `n` records' powers over their frames, summed oldest first.
    fn window(&self, n: usize) -> f64 {
        let (mut power, mut frames) = (0.0, 0u64);
        for back in (1..=n).rev() {
            let (p, f) = self.recent[(self.next + SHORT_TERM - back) % SHORT_TERM];
            power += p;
            frames += u64::from(f);
        }
        power / frames as f64
    }

    /// The latest momentary loudness (LUFS): none before 400 ms of a run, or for silence.
    pub fn momentary(&self) -> Option<f64> {
        self.momentary
    }

    /// The latest short-term loudness (LUFS): none before 3 s of a run, or for silence.
    pub fn short_term(&self) -> Option<f64> {
        self.short_term
    }

    /// Forgets the programme: readings, blocks, windows, peaks and frames.
    pub fn reset(&mut self) {
        self.count = 0;
        self.streak = 0;
        self.momentary = None;
        self.short_term = None;
        self.blocks.clear();
        self.windows.clear();
        self.sample_peak = 0.0;
        self.true_peak = 0.0;
        self.frames = 0;
        self.non_finite = 0;
    }

    pub fn summary(&self) -> Summary {
        Summary {
            integrated_lufs: integrated(&self.blocks),
            loudness_range_lu: loudness_range(&self.windows),
            true_peak_dbtp: decibels(self.true_peak),
            sample_peak_dbfs: decibels(self.sample_peak),
            frames: self.frames,
            seconds: self.frames as f64 / f64::from(self.rate),
            non_finite_samples: self.non_finite,
        }
    }
}

/// BS.1770-5 eq. (2) for one mean square: none for silence.
fn loudness(z: f64) -> Option<f64> {
    (z > 0.0).then(|| OFFSET + 10.0 * z.log10())
}

fn decibels(peak: f32) -> Option<f64> {
    (peak > 0.0).then(|| 20.0 * f64::from(peak).log10())
}

/// The sum and count of `values`, summed in order.
fn total(values: impl Iterator<Item = f64>) -> (f64, usize) {
    values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1))
}

/// BS.1770-5 eq. (5)-(7): the blocks above the absolute gate set the relative gate, and the
/// blocks above both give the loudness. Gates are strict (`l_j > Γ`).
fn integrated(blocks: &[f64]) -> Option<f64> {
    let above = |gate: f64| {
        blocks
            .iter()
            .copied()
            .filter(move |&z| loudness(z).is_some_and(|l| l > ABSOLUTE_GATE && l > gate))
    };
    let (sum, count) = total(above(ABSOLUTE_GATE));
    if count == 0 {
        return None;
    }
    let gate = OFFSET + 10.0 * (sum / count as f64).log10() + RELATIVE_GATE;
    let (sum, count) = total(above(gate));
    (count > 0).then(|| OFFSET + 10.0 * (sum / count as f64).log10())
}

/// EBU Tech 3342 section 5: the short-term levels at or above −70 LUFS set a gate 20 LU under
/// their power mean; of those at or above it, the 95th percentile less the 10th, each the
/// sorted value at MATLAB's round((n−1)·p/100 + 1), halves up, here in integers.
fn loudness_range(windows: &[f64]) -> Option<f64> {
    let levels = || {
        windows
            .iter()
            .filter_map(|&z| loudness(z))
            .filter(|&level| level >= ABSOLUTE_GATE)
    };
    let (sum, count) = total(levels().map(|level| 10f64.powf(level / 10.0)));
    if count == 0 {
        return None;
    }
    let gate = 10.0 * (sum / count as f64).log10() + RANGE_GATE;
    let mut kept: Vec<f64> = levels().filter(|&level| level >= gate).collect();
    kept.sort_by(f64::total_cmp);
    let last = kept.len().checked_sub(1)?;
    let percentile = |p: usize| kept[(last * p + 50) / 100];
    Some(percentile(RANGE_HIGH) - percentile(RANGE_LOW))
}

/// [`Measurer`] and [`Programme`] together: a render's loudness, every frame programme.
pub struct Loudness {
    measurer: Measurer,
    programme: Programme,
}

impl Loudness {
    pub fn new(rate: u32) -> Self {
        Self {
            measurer: Measurer::new(rate),
            programme: Programme::new(rate),
        }
    }

    pub fn feed(&mut self, frames: &[[f32; 2]]) {
        let Self {
            measurer,
            programme,
        } = self;
        measurer.process(frames, true, &mut |record| programme.absorb(record));
    }

    /// Ends the programme's run: the last partial record's peaks and frames count.
    pub fn finish(&mut self) {
        let Self {
            measurer,
            programme,
        } = self;
        measurer.finish(&mut |record| programme.absorb(record));
    }

    /// Starts over: a new run and a forgotten programme.
    pub fn reset(&mut self) {
        self.measurer.restart();
        self.programme.reset();
    }

    pub fn programme(&self) -> &Programme {
        &self.programme
    }

    pub fn summary(&self) -> Summary {
        self.programme.summary()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds `signal` at `rate`, then 11 s of digital silence a record at a time, and holds what
    /// follows to silence: within 1 s every filter state and the interpolator's history are
    /// exactly 0.0, and they stay so for every record of the next 10 s; those records' power is
    /// exactly 0; momentary and short-term read none once their windows hold only such records.
    fn settles(rate: u32, signal: &[[f32; 2]], what: &str) {
        let mut measurer = Measurer::new(rate);
        let mut programme = Programme::new(rate);
        measurer.process(signal, true, &mut |record| programme.absorb(record));
        let at_rest = |measurer: &Measurer| {
            measurer.sides.iter().all(|side| {
                side.shelf == [0.0; 2] && side.high_pass == [0.0; 2] && side.history == [0.0; TAPS]
            })
        };
        assert!(!at_rest(&measurer), "{what}: the sound left no state");
        let chunk = (rate / RECORDS_PER_SECOND) as usize;
        let silence = vec![[0.0f32; 2]; chunk];
        let (mut settled, mut quiet) = (None, 0u64);
        for record in 0..1100 {
            let mut power = None;
            measurer.process(&silence, true, &mut |made| {
                power = Some(made.power);
                programme.absorb(made);
            });
            let power = power.expect("a record a chunk");
            if settled.is_none() {
                settled = at_rest(&measurer).then_some(record);
                continue;
            }
            assert!(
                at_rest(&measurer),
                "{what}: the state left 0.0 at record {record}"
            );
            assert_eq!(
                power.to_bits(),
                0,
                "{what}: record {record} has power {power:e}"
            );
            quiet += 1;
            if quiet >= MOMENTARY as u64 {
                assert_eq!(
                    programme.momentary(),
                    None,
                    "{what}: momentary at record {record}"
                );
            }
            if quiet >= SHORT_TERM as u64 {
                assert_eq!(
                    programme.short_term(),
                    None,
                    "{what}: short-term at record {record}"
                );
            }
        }
        let settled = settled.unwrap_or_else(|| panic!("{what}: the state never reached 0.0"));
        assert!(
            settled < 100,
            "{what}: the state took {settled} records to reach 0.0"
        );
        assert!(quiet >= 1000, "{what}: {quiet} silent records checked");
    }

    // A 1 kHz tone, a 40 Hz tone and a seeded noise burst, each 1 s, then silence, at 44.1 and
    // 48 kHz. Why three: the filters' two states must reach zero together, which one signal
    // can do by luck while another leaves one state to kick the other back up.
    #[test]
    fn silence_after_a_sound_reads_as_silence() {
        for rate in [44_100u32, 48_000] {
            let tone = |hz: f64, sides: [f64; 2]| -> Vec<[f32; 2]> {
                (0..rate)
                    .map(|n| {
                        let v = (2.0 * PI * hz * f64::from(n) / f64::from(rate)).sin();
                        sides.map(|gain| (gain * v) as f32)
                    })
                    .collect()
            };
            let mut state = 0x9e37_79b9_7f4a_7c15u64;
            let noise: Vec<[f32; 2]> = (0..rate)
                .map(|_| {
                    [0, 1].map(|_| {
                        state ^= state << 13;
                        state ^= state >> 7;
                        state ^= state << 17;
                        (state as f64 / u64::MAX as f64 - 0.5) as f32
                    })
                })
                .collect();
            settles(rate, &tone(1000.0, [0.7, 0.7]), &format!("1 kHz at {rate}"));
            settles(rate, &tone(40.0, [0.5, -0.25]), &format!("40 Hz at {rate}"));
            settles(rate, &noise, &format!("noise at {rate}"));
        }
    }

    // BS.1770-5 Tables 1 and 2 print the 48 kHz coefficients to 14 decimals; the fit gives
    // them to within that.
    #[test]
    fn the_fit_gives_the_tables_at_48_khz() {
        let [shelf, high_pass] = k_weighting(48_000);
        let table_1 = [
            1.53512485958697,
            -2.69169618940638,
            1.19839281085285,
            -1.69065929318241,
            0.73248077421585,
        ];
        let table_2 = [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621];
        let ours = |q: Biquad| [q.b[0], q.b[1], q.b[2], q.a[0], q.a[1]];
        for (got, table) in ours(shelf)
            .iter()
            .chain(&ours(high_pass))
            .zip(table_1.iter().chain(&table_2))
        {
            assert!((got - table).abs() < 1e-14, "{got} against {table}");
        }
    }

    // The record grid in integers: 441 frames at 44.1 kHz, 220 and 221 in turn at 22.05 kHz.
    #[test]
    fn records_follow_the_integer_grid() {
        let lengths = |rate| {
            let measurer = Measurer::new(rate);
            (0..4)
                .map(|k| measurer.record_length(k))
                .collect::<Vec<_>>()
        };
        assert_eq!(lengths(44_100), [441; 4]);
        assert_eq!(lengths(22_050), [220, 221, 220, 221]);
        assert_eq!(lengths(384_000), [3840; 4]);
    }
}
