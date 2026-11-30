//! A sound's tempo, read from its transient marks: the hits [`onsets`](crate::onsets) finds at
//! its own rise, then integer arithmetic alone, so the command line, the app and the generator
//! (`gen_p44_expected.py`, which restates every step) agree bit for bit on every platform.
//!
//! The steps (milli-BPM throughout, halves rounded up):
//! 1. The gaps between all pairs of hits up to 4 s apart, in a histogram of 128-frame bins
//!    (after Dixon 2001, J. New Music Research 30(1)).
//! 2. A comb over the beats from 60 to 200 BPM (after Scheirer 1998, JASA 103(1)): C(p) sums the
//!    bins within p/64 + 1 of p, 2p, 3p and 4p. The beat is the p whose sum stands highest above
//!    what its windows would hold if the pairs lay evenly over the bins (why: a slower beat's
//!    wider windows gather more of a busy sound's stray pairs; the plain sum chose 66 BPM for
//!    drums at 100 with 12 ms of jitter), the slowest on a tie; it starts at the mean gap its
//!    windows hold. Q, the peak over the mean of C, says whether there is a beat at all.
//! 3. A walk of the beat grid from the hit whose next 8 beats hold the most hits (the next 3 at
//!    least): each predicted beat takes the nearest hit within 1/16 of a beat, the prediction
//!    drawn through the 8 beats taken nearest (so a drifting tempo is followed and shows), 8
//!    misses in a row ending each way. The tempo is the least-squares line through every beat
//!    taken, exact in i128; its two halves differing by more than 2% say the tempo changes.
//!    A beat splits in k when a hit lies within 1/16 of a beat k times as fast of each of its
//!    k − 1 inner points on that line.
//! 4. Thirds: when at least half the beats taken split in 3, the walk again at a third of the
//!    beat, taken when its tempo is within 60 to 200 BPM, it spans the first walk's beats, takes
//!    no smaller a share of its beats and lies no farther from its line on average. The level is
//!    then at most unsure unless the faster walk took the larger share (why: the comb picked
//!    66.67 BPM, sure, for clicks at 200 BPM with 18 ms of jitter; either grid fits those hits).
//! 5. Half or double: of T/2, T and 2T (2T only when at least half the beats split in 2), within
//!    60 to 200 BPM, the nearest the song's tempo by ratio.
//! 6. The part a clip plays as evidence: cut on a beat, a whole 4 to 64 beats long and its tempo
//!    within 1/300 of the beats' (why: a 2-bar loop cut 0.7% long read 125.1 for 126, sure; an
//!    exact cut whose hits jitter by 5 ms fits within 0.3%), its length gives the tempo
//!    (60 000·rate·beats / frames).
//! 7. The level: sure, unsure, a guess from the length alone for a short sound with no clear
//!    beat ("if this is a 4-bar loop"), none, or the tempo changes.

use crate::onsets::{Energies, RISE};

/// The slowest and fastest beats read, in milli-BPM.
pub const SLOWEST: u64 = 60_000;
pub const FASTEST: u64 = 200_000;
/// Frames per histogram bin (the onset rule's block).
const BIN: i128 = 128;
/// Beats in a row without a hit that end a walk.
const MISSES: u32 = 8;
/// The beats taken a prediction is drawn through.
const WINDOW: usize = 8;
/// A part's length counts when its tempo is within 1/AGREE of the beats' tempo.
const AGREE: i128 = 300;
/// The bars a sound with no clear beat may be, for the length guess.
const GUESS_BARS: [i128; 5] = [1, 2, 4, 8, 16];
/// The longest part the length guess is made for, in seconds.
const GUESS_SECONDS: u64 = 30;

/// How sure a reading is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Sure,
    Unsure,
    /// No clear beat: a tempo the part's length would have as a whole number of bars.
    Guess,
    None,
    /// The tempo changes along the sound; no one tempo fits.
    Changes,
}

/// What a reading's tempo comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The part's length, a whole number of beats.
    Length,
    /// The beats' fit alone.
    Beats,
    /// The length guess.
    Guess,
    None,
}

impl Level {
    pub fn word(self) -> &'static str {
        match self {
            Level::Sure => "sure",
            Level::Unsure => "unsure",
            Level::Guess => "guess",
            Level::None => "none",
            Level::Changes => "changes",
        }
    }
}

impl Source {
    pub fn word(self) -> &'static str {
        match self {
            Source::Length => "length",
            Source::Beats => "beats",
            Source::Guess => "guess",
            Source::None => "none",
        }
    }
}

/// A part's tempo: its level, where it comes from, the tempo in milli-BPM (none for none and
/// changes) and, from the length or the guess, the ticks the part holds at that tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub level: Level,
    pub source: Source,
    pub mbpm: Option<u32>,
    pub ticks: Option<i64>,
}

impl Reading {
    const NONE: Reading = Reading {
        level: Level::None,
        source: Source::None,
        mbpm: None,
        ticks: None,
    };
}

/// The sums of a least-squares line through (beat, frame) points.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Sums {
    m: i128,
    sn: i128,
    sf: i128,
    snn: i128,
    snf: i128,
}

impl Sums {
    fn of<'a>(points: impl IntoIterator<Item = &'a (i128, i128)>) -> Self {
        points.into_iter().fold(Self::default(), |s, &(n, f)| Self {
            m: s.m + 1,
            sn: s.sn + n,
            sf: s.sf + f,
            snn: s.snn + n * n,
            snf: s.snf + n * f,
        })
    }

    /// The beat, pn / pd frames.
    fn period(self) -> (i128, i128) {
        (
            self.m * self.snf - self.sn * self.sf,
            self.m * self.snn - self.sn * self.sn,
        )
    }

    /// The frame num / den the line puts beat `n` at.
    fn predict(self, n: i128) -> (i128, i128) {
        let (pn, pd) = self.period();
        (self.sf * pd - pn * self.sn + pn * n * self.m, self.m * pd)
    }
}

/// Beats from the first point to the last, both counted.
fn span(points: &[(i128, i128)]) -> i128 {
    points[points.len() - 1].0 - points[0].0 + 1
}

/// The points' distances from their line, summed in 1 / den frames, and den.
fn spread(points: &[(i128, i128)]) -> (i128, i128) {
    let sums = Sums::of(points);
    let den = sums.predict(0).1;
    let total = points
        .iter()
        .map(|&(n, f)| (f * den - sums.predict(n).0).abs())
        .sum();
    (total, den)
}

/// The points' mean distance from their line in milli-frames, rounded down.
fn mean_milli(points: &[(i128, i128)]) -> i128 {
    let (total, den) = spread(points);
    (1000 * total).div_euclid(points.len() as i128 * den)
}

/// The beats of `points` that split in `k`: a hit within P/(16k) of each of the line's points
/// n + j/k, j from 1 to k − 1.
fn split(hits: &[i128], points: &[(i128, i128)], k: i128) -> i128 {
    let sums = Sums::of(points);
    let (pn, _) = sums.period();
    let (a, d) = sums.predict(0);
    let reach = pn * sums.m;
    let den = k * d;
    let splits = |n: i128| {
        (1..k).all(|j| {
            let num = k * a + reach * (k * n + j);
            let i = hits.partition_point(|&f| f * den < num);
            [i.checked_sub(1), Some(i)]
                .into_iter()
                .flatten()
                .filter(|&c| c < hits.len())
                .any(|c| 16 * (hits[c] * den - num).abs() <= reach)
        })
    };
    points.iter().filter(|&&(n, _)| splits(n)).count() as i128
}

/// The beat grid a sound's walk found, and what its level is judged by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fit {
    sums: Sums,
    /// Beats from the first taken to the last, both counted.
    span: i128,
    /// The hits lie within 10 ms of the line on average (25 ms for `loose`).
    tight: bool,
    loose: bool,
    /// The comb's peak stands at least twice its mean.
    q_ok: bool,
    /// At least half the beats split in 2: a reading at twice the tempo may be offered.
    double_ok: bool,
    /// The beats split in 3 and neither grid clearly fits better: at most unsure.
    capped: bool,
}

/// What a reading needs of a sound whatever part of it a clip plays and whatever the song's
/// tempo: made once per sound off the window's thread.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Analysis {
    rate: u32,
    sounding: bool,
    changes: bool,
    fit: Option<Fit>,
}

/// The part of a sound a clip plays: its first frame and how many it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub start: u64,
    pub frames: u64,
}

/// The onsets of the interleaved `samples` of `channels` sides at `rate` (as
/// [`onsets::of_samples`](crate::onsets::of_samples) gives them) and the tempo analysis of the
/// same hits, from one pass of the onset rule.
pub fn of_samples(samples: &[f32], channels: u8, rate: u32) -> (Vec<u64>, Analysis) {
    let energies = Energies::of_samples(samples, channels);
    let onsets: Vec<u64> = energies
        .pick(RISE)
        .into_iter()
        .map(|hit| hit.frame)
        .collect();
    let analysis = analyse(&onsets, rate, energies.sounding());
    (onsets, analysis)
}

fn half_up(n: i128, d: i128) -> i128 {
    (2 * n + d).div_euclid(2 * d)
}

/// The beat the comb picks, where its walk starts, and its test.
struct Peak {
    p0: i128,
    q_ok: bool,
}

fn comb(hits: &[i128], rate: i128) -> Option<Peak> {
    let reach = 4 * rate;
    let bins = usize::try_from((reach + 64) / BIN + 1).ok()?;
    let mut h = vec![0_i128; bins];
    for (i, &a) in hits.iter().enumerate() {
        for &b in &hits[i + 1..] {
            if b - a > reach {
                break;
            }
            h[usize::try_from((b - a + 64) / BIN).ok()?] += 1;
        }
    }
    let mut prefix = Vec::with_capacity(bins + 1);
    prefix.push(0_i128);
    for &count in &h {
        prefix.push(prefix[prefix.len() - 1] + count);
    }
    let last = bins as i128 - 1;
    let pairs = prefix[bins];
    let window = |x: i128| {
        let w = x / 64 + 1;
        ((x - w).max(0), (x + w).min(last))
    };
    let g = |x: i128| {
        let (lo, hi) = window(x);
        if lo <= hi {
            prefix[hi as usize + 1] - prefix[lo as usize]
        } else {
            0
        }
    };
    let c = |p: i128| (1..=4).map(|k| g(k * p)).sum::<i128>();
    let above = |p: i128| {
        (1..=4)
            .map(|k| {
                let (lo, hi) = window(k * p);
                g(k * p) * bins as i128 - (hi - lo + 1).max(0) * pairs
            })
            .sum::<i128>()
    };
    let slowest_bpm = SLOWEST as i128 / 1000;
    let fastest_bpm = FASTEST as i128 / 1000;
    let lo = (60 * rate + fastest_bpm * BIN - 1) / (fastest_bpm * BIN);
    let hi = 60 * rate / (slowest_bpm * BIN);
    let (mut best, mut top, mut total) = (None, 0_i128, 0_i128);
    for p in (lo..=hi).rev() {
        total += c(p);
        let a = above(p);
        if c(p) > 0 && (best.is_none() || a > top) {
            best = Some(p);
            top = a;
        }
    }
    let best = best?;
    let (mut num, mut den) = (0_i128, 0_i128);
    for k in 1..=4 {
        let (lo, hi) = window(k * best);
        for b in lo..=hi {
            num += BIN * b * h[b as usize] * (12 / k);
            den += 12 * h[b as usize];
        }
    }
    Some(Peak {
        p0: if den > 0 { num / den } else { BIN * best },
        q_ok: c(best) * (hi - lo + 1) >= 2 * total,
    })
}

/// The hit nearest num / den within `tau`, among `hits[from..to]` scanned forwards, or
/// `hits[to..=from]` backwards when `back`; the earlier on a tie.
fn nearest(
    hits: &[i128],
    range: (usize, usize),
    back: bool,
    aim: (i128, i128),
    tau: i128,
) -> Option<usize> {
    let (num, den) = aim;
    let mut best: Option<(usize, i128)> = None;
    let mut look = |j: usize| -> bool {
        let f = hits[j] * den;
        if (!back && f > num + tau * den) || (back && f < num - tau * den) {
            return false;
        }
        let d = (f - num).abs();
        if d <= tau * den && best.is_none_or(|(_, gap)| d < gap || (back && d == gap)) {
            best = Some((j, d));
        }
        true
    };
    let (from, to) = range;
    if back {
        for j in (to..=from).rev() {
            if !look(j) {
                break;
            }
        }
    } else {
        for j in from..to {
            if !look(j) {
                break;
            }
        }
    }
    best.map(|(j, _)| j)
}

/// The beats a walk takes, (beat, frame) by beat, from the best-supported anchor.
fn walk(hits: &[i128], p0: i128, tau: i128) -> Option<Vec<(i128, i128)>> {
    let near = |x: i128| {
        let i = hits.partition_point(|&f| f < x - tau);
        i < hits.len() && hits[i] <= x + tau
    };
    let (mut anchor, mut support) = (None, 0);
    for (i, &f) in hits.iter().enumerate() {
        if (1..=3).all(|k| near(f + k * p0)) {
            let s = (1..=8).filter(|&k| near(f + k * p0)).count();
            if s > support {
                anchor = Some(i);
                support = s;
            }
        }
    }
    let anchor = anchor?;
    // Taken ahead of the anchor (rising) and behind it (falling), so neither ever shifts.
    let mut ahead = vec![(0, hits[anchor])];
    let mut behind: Vec<(i128, i128)> = Vec::new();
    let (mut first, mut last) = (anchor, anchor);
    for back in [false, true] {
        let (mut n, mut misses) = (0_i128, 0);
        loop {
            n += if back { -1 } else { 1 };
            let near_end: Vec<(i128, i128)> = if back {
                let mine = behind.len().min(WINDOW);
                let rest = WINDOW - mine;
                behind[behind.len() - mine..]
                    .iter()
                    .chain(&ahead[..rest.min(ahead.len())])
                    .copied()
                    .collect()
            } else {
                ahead[ahead.len().saturating_sub(WINDOW)..].to_vec()
            };
            let aim = if near_end.len() < 2 {
                (hits[anchor] + n * p0, 1)
            } else {
                Sums::of(&near_end).predict(n)
            };
            let found = if back {
                first
                    .checked_sub(1)
                    .and_then(|from| nearest(hits, (from, 0), true, aim, tau))
            } else {
                nearest(hits, (last + 1, hits.len()), false, aim, tau)
            };
            let Some(j) = found else {
                misses += 1;
                let (num, den) = aim;
                let gone = if back {
                    num + tau * den < hits[0] * den
                } else {
                    num - tau * den > hits[hits.len() - 1] * den
                };
                if misses == MISSES || gone {
                    break;
                }
                continue;
            };
            misses = 0;
            if back {
                behind.push((n, hits[j]));
                first = j;
            } else {
                ahead.push((n, hits[j]));
                last = j;
            }
        }
    }
    behind.reverse();
    behind.extend(ahead);
    Some(behind)
}

/// The tempo analysis of a sound's `onsets` (its hits at [`RISE`], rising) at `rate`;
/// `sounding` when some block of it is over the onset floor.
pub fn analyse(onsets: &[u64], rate: u32, sounding: bool) -> Analysis {
    let mut out = Analysis {
        rate,
        sounding,
        ..Analysis::default()
    };
    let hits: Vec<i128> = onsets.iter().map(|&f| i128::from(f)).collect();
    let Some(peak) = (hits.len() > 1)
        .then(|| comb(&hits, i128::from(rate)))
        .flatten()
    else {
        return out;
    };
    let Some(mut points) = walk(&hits, peak.p0, peak.p0 / 16) else {
        return out;
    };
    if points.len() < 2 {
        return out;
    }
    let rate_i = i128::from(rate);
    let mut capped = false;
    if 2 * split(&hits, &points, 3) >= points.len() as i128 {
        capped = true;
        let (pn, pd) = Sums::of(&points).period();
        let p3 = pn.div_euclid(3 * pd);
        let fast = (p3 > 0)
            .then(|| walk(&hits, p3, p3 / 16))
            .flatten()
            .filter(|fast| fast.len() >= 2);
        if let Some(fast) = fast {
            let (fast_n, fast_d) = Sums::of(&fast).period();
            let t3 = if fast_n > 0 && fast_d > 0 {
                half_up(60_000 * rate_i * fast_d, fast_n)
            } else {
                0
            };
            let (m, s) = (points.len() as i128, span(&points));
            let (m3, s3) = (fast.len() as i128, span(&fast));
            if (i128::from(SLOWEST)..=i128::from(FASTEST)).contains(&t3)
                && s3 >= 3 * s - 2
                && m3 * s >= m * s3
                && mean_milli(&fast) <= mean_milli(&points)
            {
                capped = m3 * s == m * s3;
                points = fast;
            }
        }
    }
    let (early, late) = points.split_at(points.len() / 2);
    let spans =
        |part: &[(i128, i128)]| part.len() >= 2 && part[part.len() - 1].0 - part[0].0 + 1 >= 8;
    if spans(early) && spans(late) {
        let ((n1, d1), (n2, d2)) = (Sums::of(early).period(), Sums::of(late).period());
        let (a, b) = (n1 * d2, n2 * d1);
        out.changes = 50 * (a - b).abs() > a.min(b);
    }
    let sums = Sums::of(&points);
    let (spread, den) = spread(&points);
    let budget = rate_i * sums.m * den;
    out.fit = Some(Fit {
        sums,
        span: span(&points),
        tight: 100 * spread <= budget,
        loose: 40 * spread <= budget,
        q_ok: peak.q_ok,
        double_ok: 2 * split(&hits, &points, 2) >= sums.m,
        capped,
    });
    out
}

/// Of candidate tempos num / den, rising, the one nearest `song` by ratio: of c1 < c2, c1 wins
/// when c1·c2 > song² (a tie goes to c2).
fn nearest_song<T: Copy>(candidates: &[(i128, i128, T)], song: i128) -> Option<(i128, i128, T)> {
    let mut best = *candidates.first()?;
    for &c in &candidates[1..] {
        if best.0 * c.0 <= song * song * best.1 * c.1 {
            best = c;
        }
    }
    Some(best)
}

impl Analysis {
    /// The tempo of `part` with the song at `song` milli-BPM, in a signature whose bar is
    /// `bar_ticks` at `ppq`.
    pub fn read(&self, part: Part, song: u32, bar_ticks: i64, ppq: u32) -> Reading {
        let rate = i128::from(self.rate);
        let (x0, frames) = (i128::from(part.start), i128::from(part.frames));
        let (song, bar, ppq) = (i128::from(song), i128::from(bar_ticks), i128::from(ppq));
        if self.changes {
            return Reading {
                level: Level::Changes,
                ..Reading::NONE
            };
        }
        if let Some(fit) = self.fit.filter(|_| rate > 0) {
            if let Some(reading) = self.read_beats(fit, x0, frames, song, ppq) {
                return reading;
            }
        }
        if frames > 0 && frames < i128::from(GUESS_SECONDS) * rate && self.sounding && ppq > 0 {
            let candidates: Vec<(i128, i128, i128)> = GUESS_BARS
                .iter()
                .map(|&n| (half_up(60_000 * rate * n * bar, ppq * frames), 1, n))
                .filter(|&(t, _, _)| (i128::from(SLOWEST)..=i128::from(FASTEST)).contains(&t))
                .collect();
            if let Some((t, _, n)) = nearest_song(&candidates, song) {
                return Reading {
                    level: Level::Guess,
                    source: Source::Guess,
                    mbpm: u32::try_from(t).ok(),
                    ticks: i64::try_from(n * bar).ok(),
                };
            }
        }
        Reading::NONE
    }

    fn read_beats(
        &self,
        fit: Fit,
        x0: i128,
        frames: i128,
        song: i128,
        ppq: i128,
    ) -> Option<Reading> {
        let rate = i128::from(self.rate);
        let s = fit.sums;
        let (pn, pd) = s.period();
        if pn <= 0 || pd <= 0 {
            return None;
        }
        let t = half_up(60_000 * rate * pd, pn);
        let (slow, fast) = (i128::from(SLOWEST), i128::from(FASTEST));
        let mut candidates = Vec::new();
        if (2 * slow..=2 * fast).contains(&t) {
            candidates.push((t, 2, (1, 2)));
        }
        candidates.push((t, 1, (1, 1)));
        if fit.double_ok && (slow..=fast).contains(&(2 * t)) {
            candidates.push((2 * t, 1, (2, 1)));
        }
        let (_, _, (up, down)) = nearest_song(&candidates, song)?;
        // The beat at the tempo chosen: bn / bd frames.
        let (bn, bd) = (pn * down, pd * up);
        let mut beats = 0;
        let mut length = false;
        if frames > 0 {
            beats = half_up(frames * bd, bn);
            let (an, ad) = (s.sf * pd - pn * s.sn, s.m * pd);
            let (r, unit) = (x0 * ad - an, pn * s.m);
            let k = (2 * r + unit).div_euclid(2 * unit);
            let on_grid = 16 * (r - k * unit).abs() <= unit;
            // The length less `beats` beats, in 1 / bd frames.
            let off = (frames * bd - beats * bn).abs();
            length = (4..=64).contains(&beats)
                && 16 * off <= bn
                && AGREE * off <= frames * bd
                && on_grid;
        }
        let (mbpm, source, ticks) = if length {
            (
                half_up(60_000 * rate * beats, frames),
                Source::Length,
                Some(beats * ppq),
            )
        } else {
            let exact = 60_000 * rate * bd;
            let snap = half_up(exact, 250 * bn) * 250;
            let mbpm = if (exact - snap * bn).abs() <= 20 * bn {
                snap
            } else {
                half_up(exact, 10 * bn) * 10
            };
            (mbpm, Source::Beats, None)
        };
        let m = s.m;
        let span = fit.span;
        let level = if (span >= 16 || (length && beats >= 8))
            && 4 * m >= 3 * span
            && fit.tight
            && fit.q_ok
            && !fit.capped
        {
            Level::Sure
        } else if span >= 8 && 2 * m >= span && fit.loose && fit.q_ok {
            Level::Unsure
        } else {
            return None;
        };
        Some(Reading {
            level,
            source,
            mbpm: u32::try_from(mbpm).ok(),
            ticks: ticks.and_then(|ticks| i64::try_from(ticks).ok()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Nothing to read: no hits, one hit, silence.
    #[test]
    fn too_few_hits_read_no_tempo() {
        // 8 s: 2 bars of 4/4 at 60 BPM, 4 at 120 (the guess's pick at a song of 120).
        let part = Part {
            start: 0,
            frames: 384_000,
        };
        for onsets in [&[][..], &[1000][..]] {
            let reading = analyse(onsets, 48_000, true).read(part, 120_000, 384, 96);
            assert_eq!(
                reading.level,
                Level::Guess,
                "{onsets:?}: a short sounding part"
            );
            let quiet = analyse(onsets, 48_000, false).read(part, 120_000, 384, 96);
            assert_eq!(quiet, Reading::NONE);
        }
    }

    // Clicks every 24 000 frames at 48 kHz: 120 BPM from the length of 8 beats (exact), and the
    // song's tempo choosing between 60 and 120 (the ratio rule's boundary at 84.85 BPM).
    #[test]
    fn a_click_train_reads_its_tempo_and_the_half_by_the_song() {
        let onsets: Vec<u64> = (0..32).map(|k| k * 24_000).collect();
        let analysis = analyse(&onsets, 48_000, true);
        let part = Part {
            start: 0,
            frames: 32 * 24_000,
        };
        let at = |song| analysis.read(part, song, 384, 96);
        assert_eq!(
            at(120_000),
            Reading {
                level: Level::Sure,
                source: Source::Length,
                mbpm: Some(120_000),
                ticks: Some(3072)
            }
        );
        assert_eq!(at(84_000).mbpm, Some(60_000), "60·120 = 7200 > 84² = 7056");
        assert_eq!(at(85_000).mbpm, Some(120_000), "7200 < 85² = 7225");
    }

    // What reading the tempo costs on 3 and 10 minutes of stereo at 48 kHz (a busy noise under
    // clicks at 120 BPM): the energies and the hits as the look worker makes them anyway, then
    // the analysis alone. Printed, not held; `cargo test -p dawsome-media --release
    // tempo_costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "a timing to print, not a check"]
    fn tempo_costs_milliseconds_on_long_sounds() {
        for minutes in [3, 10] {
            let frames = minutes * 60 * 48_000;
            let mut seed = 7_u32;
            let mut noise = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                f32::from(u16::try_from(seed >> 16).unwrap_or(0)) / 65536.0 - 0.5
            };
            let values: Vec<f32> = (0..2 * frames)
                .map(|at| noise() * if (at / 2) % 24_000 < 600 { 1.0 } else { 0.1 })
                .collect();
            let started = std::time::Instant::now();
            let energies = Energies::of_samples(&values, 2);
            let onsets: Vec<u64> = energies
                .pick(RISE)
                .into_iter()
                .map(|hit| hit.frame)
                .collect();
            let marks = started.elapsed();
            let started = std::time::Instant::now();
            let analysis = analyse(&onsets, 48_000, energies.sounding());
            let tempo = started.elapsed();
            let part = Part {
                start: 0,
                frames: frames as u64,
            };
            let reading = analysis.read(part, 120_000, 384, 96);
            println!(
                "{minutes} min: energies + hits {marks:?} ({} hits), tempo {tempo:?}: {reading:?}",
                onsets.len()
            );
        }
    }
}
