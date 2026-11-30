//! The loudness measurer (`dsp::loudness`) against tests/fixtures/gen_p40_expected.py's known
//! answers: each EBU Tech 3341 and 3342 case and each case beyond them, synthesized from its
//! description as the generator synthesizes it, fed in seeded block splits, read within the
//! document's tolerance and within 0.01 of the generator's own reading. Then the measurer's
//! properties: the same record bits for any split at every rate, no heap call after
//! construction, runs that restart, and records not played kept out of the integrated loudness
//! and the loudness range.

use dawsome_engine::dsp::loudness::{Loudness, Measurer, Programme, Record, Summary};
use serde_json::Value;

#[path = "../../../tests/support/counting_allocator.rs"]
mod counting_allocator;

use counting_allocator::heap_calls_during;

#[path = "../../../tests/support/p40_signals.rs"]
mod p40_signals;

use p40_signals::{case, expected, frames_of, number, synth, whole, within};

/// How far an engine reading may lie from the generator's: both implement one text in f64.
const ORACLE: f64 = 0.01;
/// Records a momentary and a short-term window hold (0.4 s and 3 s of 10 ms records).
const MOMENTARY: u64 = 40;
const SHORT_TERM: u64 = 300;

/// Edge-case block sizes first, then seeded pseudo-random sizes from 1 to 5000 (as
/// `player.rs`'s).
fn block_sizes(seed: u64) -> impl Iterator<Item = usize> {
    let mut state = seed.max(1);
    let random = std::iter::repeat_with(move || {
        // xorshift64: a tiny deterministic generator, so any failure reproduces exactly.
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % 5000).expect("below 5000") + 1
    });
    [1, 7, 64, 1000, 4096, 100_000].into_iter().chain(random)
}

/// Feeds `frames` to `measurer` in the sizes `sizes` gives, every frame played, then finishes.
fn feed(
    measurer: &mut Measurer,
    frames: &[[f32; 2]],
    sizes: impl Iterator<Item = usize>,
    emit: &mut impl FnMut(Record),
) {
    let mut done = 0;
    for size in sizes {
        if done == frames.len() {
            break;
        }
        let end = (done + size).min(frames.len());
        measurer.process(&frames[done..end], true, emit);
        done = end;
    }
    measurer.finish(emit);
}

/// Every reading a case can check: momentary and short-term by the frame each record ends on
/// (once the run holds a whole window), and the summary.
struct Readings {
    momentary: Vec<(u64, Option<f64>)>,
    short_term: Vec<(u64, Option<f64>)>,
    summary: Summary,
}

fn read(frames: &[[f32; 2]], rate: u32, seed: u64) -> Readings {
    let mut measurer = Measurer::new(rate);
    let mut programme = Programme::new(rate);
    let (mut momentary, mut short_term) = (Vec::new(), Vec::new());
    let (mut count, mut end) = (0u64, 0u64);
    feed(&mut measurer, frames, block_sizes(seed), &mut |record| {
        programme.absorb(record);
        if record.last {
            return;
        }
        count += 1;
        end += u64::from(record.frames);
        if count >= MOMENTARY {
            momentary.push((end, programme.momentary()));
        }
        if count >= SHORT_TERM {
            short_term.push((end, programme.short_term()));
        }
    });
    Readings {
        momentary,
        short_term,
        summary: programme.summary(),
    }
}

/// What a check reads: one value, or the least and largest of a span (`every`).
#[derive(Debug, PartialEq)]
enum Reading {
    One(Option<f64>),
    Span(Option<(f64, f64)>),
}

fn reading(check: &Value, readings: &Readings) -> Reading {
    let summary = &readings.summary;
    let series = match check["reading"].as_str().expect("a reading") {
        "integrated" => return Reading::One(summary.integrated_lufs),
        "range" => return Reading::One(summary.loudness_range_lu),
        "true_peak" => return Reading::One(summary.true_peak_dbtp),
        "sample_peak" => return Reading::One(summary.sample_peak_dbfs),
        "non_finite" => return Reading::One(Some(summary.non_finite_samples as f64)),
        "momentary" => &readings.momentary,
        "short_term" => &readings.short_term,
        other => panic!("unknown reading {other}"),
    };
    let (from, to) = (whole(&check["span"][0]), whole(&check["span"][1]));
    if check["kind"] == "every" {
        let values: Vec<Option<f64>> = series
            .iter()
            .filter(|(end, _)| (from..=to).contains(end))
            .map(|(_, value)| *value)
            .collect();
        if values.is_empty() {
            return Reading::Span(None);
        }
        let known: Vec<f64> = values
            .iter()
            .map(|v| v.expect("every reading known"))
            .collect();
        let least = known.iter().copied().fold(f64::INFINITY, f64::min);
        let most = known.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        return Reading::Span(Some((least, most)));
    }
    let largest = series
        .iter()
        .filter(|(end, _)| from < *end && *end <= to)
        .filter_map(|(_, value)| *value)
        .reduce(f64::max);
    Reading::One(largest)
}

/// Holds `got` to the check's expect within its tolerance, and to the generator's oracle.
fn hold(case: &str, check: &Value, got: &Reading) {
    let what = format!("{case}: {} ({})", check["reading"], check["from"]);
    let expect = check["expect"].as_f64();
    let (below, above) = (number(&check["below"]), number(&check["above"]));
    let values: Vec<Option<f64>> = match got {
        Reading::One(value) => vec![*value],
        Reading::Span(Some((least, most))) => vec![Some(*least), Some(*most)],
        Reading::Span(None) => vec![None],
    };
    for value in &values {
        assert!(
            within(check, *value),
            "{what}: read {value:?}, expected {expect:?} -{below}/+{above}"
        );
    }
    let oracle: Vec<Option<f64>> = match &check["oracle"] {
        Value::Array(pair) => pair.iter().map(Value::as_f64).collect(),
        other => vec![other.as_f64()],
    };
    assert_eq!(oracle.len(), values.len(), "{what}: oracle shape");
    for (value, oracle) in values.iter().zip(&oracle) {
        match (value, oracle) {
            (None, None) => {}
            (Some(value), Some(oracle)) => assert!(
                (value - oracle).abs() <= ORACLE,
                "{what}: read {value}, the generator's oracle {oracle}"
            ),
            _ => panic!("{what}: read {value:?}, the generator's oracle {oracle:?}"),
        }
    }
}

/// Which test runs a case: the EBU cases by the first reading they check, then the rest.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Integrated,
    Windows,
    TruePeak,
    Range,
    Messy,
}

fn kind(case: &Value) -> Kind {
    let name = case["name"].as_str().expect("a name");
    if !name.starts_with("3341") && !name.starts_with("3342") {
        return Kind::Messy;
    }
    match case["checks"][0]["reading"].as_str().expect("a reading") {
        "integrated" => Kind::Integrated,
        "momentary" | "short_term" => Kind::Windows,
        "true_peak" => Kind::TruePeak,
        "range" => Kind::Range,
        other => panic!("{name}: no test reads {other} first"),
    }
}

fn run_cases(of: Kind) {
    let expected = expected();
    let cases: Vec<&Value> = expected["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter(|case| kind(case) == of)
        .collect();
    assert!(!cases.is_empty(), "no {of:?} cases");
    for (seed, case) in (1u64..).zip(cases) {
        let name = case["name"].as_str().expect("a name");
        let (frames, rate) = frames_of(&case["signal"]);
        assert_eq!(
            frames.len() as u64,
            whole(&case["frames"]),
            "{name}: frames"
        );
        let readings = read(&frames, rate, seed);
        assert_eq!(
            readings.summary.frames,
            frames.len() as u64,
            "{name}: frames counted"
        );
        for check in case["checks"].as_array().expect("checks") {
            hold(name, check, &reading(check, &readings));
        }
    }
}

#[test]
fn ebu_integrated_cases_read_within_their_tolerances() {
    run_cases(Kind::Integrated);
}

#[test]
fn ebu_momentary_and_short_term_cases_read_within_their_tolerances() {
    run_cases(Kind::Windows);
}

#[test]
fn ebu_true_peak_cases_read_within_their_tolerances() {
    run_cases(Kind::TruePeak);
}

#[test]
fn ebu_loudness_range_cases_read_within_their_tolerances() {
    run_cases(Kind::Range);
}

// Silence, a full-scale square, a tone under the absolute gate, tones shorter than a gating
// block and than a record, 40 Hz at 44.1 kHz (the coefficients made for that rate: the 48 kHz
// ones would read `wrong_rate_reading`, far outside), and left and right apart.
#[test]
fn messy_cases_read_as_the_definitions_give() {
    run_cases(Kind::Messy);
    let expected = expected();
    let low = case(&expected, "40 Hz at 44.1 kHz");
    let check = &low["checks"][0];
    let wrong = number(&expected["wrong_rate_reading"]);
    assert!(
        (wrong - number(&check["expect"])).abs() > 10.0 * number(&check["above"]),
        "the case tells the rates apart"
    );
}

/// 3341-4's levels a second each, then a full-scale 3341-19 burst: quiet, gated, loud and
/// over full scale, at `rate`.
fn messy_signal(rate: u32) -> Vec<[f32; 2]> {
    let mut segments: Vec<Value> = [-72.0, -36.0, -23.0, -36.0, -72.0]
        .iter()
        .map(|level| {
            serde_json::json!({"frames": rate, "dbfs": level, "hz": 1000, "phase_deg": 0.0,
                               "fade_frames": 0, "shape": "sine"})
        })
        .collect();
    segments.push(
        serde_json::json!({"frames": rate / 2, "amplitude": 1.41, "hz": rate / 4,
                                     "phase_deg": 45.0, "fade_frames": rate / 100,
                                     "shape": "sine"}),
    );
    let values = synth(&Value::Array(segments), rate);
    values.into_iter().map(|v| [v, -0.5 * v]).collect()
}

fn record_bits(record: &Record) -> (u64, u32, [u32; 4], [bool; 3]) {
    (
        record.power.to_bits(),
        record.frames,
        [
            record.sample_peak[0].to_bits(),
            record.sample_peak[1].to_bits(),
            record.true_peak[0].to_bits(),
            record.true_peak[1].to_bits(),
        ],
        [record.start, record.last, record.playing],
    )
}

// 44.1 kHz (441-frame records), 48, 22.05 (220 and 221 in turn) and 96 kHz (2x true peak):
// the records, and the summary they give, are the same bits for one block and for 12 seeded
// splits.
#[test]
fn records_are_the_same_bits_for_any_block_split() {
    for rate in [44_100, 48_000, 22_050, 96_000] {
        let frames = messy_signal(rate);
        let records = |sizes: &mut dyn Iterator<Item = usize>| {
            let mut measurer = Measurer::new(rate);
            let mut programme = Programme::new(rate);
            let mut records = Vec::new();
            feed(&mut measurer, &frames, sizes, &mut |record| {
                programme.absorb(record);
                records.push(record_bits(&record));
            });
            (records, format!("{:?}", programme.summary()))
        };
        let whole = records(&mut std::iter::once(frames.len()));
        assert!(whole.0.len() > 500, "{rate}: records made");
        for seed in 1..=12 {
            assert!(
                records(&mut block_sizes(seed)) == whole,
                "{rate} Hz, seed {seed}: the records differ from one block's"
            );
        }
    }
}

// The audio thread may build a measurer when a plan's rate changes, then run it: neither the
// construction nor processing, finishing or restarting touches the heap.
#[test]
fn measuring_allocates_nothing() {
    // Control: the counter must see an allocation, or the zeros below would prove nothing.
    let control = heap_calls_during(|| drop(std::hint::black_box(vec![0u8; 64])));
    assert!(control > 0, "the counting allocator is not counting");
    let frames = messy_signal(48_000);
    let mut slot = None;
    assert_eq!(
        heap_calls_during(|| slot = Some(Measurer::new(48_000))),
        0,
        "construction"
    );
    let mut measurer = slot.expect("built");
    let mut made = 0usize;
    let calls = heap_calls_during(|| {
        let mut emit =
            |record: Record| made += usize::from(std::hint::black_box(record).frames > 0);
        for chunk in frames.chunks(509) {
            measurer.process(chunk, true, &mut emit);
        }
        measurer.finish(&mut emit);
        measurer.restart();
        measurer.process(&frames[..4096], false, &mut emit);
        // Samples that are not numbers, and the largest finite ones, take the same path.
        let odd = [
            [f32::NAN, f32::INFINITY],
            [f32::NEG_INFINITY, f32::MAX],
            [-f32::MAX, f32::MAX],
            [f32::MAX, -f32::MAX],
        ];
        for _ in 0..300 {
            measurer.process(&odd, true, &mut emit);
        }
        measurer.finish(&mut emit);
    });
    assert_eq!(calls, 0, "processing touched the heap");
    assert!(made > 500, "records were made");
}

/// A `level` dBFS 1 kHz tone of `frames` frames at 48 kHz, on both channels.
fn tone(level: f64, frames: u64) -> Vec<[f32; 2]> {
    let segment = serde_json::json!([{"frames": frames, "dbfs": level, "hz": 1000,
                                      "phase_deg": 0.0, "fade_frames": 0, "shape": "sine"}]);
    synth(&segment, 48_000)
        .into_iter()
        .map(|v| [v, v])
        .collect()
}

// Finish ends a run: its partial record is `last` (peaks counted, power not), and the next
// record is a run's `start`. Gating blocks never span two runs: two runs of 0.39 s each give no
// 400 ms block, so no integrated loudness, though together they hold 0.78 s.
#[test]
fn restart_starts_a_new_run() {
    let mut measurer = Measurer::new(48_000);
    let mut programme = Programme::new(48_000);
    let mut records = Vec::new();
    let run = tone(-23.0, 39 * 480 + 100);
    for _ in 0..2 {
        measurer.process(&run, true, &mut |record| {
            programme.absorb(record);
            records.push(record);
        });
        measurer.finish(&mut |record| {
            programme.absorb(record);
            records.push(record);
        });
    }
    assert_eq!(records.len(), 80);
    for (at, record) in records.iter().enumerate() {
        assert_eq!(record.start, at % 40 == 0, "record {at} start");
        assert_eq!(record.last, at % 40 == 39, "record {at} last");
        assert_eq!(record.frames, if at % 40 == 39 { 100 } else { 480 });
    }
    let summary = programme.summary();
    assert_eq!(summary.integrated_lufs, None, "a block spanned the runs");
    assert_eq!(
        programme.momentary(),
        None,
        "39 whole records hold no momentary window"
    );
    assert_eq!(summary.frames, 2 * run.len() as u64);
    assert!(summary
        .sample_peak_dbfs
        .is_some_and(|peak| (peak + 23.0).abs() < 0.01));
}

// While the transport is stopped the measurer still runs (live notes), and its records say so:
// momentary reads them, the integrated loudness and the loudness range do not. A record is
// played only when every one of its frames was.
#[test]
fn only_played_records_count_toward_integrated_and_range() {
    let mut measurer = Measurer::new(48_000);
    let mut programme = Programme::new(48_000);
    let quiet = tone(-40.0, 5 * 48_000);
    measurer.process(&quiet, false, &mut |record| programme.absorb(record));
    let live = programme.momentary();
    assert!(
        live.is_some_and(|m| (m + 40.0).abs() < 0.1),
        "momentary reads live notes"
    );
    let played = tone(-23.0, 20 * 48_000);
    measurer.process(&played, true, &mut |record| programme.absorb(record));
    measurer.finish(&mut |record| programme.absorb(record));
    let summary = programme.summary();
    let integrated = summary.integrated_lufs.expect("an integrated loudness");
    assert!(
        (integrated + 22.9933).abs() < 0.005,
        "integrated {integrated}"
    );
    let range = summary.loudness_range_lu.expect("a loudness range");
    assert!(
        range < 0.1,
        "the stopped tone stayed out of the range: {range}"
    );

    let mut mixed = Vec::new();
    let mut measurer = Measurer::new(48_000);
    measurer.process(&quiet[..240], false, &mut |record| mixed.push(record));
    measurer.process(&quiet[240..960], true, &mut |record| mixed.push(record));
    assert_eq!(mixed.len(), 2);
    assert!(!mixed[0].playing, "half the first record was not played");
    assert!(mixed[1].playing);
}

// Reset forgets the programme: the readings, the gated blocks and windows, the peaks and the
// frames.
#[test]
fn reset_forgets_the_programme() {
    let mut loudness = Loudness::new(48_000);
    loudness.feed(&tone(-23.0, 5 * 48_000));
    loudness.finish();
    assert!(loudness.summary().integrated_lufs.is_some());
    loudness.reset();
    let summary = loudness.summary();
    assert_eq!(
        (
            summary.integrated_lufs,
            summary.loudness_range_lu,
            summary.true_peak_dbtp
        ),
        (None, None, None)
    );
    assert_eq!((summary.sample_peak_dbfs, summary.frames), (None, 0));
    assert_eq!(loudness.programme().momentary(), None);
}

// The offline path (`Loudness::feed`, every frame played) reads what the measurer and the
// programme read together.
#[test]
fn loudness_reads_what_its_parts_read() {
    let frames = messy_signal(48_000);
    let mut loudness = Loudness::new(48_000);
    for chunk in frames.chunks(777) {
        loudness.feed(chunk);
    }
    loudness.finish();
    let parts = read(&frames, 48_000, 3).summary;
    assert_eq!(format!("{:?}", loudness.summary()), format!("{parts:?}"));
}
