//! The Meters window's spectrum, pure: the master's frames in, each frequency bin's level out, as
//! its two curves show them (the averaged level and its hold). No widgets, no clock of its own:
//! the app hands it the frames the player put on the spectrum ring and the time of each update,
//! and `ui/meters_layout.rs` places what it reads.
//!
//! Each update with new frames reads the newest 4096 of them, mono as (L + R)/2, through a
//! periodic Hann window and a real FFT: bin k (1 ≤ k < 2048) lies at k·rate/4096 Hz and reads
//! `20·log10(max(2·|X_k|/Σw, 10⁻⁶))` dB, Σw = 2048, so a full-scale sine on a bin's centre reads
//! 0 dB there and silence −120. The shown level rises at once and falls toward a lower one with
//! a time constant of 0.3 s; the hold keeps a bin's highest level 1.5 s, then falls 20 dB/s.
//! Tilt adds 4.5 dB per octave about 1 kHz to both. Everything is made when the window opens;
//! an update touches no heap.

use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

/// The frames each analysis reads, the newest: 85 ms at 48 kHz, its bins 11.7 Hz apart.
pub const WINDOW: usize = 4096;
/// The bins the FFT gives a level: 0 up to, not including, the one at half the rate.
const BINS: usize = WINDOW / 2;
/// The level of silence, 20·log10(10⁻⁶): no bin reads lower.
pub const FLOOR_DB: f32 = -120.0;
/// The spectrum shows 20 Hz to 20 kHz (where the rate reaches) and 0 dB down to this.
pub const LOWEST_HZ: f32 = 20.0;
pub const HIGHEST_HZ: f32 = 20_000.0;
pub const SHOWN_FLOOR_DB: f32 = -90.0;
/// How fast the shown level falls toward a lower one: its time constant.
const RELEASE_SECONDS: f32 = 0.3;
/// The longest step the shown level takes at once. Why: an update after a pause (a tick
/// missed, the audio check's 500 ms) then falls as far as one 10 Hz update would.
const LONGEST_STEP: Duration = Duration::from_millis(100);
/// How long a hold stays at its level, and how fast it falls after: the peak meters' rate.
const HOLD_SECONDS: f32 = 1.5;
const HOLD_FALL_DB_PER_SECOND: f32 = 20.0;
/// Tilt: dB per octave, 0 at 1 kHz.
const TILT_DB_PER_OCTAVE: f32 = 4.5;
const TILT_PIVOT_HZ: f32 = 1000.0;
/// No frames for this long: the player stopped handing them out (its device went), so the
/// levels fall as for silence rather than hold the last sound up for ever.
const STARVED: Duration = Duration::from_millis(500);
/// The largest mono sample taken as it is (+120 dBFS); larger ones are taken as this. Why: the
/// FFT of 4096 samples near f32's largest would overflow to infinity.
const LOUDEST: f32 = 1.0e6;

/// The spectrum of the master's frames, made as the Meters window opens.
pub struct Spectrum {
    /// The frequency from one bin to the next: the rate over [`WINDOW`].
    bin_hz: f32,
    /// The bins the curves draw: from the first at or over 20 Hz to the last at or under 20 kHz
    /// and under half the rate.
    shown_bins: Range<usize>,
    fft: Arc<dyn RealToComplex<f32>>,
    /// The periodic Hann window, `0.5 − 0.5·cos(2πn/N)`.
    hann: Vec<f32>,
    /// The newest [`WINDOW`] mono samples, a ring: `next` is where the next goes, the oldest.
    history: Vec<f32>,
    next: usize,
    /// Whether frames came since the last analysis, and when they last came.
    fresh: bool,
    fed_at: Option<Instant>,
    /// The FFT's buffers, made by its plan.
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    /// Per bin: the last analysis's level, the shown level, the hold and the hold's time left,
    /// and Tilt's offset (bin 0 is never read).
    levels: Vec<f32>,
    shown: Vec<f32>,
    holds: Vec<f32>,
    hold_left: Vec<f32>,
    tilts: Vec<f32>,
    updated_at: Option<Instant>,
}

impl Spectrum {
    /// Silence, at a project rate of `rate`.
    pub fn new(rate: u32) -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW);
        let bin_hz = rate as f32 / WINDOW as f32;
        let first = ((LOWEST_HZ / bin_hz).ceil() as usize).max(1);
        let last = ((HIGHEST_HZ / bin_hz).floor() as usize).min(BINS - 1);
        let hann = (0..WINDOW)
            .map(|n| {
                let turn = std::f64::consts::TAU * n as f64 / WINDOW as f64;
                (0.5 - 0.5 * turn.cos()) as f32
            })
            .collect();
        let tilts = (0..BINS).map(|bin| tilt_db(bin as f32 * bin_hz)).collect();
        Self {
            bin_hz,
            shown_bins: first..(last + 1).max(first),
            input: fft.make_input_vec(),
            output: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            hann,
            history: vec![0.0; WINDOW],
            next: 0,
            fresh: false,
            fed_at: None,
            levels: vec![FLOOR_DB; BINS],
            shown: vec![FLOOR_DB; BINS],
            holds: vec![FLOOR_DB; BINS],
            hold_left: vec![0.0; BINS],
            tilts,
            updated_at: None,
        }
    }

    /// Takes the master's next frame. A sample that is not a number counts as silence, as the
    /// loudness meter counts it.
    pub fn push(&mut self, frame: [f32; 2]) {
        let [left, right] = frame.map(|sample| if sample.is_finite() { sample } else { 0.0 });
        // Halves first: L + R of two samples near f32's largest would overflow.
        let mono = (0.5 * left + 0.5 * right).clamp(-LOUDEST, LOUDEST);
        self.history[self.next] = mono;
        self.next = (self.next + 1) % WINDOW;
        self.fresh = true;
    }

    /// Reads the frames taken since the last update, if any, and moves the shown levels and
    /// the holds on to `now`.
    pub fn update(&mut self, now: Instant) {
        let step = self
            .updated_at
            .map_or(Duration::ZERO, |then| now.saturating_duration_since(then));
        self.updated_at = Some(now);
        if self.fresh {
            self.fresh = false;
            self.fed_at = Some(now);
            self.analyse();
        } else if self
            .fed_at
            .is_some_and(|fed| now.saturating_duration_since(fed) >= STARVED)
        {
            self.history.fill(0.0);
            self.levels.fill(FLOOR_DB);
        }
        self.settle(step);
    }

    /// The newest [`WINDOW`] samples, oldest first, through the window and the FFT, into each
    /// bin's level.
    fn analyse(&mut self) {
        let (newer, older) = self.history.split_at(self.next);
        let samples = older.iter().chain(newer);
        for ((input, &sample), &weight) in self.input.iter_mut().zip(samples).zip(&self.hann) {
            *input = sample * weight;
        }
        // The buffers are the plan's own, so their lengths always fit and this never fails.
        if self
            .fft
            .process_with_scratch(&mut self.input, &mut self.output, &mut self.scratch)
            .is_err()
        {
            return;
        }
        // 2·|X|/Σw with Σw = N/2, the periodic Hann window's sum.
        let scale = 4.0 / WINDOW as f32;
        for (level, bin) in self.levels.iter_mut().zip(&self.output).skip(1) {
            *level = 20.0 * (scale * bin.norm()).max(1.0e-6).log10();
        }
    }

    /// Moves each bin's shown level and hold on by `step` toward its level.
    fn settle(&mut self, step: Duration) {
        let seconds = step.as_secs_f32();
        let release = 1.0 - (-step.min(LONGEST_STEP).as_secs_f32() / RELEASE_SECONDS).exp();
        let bins = self
            .levels
            .iter()
            .zip(self.shown.iter_mut())
            .zip(self.holds.iter_mut().zip(self.hold_left.iter_mut()));
        for ((&level, shown), (hold, left)) in bins.skip(1) {
            *shown = if level >= *shown {
                level
            } else {
                *shown + (level - *shown) * release
            };
            if level >= *hold {
                *hold = level;
                *left = HOLD_SECONDS;
            } else {
                let falling = (seconds - *left).max(0.0);
                *left = (*left - seconds).max(0.0);
                *hold = (*hold - HOLD_FALL_DB_PER_SECOND * falling).max(level);
            }
        }
    }

    /// The bins the curves draw, low to high.
    pub fn shown_bins(&self) -> Range<usize> {
        self.shown_bins.clone()
    }

    /// The frequency from one bin to the next, Hz.
    pub fn bin_hz(&self) -> f32 {
        self.bin_hz
    }

    /// Bin `bin`'s shown level, dB, Tilt's offset added when `tilt`.
    pub fn shown(&self, bin: usize, tilt: bool) -> f32 {
        self.tilted(self.shown[bin], bin, tilt)
    }

    /// Bin `bin`'s hold, dB, Tilt's offset added when `tilt`.
    pub fn hold(&self, bin: usize, tilt: bool) -> f32 {
        self.tilted(self.holds[bin], bin, tilt)
    }

    fn tilted(&self, level: f32, bin: usize, tilt: bool) -> f32 {
        if tilt {
            level + self.tilts[bin]
        } else {
            level
        }
    }

    /// Whether a curve still shows over the spectrum's floor anywhere it is drawn, so the window
    /// needs more updates: about 1.5 + 4.5 s after a 0 dB bin falls silent (its hold).
    pub fn moving(&self, tilt: bool) -> bool {
        self.shown_bins()
            .any(|bin| self.hold(bin, tilt).max(self.shown(bin, tilt)) > SHOWN_FLOOR_DB)
    }
}

/// Tilt's offset at `hz`: 4.5 dB per octave, 0 at 1 kHz.
pub fn tilt_db(hz: f32) -> f32 {
    TILT_DB_PER_OCTAVE * (hz / TILT_PIVOT_HZ).log2()
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{PI, TAU};

    use super::*;
    use crate::counting_allocator::heap_calls_during;

    /// `WINDOW` frames of a sine at `dbfs` and `hz` on both sides at `rate`, then an update.
    fn reading(rate: u32, tones: &[(f64, f64)]) -> Spectrum {
        let mut spectrum = Spectrum::new(rate);
        feed(&mut spectrum, rate, tones, |sample| [sample; 2]);
        spectrum.update(Instant::now());
        spectrum
    }

    /// Pushes `WINDOW` frames of the sum of `tones` (each its dBFS and Hz) at `rate`, each sample
    /// made into a frame by `frame`.
    fn feed(
        spectrum: &mut Spectrum,
        rate: u32,
        tones: &[(f64, f64)],
        frame: impl Fn(f32) -> [f32; 2],
    ) {
        for n in 0..WINDOW {
            let sample: f64 = tones
                .iter()
                .map(|&(dbfs, hz)| {
                    10f64.powf(dbfs / 20.0) * (TAU * hz * n as f64 / f64::from(rate)).sin()
                })
                .sum();
            spectrum.push(frame(sample as f32));
        }
    }

    fn silence(spectrum: &mut Spectrum) {
        (0..WINDOW).for_each(|_| spectrum.push([0.0; 2]));
    }

    /// The Hann window's reading, dB, of a full-scale sine `offset` bins off a bin's centre, read
    /// at that bin, in closed form: the window's transform is `W(δ) = ½D(δ) − ¼D(δ+1) − ¼D(δ−1)`
    /// with the Dirichlet kernel `D(ν) = e^{iπν(N−1)/N}·sin(πν)/sin(πν/N)` (D(0) = N), and the
    /// bin reads `2|W(δ)|/N` of the amplitude. The sine's image at minus its frequency adds
    /// under 10⁻⁶ dB at the bins below (it lies over 160 bins away, where Hann's side lobes are
    /// down past 130 dB), so it is left out.
    fn hann_reading_db(offset: f64) -> f64 {
        let n = WINDOW as f64;
        let dirichlet = |nu: f64| -> (f64, f64) {
            if nu.abs() < 1e-12 {
                return (n, 0.0);
            }
            let size = (PI * nu).sin() / (PI * nu / n).sin();
            let turn = PI * nu * (n - 1.0) / n;
            (size * turn.cos(), size * turn.sin())
        };
        let parts = [(0.5, offset), (-0.25, offset + 1.0), (-0.25, offset - 1.0)];
        let (re, im) = parts.iter().fold((0.0, 0.0), |(re, im), &(gain, nu)| {
            let (d_re, d_im) = dirichlet(nu);
            (re + gain * d_re, im + gain * d_im)
        });
        20.0 * (2.0 * re.hypot(im) / n).log10()
    }

    // A full-scale sine on bin 100's centre at 48 kHz (1171.875 Hz, whole cycles in the window)
    // reads 0 dB there and 20·log10(½) at its two neighbours; every other bin, nothing. Why
    // so tight: Hann's transform of such a sine is exactly N/4 at its bin, N/8 beside it and 0
    // elsewhere, so only f32's rounding is left, about 10⁻⁶ of a level, 10⁻⁵ dB.
    #[test]
    fn a_full_scale_sine_on_a_bins_centre_reads_0_db() {
        let spectrum = reading(48_000, &[(0.0, 100.0 * 48_000.0 / WINDOW as f64)]);
        let half = 20.0 * 0.5f32.log10();
        assert!(
            spectrum.shown(100, false).abs() < 0.001,
            "{}",
            spectrum.shown(100, false)
        );
        for bin in [99, 101] {
            assert!(
                (spectrum.shown(bin, false) - half).abs() < 0.001,
                "bin {bin}"
            );
        }
        for bin in (1..99).chain(102..BINS) {
            assert!(
                spectrum.shown(bin, false) < -100.0,
                "bin {bin}: {}",
                spectrum.shown(bin, false)
            );
        }
    }

    // The spec's three cases at −6 dBFS: 1 kHz at 44.1 kHz lies 0.12 of a bin under bin 93's
    // centre and reads −6.081 (within the decision's ±0.5 of −6); 1007.8125 Hz at 48 kHz is bin
    // 86's centre and reads −6.000; 1 kHz at 48 kHz lies a third of a bin over bin 85's and
    // reads −6.627 (Hann's scalloping, −0.627 dB). Each bin and its neighbours against the
    // window's closed form (0.01 dB: f32's rounding, the image left out), and the closed form
    // against the spec's own direct DFT of the three bins, to its three decimals.
    #[test]
    fn three_sines_read_as_the_hann_windows_closed_form_says() {
        let cases = [
            (44_100, 1000.0, 93, -6.081),
            (48_000, 1007.8125, 86, -6.000),
            (48_000, 1000.0, 85, -6.627),
        ];
        for (rate, hz, bin, spec) in cases {
            let spectrum = reading(rate, &[(-6.0, hz)]);
            let centre = hz * WINDOW as f64 / f64::from(rate);
            for at in [bin - 1, bin, bin + 1] {
                let expect = -6.0 + hann_reading_db(centre - at as f64);
                let read = f64::from(spectrum.shown(at, false));
                assert!(
                    (read - expect).abs() < 0.01,
                    "{hz} Hz at {rate}: bin {at} reads {read}, not {expect}"
                );
            }
            let expect = -6.0 + hann_reading_db(centre - bin as f64);
            assert!(
                (expect - spec).abs() < 0.0005,
                "{hz} Hz at {rate}: {expect} against the spec's {spec}"
            );
        }
        let at_44 = reading(44_100, &[(-6.0, 1000.0)]).shown(93, false);
        assert!((at_44 - -6.0).abs() <= 0.5, "{at_44}");
    }

    // Silence reads the floor in every bin; a −60 dBFS sine on bin 200's centre reads −60; two
    // sines (−12 dBFS on bin 50, −30 on bin 400) read both, each at its own level.
    #[test]
    fn silence_reads_the_floor_and_sines_their_levels() {
        let silent = reading(48_000, &[]);
        assert!((1..BINS).all(|bin| silent.shown(bin, false) == FLOOR_DB));
        let bin_hz = 48_000.0 / WINDOW as f64;
        let quiet = reading(48_000, &[(-60.0, 200.0 * bin_hz)]);
        assert!(
            (quiet.shown(200, false) - -60.0).abs() < 0.001,
            "{}",
            quiet.shown(200, false)
        );
        let two = reading(48_000, &[(-12.0, 50.0 * bin_hz), (-30.0, 400.0 * bin_hz)]);
        assert!((two.shown(50, false) - -12.0).abs() < 0.001);
        assert!((two.shown(400, false) - -30.0).abs() < 0.001);
        assert!(two.shown(225, false) < -100.0, "nothing between them");
    }

    // The spectrum reads the mono sum (L + R)/2: a sine on the left and its negative on the
    // right cancel to silence, the floor everywhere.
    #[test]
    fn opposite_sides_cancel_to_the_floor() {
        let mut spectrum = Spectrum::new(48_000);
        feed(&mut spectrum, 48_000, &[(0.0, 1000.0)], |sample| {
            [sample, -sample]
        });
        spectrum.update(Instant::now());
        assert!((1..BINS).all(|bin| spectrum.shown(bin, false) == FLOOR_DB));
    }

    // Samples that are not numbers count as silence, as the loudness meter counts them: a sine
    // with NaN and infinities in it reads as the same sine with zeros there, bit for bit; and
    // samples near f32's largest give finite levels, so the canvas is never handed a point
    // that is not a number.
    #[test]
    fn samples_that_are_not_numbers_count_as_silence() {
        let sine = |n: usize| (0.5 * (TAU * 1000.0 * n as f64 / 48_000.0).sin()) as f32;
        let broken = |n: usize| match n % 97 {
            0 => [f32::NAN, sine(n)],
            1 => [sine(n), f32::INFINITY],
            2 => [f32::NEG_INFINITY, f32::NAN],
            _ => [sine(n); 2],
        };
        let zeroed = |n: usize| match n % 97 {
            0 => [0.0, sine(n)],
            1 => [sine(n), 0.0],
            2 => [0.0, 0.0],
            _ => [sine(n); 2],
        };
        let read = |frame: &dyn Fn(usize) -> [f32; 2]| {
            let mut spectrum = Spectrum::new(48_000);
            (0..WINDOW).for_each(|n| spectrum.push(frame(n)));
            spectrum.update(Instant::now());
            (1..BINS)
                .map(|bin| spectrum.shown(bin, false).to_bits())
                .collect::<Vec<_>>()
        };
        assert_eq!(read(&broken), read(&zeroed));
        let huge = read(&|n| [f32::MAX * if n % 2 == 0 { 1.0 } else { -1.0 }; 2]);
        assert!(huge.iter().all(|&bits| f32::from_bits(bits).is_finite()));
    }

    // The shown level rises at once and falls with a 0.3 s time constant: from 0 dB toward the
    // floor, 0.3 s of silence (three 0.1 s updates) leaves −120 + 120·e⁻¹ = −75.85. A single
    // update 1 s later falls as far as 0.1 s would: −120 + 120·e^(−1/3) = −34.02.
    #[test]
    fn the_curve_rises_at_once_and_falls_over_0_3_s() {
        let bin_hz = 48_000.0 / WINDOW as f64;
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let loud = || {
            let mut spectrum = Spectrum::new(48_000);
            feed(&mut spectrum, 48_000, &[(0.0, 100.0 * bin_hz)], |sample| {
                [sample; 2]
            });
            spectrum.update(start);
            assert!(spectrum.shown(100, false).abs() < 0.001, "risen at once");
            silence(&mut spectrum);
            spectrum
        };
        let mut stepped = loud();
        for step in 1..=3 {
            stepped.update(at(0.1 * f64::from(step)));
        }
        let expect = -120.0 + 120.0 * (-1.0f32).exp();
        assert!(
            (stepped.shown(100, false) - expect).abs() < 0.01,
            "{}",
            stepped.shown(100, false)
        );
        let mut late = loud();
        late.update(at(1.0));
        let expect = -120.0 + 120.0 * (-1.0f32 / 3.0).exp();
        assert!(
            (late.shown(100, false) - expect).abs() < 0.01,
            "{}",
            late.shown(100, false)
        );
    }

    // The hold keeps 0 dB for 1.5 s of silence, then falls 20 dB/s: −10 at 2 s, −20 at 2.5 s;
    // it never falls under the level, and a level as high takes it back up with a new 1.5 s.
    #[test]
    fn the_hold_stays_1_5_s_then_falls_20_db_a_second() {
        let bin_hz = 48_000.0 / WINDOW as f64;
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let mut spectrum = Spectrum::new(48_000);
        feed(&mut spectrum, 48_000, &[(0.0, 100.0 * bin_hz)], |sample| {
            [sample; 2]
        });
        spectrum.update(start);
        silence(&mut spectrum);
        for step in 1..=15 {
            spectrum.update(at(0.1 * f64::from(step)));
        }
        assert!(spectrum.hold(100, false).abs() < 0.001, "held 1.5 s");
        spectrum.update(at(2.0));
        assert!(
            (spectrum.hold(100, false) - -10.0).abs() < 0.01,
            "{}",
            spectrum.hold(100, false)
        );
        spectrum.update(at(2.5));
        assert!((spectrum.hold(100, false) - -20.0).abs() < 0.01);
        spectrum.update(at(20.0));
        assert_eq!(
            spectrum.hold(100, false),
            FLOOR_DB,
            "down to the level, no further"
        );
        feed(&mut spectrum, 48_000, &[(-6.0, 100.0 * bin_hz)], |sample| {
            [sample; 2]
        });
        spectrum.update(at(20.1));
        spectrum.update(at(21.5));
        assert!((spectrum.hold(100, false) - -6.0).abs() < 0.01, "held anew");
    }

    // Tilt: 4.5 dB an octave about 1 kHz, −9 dB two octaves under (250 Hz), +9 two over (4 kHz);
    // both curves take a bin's offset at its frequency.
    #[test]
    fn tilt_turns_the_curves_4_5_db_an_octave_about_1_khz() {
        assert_eq!([250.0, 1000.0, 4000.0].map(tilt_db), [-9.0, 0.0, 9.0]);
        let bin_hz = 48_000.0 / WINDOW as f64;
        let spectrum = reading(48_000, &[(-20.0, 100.0 * bin_hz)]);
        let offset = tilt_db(100.0 * spectrum.bin_hz());
        assert_eq!(
            spectrum.shown(100, true),
            spectrum.shown(100, false) + offset
        );
        assert_eq!(spectrum.hold(100, true), spectrum.hold(100, false) + offset);
    }

    // The window ticks while a curve shows over −90 dB: a 0 dB bin's hold takes 1.5 s, then
    // 4.5 s to fall 90 dB, so it still shows at 5.9 s and not at 6.1. A −95 dBFS sine near
    // 16 kHz shows only with Tilt (its +18 dB lifts it to −77).
    #[test]
    fn the_curves_move_until_they_fall_under_the_floor() {
        let bin_hz = 48_000.0 / WINDOW as f64;
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let mut spectrum = Spectrum::new(48_000);
        assert!(!spectrum.moving(false) && !spectrum.moving(true), "silence");
        feed(&mut spectrum, 48_000, &[(0.0, 100.0 * bin_hz)], |sample| {
            [sample; 2]
        });
        spectrum.update(start);
        assert!(spectrum.moving(false));
        let mut seconds = 0.0;
        while seconds < 5.85 {
            seconds += 0.05;
            silence(&mut spectrum);
            spectrum.update(at(seconds));
        }
        assert!(spectrum.moving(false), "at {seconds} s");
        silence(&mut spectrum);
        spectrum.update(at(6.1));
        assert!(!spectrum.moving(false), "{}", spectrum.hold(100, false));
        let high = reading(48_000, &[(-95.0, 1365.0 * bin_hz)]);
        assert!(!high.moving(false) && high.moving(true));
    }

    // No frames for half a second (the player's device went): the levels fall as for silence,
    // so the curve releases and the window rests, rather than holding the last sound.
    #[test]
    fn starved_of_frames_the_curve_falls_as_for_silence() {
        let bin_hz = 48_000.0 / WINDOW as f64;
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let mut spectrum = Spectrum::new(48_000);
        feed(&mut spectrum, 48_000, &[(0.0, 100.0 * bin_hz)], |sample| {
            [sample; 2]
        });
        spectrum.update(start);
        spectrum.update(at(0.4));
        assert!(
            spectrum.shown(100, false) > -1.0,
            "0.4 s without frames: kept"
        );
        spectrum.update(at(0.5));
        assert!(
            spectrum.shown(100, false) < -30.0,
            "{}",
            spectrum.shown(100, false)
        );
        for tenth in 6..=70 {
            spectrum.update(at(0.1 * f64::from(tenth)));
        }
        assert!(!spectrum.moving(true));
    }

    // The bins drawn run from the first at or over 20 Hz to the last at or under 20 kHz and
    // under half the rate: at 48 kHz (11.72 Hz apart) bins 2 (23.4 Hz) to 1706 (19 992 Hz);
    // 44.1 kHz, 2 to 1857; 96 kHz (23.44 Hz), 1 to 853; 22.05 kHz, whose half is 11 025 Hz,
    // 4 to 2047, the last bin under it; 8 kHz, 11 to 2047.
    #[test]
    fn the_bins_drawn_stop_at_20_khz_or_under_half_the_rate() {
        for (rate, first, last) in [
            (48_000, 2, 1706),
            (44_100, 2, 1857),
            (96_000, 1, 853),
            (22_050, 4, 2047),
            (8_000, 11, 2047),
        ] {
            let spectrum = Spectrum::new(rate);
            let bins = spectrum.shown_bins();
            assert_eq!((bins.start, bins.end - 1), (first, last), "{rate} Hz");
            let top = (bins.end - 1) as f32 * spectrum.bin_hz();
            assert!(
                top <= HIGHEST_HZ && top < rate as f32 / 2.0,
                "{rate} Hz: {top}"
            );
        }
    }

    // Taking frames and updating, analysis included, touch no heap: what the window does on
    // every tick. The counter's own control first.
    #[test]
    fn an_update_never_touches_the_heap() {
        let control = heap_calls_during(|| drop(std::hint::black_box(vec![0u8; 64])));
        assert!(control > 0, "the counting allocator is not counting");
        let mut spectrum = Spectrum::new(48_000);
        let start = Instant::now();
        let calls = heap_calls_during(|| {
            for tick in 1..=40u32 {
                for n in 0..1600u32 {
                    let sample = (TAU * 1000.0 * f64::from(tick * 1600 + n) / 48_000.0).sin();
                    spectrum.push([sample as f32; 2]);
                }
                spectrum.update(start + Duration::from_millis(u64::from(tick) * 33));
            }
            spectrum.update(start + Duration::from_secs(5));
        });
        assert_eq!(calls, 0);
    }

    // What an update with new frames costs the UI thread: 1600 frames (a tick's at 48 kHz) taken,
    // the analysis and the curves moved on, timed 1000 times, the median printed. A timing, not
    // a check: `cargo test --release -p dawsome-app spectrum::tests::an_update_costs -- --ignored
    // --nocapture`.
    #[test]
    #[ignore = "a timing, not a check: run it in release with --ignored --nocapture"]
    fn an_update_costs() {
        let mut spectrum = Spectrum::new(48_000);
        let start = Instant::now();
        let mut times: Vec<Duration> = (1..=1000u32)
            .map(|tick| {
                let frames: Vec<[f32; 2]> = (0..1600u32)
                    .map(|n| [(f64::from(tick * 1600 + n) * 0.13).sin() as f32; 2])
                    .collect();
                let began = Instant::now();
                frames.iter().for_each(|&frame| spectrum.push(frame));
                spectrum.update(start + Duration::from_millis(u64::from(tick) * 33));
                began.elapsed()
            })
            .collect();
        times.sort();
        println!(
            "an update with 1600 new frames: median {:?}, slowest {:?}",
            times[500], times[999]
        );
    }
}
