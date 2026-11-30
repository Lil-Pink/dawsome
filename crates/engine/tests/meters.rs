//! The master's meter on the player (`Control::Meter`): what it measures and what reaches the
//! UI through the meter ring. The output is the same bits with the meter on or off and for any
//! block split, and so are the records; the records are what a measurer reads of the frames
//! offline (the window shows what an export reports), clicks never among them; a Stop hands on
//! the last partial record; records made while stopped never take the room the next Play
//! needs; a song played twice from one place reads the same; a note played while stopped is
//! measured but not played; a link at another rate measures on that rate's grid. The spectrum's
//! feed (`Control::Spectrum`) leaves the output the same bits, hands on the master's frames
//! before any click, whole, stopped and playing, drops and counts what its ring has no room
//! for, and puts nothing on it while off. The heap is held to the audio thread's rule in
//! `player.rs` (`process_never_touches_the_heap`, the spectrum's ring filling and full too) and
//! here for a link at another rate.

use std::convert::Infallible;
use std::f64::consts::PI;

use dawsome_engine::compile::Compiler;
use dawsome_engine::dsp::loudness::{Measurer, Programme, Record};
use dawsome_engine::dsp::sampler::SampleBuffer;
use dawsome_engine::edit::Touched;
use dawsome_engine::plan::{PlanUpdate, PlayMode};
use dawsome_engine::project::{PatternId, Project};
use dawsome_engine::realtime::{self, Player, RealtimeLink};
use dawsome_engine::time;
use dawsome_engine::transport::Control;

#[path = "../../../tests/support/counting_allocator.rs"]
mod counting_allocator;

use counting_allocator::heap_calls_during;

const F1: &str = include_str!("../../../tests/fixtures/f1_four_on_floor.json");

/// F1 at `rate`: four kicks a bar at 120 BPM.
fn f1_at(rate: u32) -> Project {
    let mut project = Project::load_json(F1).expect("F1 loads");
    project.sample_rate = rate;
    project
}

/// One second of a 1 kHz tone at half scale at `rate`: what every kick plays, so each bar
/// holds a steady programme with a loudness to read.
fn tone(rate: u32) -> Vec<f32> {
    (0..rate)
        .map(|n| (0.5 * (2.0 * PI * 1000.0 * f64::from(n) / f64::from(rate)).sin()) as f32)
        .collect()
}

/// `project`'s pattern 1 compiled to loop, every channel playing `sample`, its first channel
/// the live one.
fn plan(project: &Project, sample: &[f32]) -> PlanUpdate {
    let mut compiler = Compiler::new();
    compiler.set_live_channel(project.channels.keys().next().copied());
    compiler
        .compile(
            project,
            &Touched::default(),
            PlayMode::Pattern(PatternId(1)),
            |_: &_| Ok::<_, Infallible>(SampleBuffer::from(sample.to_vec())),
        )
        .expect("in-memory samples load")
}

/// A player of `project` with `controls` waiting for its first call, and the UI half of its
/// link.
fn player(project: &Project, sample: &[f32], controls: &[Control]) -> (RealtimeLink, Player) {
    let (mut link, player) = realtime::link(plan(project, sample), project.tempo);
    for &control in controls {
        link.send(control).expect("room in the control ring");
    }
    (link, player)
}

fn frames_in_bars(project: &Project, bars: u32) -> usize {
    let ticks = project.meter_map().bar_start(i64::from(bars));
    let samples = time::tick_to_sample(ticks, project.sample_rate, project.tempo, project.ppq)
        .expect("a bar start fits in u64");
    usize::try_from(samples).expect("a render fits in memory")
}

/// Edge-case block sizes first, then seeded pseudo-random sizes from 1 to 5000 (as
/// `player.rs`'s).
fn block_sizes(seed: u64) -> impl Iterator<Item = usize> + Clone {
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

/// Renders `frames` frames from `player`, one call per size in `sizes`; after each call the
/// meter's records go into `records` when given (the UI draining), else they stay on the ring.
fn render(
    player: &mut Player,
    link: &mut RealtimeLink,
    frames: usize,
    sizes: impl IntoIterator<Item = usize>,
    mut records: Option<&mut Vec<Record>>,
) -> Vec<[f32; 2]> {
    let mut out = vec![[f32::NAN; 2]; frames];
    let mut done = 0;
    for size in sizes {
        if done == frames {
            break;
        }
        let end = (done + size).min(frames);
        player.process(&mut out[done..end]);
        done = end;
        if let Some(records) = records.as_deref_mut() {
            link.read_meter_records(records);
        }
    }
    assert_eq!(done, frames, "ran out of block sizes");
    out
}

fn bits(frames: &[[f32; 2]]) -> Vec<[u32; 2]> {
    frames.iter().map(|frame| frame.map(f32::to_bits)).collect()
}

/// A record as bits, so two compare exactly (and a NaN would not pass as equal to itself).
fn record_bits(record: &Record) -> (u64, u32, [u32; 2], [u32; 2], u32, bool, bool, bool) {
    (
        record.power.to_bits(),
        record.frames,
        record.sample_peak.map(f32::to_bits),
        record.true_peak.map(f32::to_bits),
        record.non_finite,
        record.start,
        record.last,
        record.playing,
    )
}

/// F1 played 3 bars at 48 kHz with the metronome on, stopped, then 1 s stopped: the frames
/// put out and the records the meter made, in block sizes `sizes`; with the spectrum's feed
/// on, its ring is left to fill (nobody reads it) and drop.
fn three_bars_and_a_stop(
    meter: bool,
    spectrum: bool,
    sizes: impl Iterator<Item = usize> + Clone,
) -> (Vec<[f32; 2]>, Vec<Record>) {
    let project = f1_at(48_000);
    let sample = tone(48_000);
    let (mut link, mut player) = player(
        &project,
        &sample,
        &[
            Control::Meter(meter),
            Control::Spectrum(spectrum),
            Control::Metronome(true),
            Control::Play,
        ],
    );
    let mut records = Vec::new();
    let played = frames_in_bars(&project, 3);
    let mut out = render(
        &mut player,
        &mut link,
        played,
        sizes.clone(),
        Some(&mut records),
    );
    link.send(Control::Stop).expect("room");
    out.extend(render(
        &mut player,
        &mut link,
        48_000,
        sizes,
        Some(&mut records),
    ));
    (out, records)
}

// The spectrum's feed too, its ring filling and dropping (7 s against its 0.5 s): the output
// stays the same bits.
#[test]
fn the_output_is_the_same_bits_with_the_meter_on_or_off_and_for_any_split() {
    let (off, none) = three_bars_and_a_stop(false, false, [usize::MAX].into_iter());
    assert!(none.is_empty(), "a meter that is off makes no records");
    assert!(
        off.iter().any(|frame| *frame != [0.0; 2]),
        "F1 rendered silence"
    );
    let off = bits(&off);
    for seed in [1, 0x5eed, 0xdead_beef] {
        for (meter, spectrum) in [(true, false), (false, true), (true, true)] {
            let (on, records) = three_bars_and_a_stop(meter, spectrum, block_sizes(seed));
            assert_eq!(
                !records.is_empty(),
                meter,
                "seed {seed:#x}: records only with the meter on"
            );
            if let Some(frame) = off.iter().zip(&bits(&on)).position(|(a, b)| a != b) {
                panic!(
                    "seed {seed:#x}: frame {frame} differs with the meter {meter}, \
                     the spectrum {spectrum}"
                );
            }
        }
    }
}

#[test]
fn the_records_are_the_same_bits_for_any_block_split() {
    let (_, whole) = three_bars_and_a_stop(true, false, [usize::MAX].into_iter());
    let whole: Vec<_> = whole.iter().map(record_bits).collect();
    // 3 bars at 120 BPM are 6 s, 600 records, then the Stop's partial one (none: 6 s is whole
    // records) and 1 s stopped, 100 more.
    assert_eq!(whole.len(), 700, "the records of 7 s");
    for seed in [1, 0x5eed, 0xdead_beef] {
        let (_, split) = three_bars_and_a_stop(true, false, block_sizes(seed));
        let split: Vec<_> = split.iter().map(record_bits).collect();
        assert_eq!(
            split, whole,
            "seed {seed:#x}: the records differ from one block's"
        );
    }
}

// The window shows what an export reports: the player's records from Play are, bit for bit,
// what a measurer started at Play reads of the frames a player with the meter off (and no
// metronome) puts out, and the clicks the first adds are never measured.
#[test]
fn the_records_are_what_a_measurer_reads_of_the_frames_offline() {
    let project = f1_at(44_100);
    let sample = tone(44_100);
    let frames = frames_in_bars(&project, 2) + 1234;
    let (mut link, mut metered) = player(
        &project,
        &sample,
        &[
            Control::Metronome(true),
            Control::Meter(true),
            Control::Play,
        ],
    );
    let mut records = Vec::new();
    let heard = render(
        &mut metered,
        &mut link,
        frames,
        block_sizes(7),
        Some(&mut records),
    );
    link.send(Control::Stop).expect("room");
    render(&mut metered, &mut link, 1, [1], Some(&mut records));
    let (mut plain_link, mut plain) = player(&project, &sample, &[Control::Play]);
    let output = render(&mut plain, &mut plain_link, frames, [frames], None);
    assert_ne!(bits(&heard), bits(&output), "the metronome was heard");
    let mut measurer = Measurer::new(44_100);
    let mut offline = Vec::new();
    measurer.process(&output, true, &mut |record| offline.push(record));
    measurer.finish(&mut |record| offline.push(record));
    let played: Vec<_> = records
        .iter()
        .filter(|record| record.playing)
        .map(record_bits)
        .collect();
    let offline: Vec<_> = offline.iter().map(record_bits).collect();
    assert_eq!(
        played.len(),
        frames.div_ceil(441),
        "a record every 441 frames"
    );
    assert_eq!(
        played, offline,
        "the played records against the offline measurer's"
    );
}

#[test]
fn stop_hands_on_the_last_partial_record() {
    let project = f1_at(48_000);
    let sample = tone(48_000);
    let (mut link, mut player) = player(&project, &sample, &[Control::Meter(true), Control::Play]);
    let mut records = Vec::new();
    render(
        &mut player,
        &mut link,
        480 * 7 + 123,
        [1000].into_iter().cycle(),
        Some(&mut records),
    );
    assert_eq!(records.len(), 7, "the whole records so far");
    link.send(Control::Stop).expect("room");
    render(&mut player, &mut link, 10, [10], Some(&mut records));
    let last = records.last().expect("the partial record");
    assert_eq!(records.len(), 8, "the Stop handed the partial record on");
    assert!(
        last.last && last.playing,
        "it ends the played run: {last:?}"
    );
    assert_eq!(last.frames, 123);
    assert!(last.sample_peak[0] > 0.0, "it holds the tone's peaks");
    // The frames stopped since start a run of their own, on a grid from the Stop.
    render(&mut player, &mut link, 470, [470], Some(&mut records));
    let stopped = records.last().expect("the first stopped record");
    assert_eq!(records.len(), 9);
    assert!(stopped.start && !stopped.playing && stopped.frames == 480);
}

// The UI drains on its ticks, which stop once nothing moves: 60 s stopped with nobody draining
// leave the ring half full at most, so the next Play's records all fit, the first of them
// read right after the stopped ones.
#[test]
fn records_made_while_stopped_leave_the_next_play_its_room() {
    let rate = 8_000;
    let project = f1_at(rate);
    let sample = tone(rate);
    let (mut link, mut player) = player(&project, &sample, &[Control::Meter(true)]);
    render(
        &mut player,
        &mut link,
        60 * rate as usize,
        [512].into_iter().cycle(),
        None,
    );
    let dropped_stopped = link.meter_dropped();
    assert_eq!(
        dropped_stopped,
        6000 - 500,
        "60 s of stopped records, 6000, of which 500 were kept: half the ring"
    );
    link.send(Control::Play).expect("room");
    // 3 s played, still with nobody draining: 300 records, within the half left.
    render(
        &mut player,
        &mut link,
        3 * rate as usize,
        [333].into_iter().cycle(),
        None,
    );
    // The stopped run's partial record (60 s are whole records: none) is all Play may drop.
    assert_eq!(
        link.meter_dropped(),
        dropped_stopped,
        "no played record dropped"
    );
    let mut records = Vec::new();
    link.read_meter_records(&mut records);
    assert_eq!(records.len(), 800);
    assert!(records[..500].iter().all(|record| !record.playing));
    let first = records[500];
    assert!(
        first.playing && first.start,
        "the first played record follows: {first:?}"
    );
    assert!(records[500..]
        .iter()
        .all(|record| record.playing && record.frames == 80));
}

// Play and Record do not reset the integrated loudness or the range (only the window's Reset
// does), but a Play measures on a grid of its own from its first frame: the same 4 bars played
// twice from bar 1, a Reset between, read the same, whatever the block sizes.
#[test]
fn the_same_bars_played_twice_from_bar_1_read_the_same() {
    let project = f1_at(48_000);
    let sample = tone(48_000);
    let bars = frames_in_bars(&project, 4);
    let (mut link, mut player) = player(&project, &sample, &[Control::Meter(true), Control::Play]);
    let mut programme = Programme::new(48_000);
    let mut drained = Vec::new();
    let play = |link: &mut RealtimeLink, player: &mut Player, seed: u64| {
        let mut records = Vec::new();
        render(player, link, bars, block_sizes(seed), Some(&mut records));
        link.send(Control::Stop).expect("room");
        render(player, link, 1, [1], Some(&mut records));
        records
    };
    let first = play(&mut link, &mut player, 1);
    first.iter().for_each(|&record| programme.absorb(record));
    let once = programme.summary();
    drained.extend(first.iter().map(record_bits));
    // Stopped for a while (whole records: 2879 more frames after the 1 above), drained, and
    // the programme reset, as the window's Reset does.
    let mut stopped = Vec::new();
    render(
        &mut player,
        &mut link,
        2879,
        [700].into_iter().cycle(),
        Some(&mut stopped),
    );
    stopped.iter().for_each(|&record| programme.absorb(record));
    programme.reset();
    link.send(Control::Play).expect("room");
    let second = play(&mut link, &mut player, 0x5eed);
    second.iter().for_each(|&record| programme.absorb(record));
    let twice = programme.summary();
    assert!(
        once.integrated_lufs.is_some(),
        "the bars read a loudness: {once:?}"
    );
    assert_eq!(twice, once, "the second play reads as the first");
    let played = |records: &[Record]| -> Vec<_> {
        records
            .iter()
            .filter(|record| record.playing)
            .map(record_bits)
            .collect()
    };
    assert_eq!(
        played(&second),
        played(&first),
        "the played records, bit for bit"
    );
    assert_eq!(drained.len(), first.len());
}

// A key played while stopped is heard, so the peak meters and the momentary loudness answer it,
// but its records are not played: the integrated loudness and the range keep out of it.
#[test]
fn a_note_played_while_stopped_is_measured_and_not_played() {
    let project = f1_at(48_000);
    let sample = tone(48_000);
    let (mut link, mut player) = player(
        &project,
        &sample,
        &[
            Control::Meter(true),
            Control::LiveNoteOn {
                key: 60,
                velocity: 1.0,
            },
        ],
    );
    let mut records = Vec::new();
    render(
        &mut player,
        &mut link,
        48_000,
        [512].into_iter().cycle(),
        Some(&mut records),
    );
    assert_eq!(records.len(), 100);
    assert!(records.iter().all(|record| !record.playing));
    assert!(
        records.iter().any(|record| record.sample_peak[0] > 0.1),
        "the live note was measured"
    );
    let mut programme = Programme::new(48_000);
    records.iter().for_each(|&record| programme.absorb(record));
    assert!(
        programme.momentary().is_some(),
        "the momentary loudness answers it"
    );
    let summary = programme.summary();
    assert_eq!(summary.integrated_lufs, None);
    assert!(summary.sample_peak_dbfs.is_some());
}

// A project at another rate plays on a link of its own (a plan at another rate is refused, as
// before): its measurer is made with it, on the UI thread, so the audio thread measures on the
// new rate's grid with no heap call.
#[test]
fn a_link_at_another_rate_measures_on_its_own_grid_without_the_heap() {
    let control = heap_calls_during(|| drop(std::hint::black_box(vec![0u8; 64])));
    assert!(control > 0, "the counting allocator is not counting");
    let at_48 = f1_at(48_000);
    let (mut link, _player) = player(&at_48, &tone(48_000), &[]);
    let refused = link.push_plan(plan(&f1_at(22_050), &tone(22_050)));
    assert!(refused.is_err(), "a plan at another rate needs a new link");
    for (rate, lengths) in [(22_050, vec![220, 221, 220, 221]), (44_100, vec![441; 4])] {
        let project = f1_at(rate);
        let (mut link, mut player) = player(
            &project,
            &tone(rate),
            &[Control::Meter(true), Control::Play],
        );
        let mut out = vec![[0.0; 2]; 300];
        let calls: usize = (0..8)
            .map(|_| heap_calls_during(|| player.process(&mut out)))
            .sum();
        assert_eq!(calls, 0, "{rate} Hz: the measuring player touched the heap");
        let mut records = Vec::new();
        link.read_meter_records(&mut records);
        let got: Vec<u32> = records.iter().take(4).map(|record| record.frames).collect();
        assert_eq!(got, lengths, "{rate} Hz: the first records' frames");
    }
}

// Stop and Play in one call (nothing stopped between, as a quick double press sends them) still
// end the run and start Play's grid at its first frame: the bars then read as they read from a
// Play out of silence.
#[test]
fn stop_and_play_together_start_a_new_grid() {
    let project = f1_at(48_000);
    let sample = tone(48_000);
    let bars = frames_in_bars(&project, 2);
    let played_run = |records: &[Record]| -> Vec<_> {
        let start = records
            .iter()
            .rposition(|record| record.playing && record.start)
            .expect("a played run");
        records[start..]
            .iter()
            .filter(|record| record.playing)
            .map(record_bits)
            .collect()
    };
    let start = [Control::Meter(true), Control::Play];
    let (mut link, mut first) = player(&project, &sample, &start);
    let mut fresh = Vec::new();
    render(
        &mut first,
        &mut link,
        bars,
        block_sizes(3),
        Some(&mut fresh),
    );
    let (mut link, mut second) = player(&project, &sample, &start);
    let mut again = Vec::new();
    render(&mut second, &mut link, 1234, [1234], Some(&mut again));
    link.send(Control::Stop).expect("room");
    link.send(Control::Play).expect("room");
    render(
        &mut second,
        &mut link,
        bars,
        block_sizes(4),
        Some(&mut again),
    );
    let cut = again[2];
    assert!(
        cut.last && cut.playing && cut.frames == 274,
        "the cut run's partial: {cut:?}"
    );
    assert_eq!(played_run(&again), played_run(&fresh));
}

// The spectrum's feed (`Control::Spectrum`, on while the Meters window is open) hands the UI the
// frames the master puts out before any click, whole: nobody reading, the ring takes half a
// second (24 000 frames at 48 kHz) and counts the rest; read after every call, every frame
// arrives and none is dropped.
#[test]
fn the_spectrum_ring_carries_the_masters_frames_whole_and_counts_the_rest() {
    let project = f1_at(48_000);
    let sample = tone(48_000);
    let bars = frames_in_bars(&project, 3);
    let (mut quiet_link, mut quiet) = player(&project, &sample, &[Control::Play]);
    let master = render(&mut quiet, &mut quiet_link, bars, block_sizes(9), None);
    let (mut link, mut fed) = player(
        &project,
        &sample,
        &[
            Control::Spectrum(true),
            Control::Metronome(true),
            Control::Play,
        ],
    );
    render(&mut fed, &mut link, 30_000, block_sizes(5), None);
    let mut read = Vec::new();
    assert_eq!(link.read_spectrum(|frame| read.push(frame)), 24_000);
    assert_eq!(link.spectrum_dropped(), 6_000);
    assert!(
        bits(&read) == bits(&master[..24_000]),
        "the first half second, clicks left out"
    );
    read.clear();
    let mut done = 30_000;
    for size in block_sizes(6).filter(|&size| size <= 5_000) {
        if done == bars {
            break;
        }
        let mut out = vec![[0.0; 2]; size.min(bars - done)];
        fed.process(&mut out);
        done += out.len();
        link.read_spectrum(|frame| read.push(frame));
    }
    assert!(
        bits(&read) == bits(&master[30_000..]),
        "every frame from there"
    );
    assert_eq!(link.spectrum_dropped(), 6_000, "none dropped while read");
}

// A note played while stopped shows on the spectrum: it is fed whenever the player runs. Switched
// off (the window closed), its ring takes nothing more; never switched on, it took nothing.
#[test]
fn the_spectrum_is_fed_while_stopped_and_only_while_on() {
    let project = f1_at(48_000);
    let sample = tone(48_000);
    let note = Control::LiveNoteOn {
        key: 60,
        velocity: 1.0,
    };
    let blocks = || [512].into_iter().cycle();
    let (mut never_link, mut never) = player(&project, &sample, &[note, Control::Play]);
    render(&mut never, &mut never_link, 48_000, blocks(), None);
    assert_eq!(
        never_link.read_spectrum(|_| {}),
        0,
        "never on: an empty ring"
    );
    assert_eq!(never_link.spectrum_dropped(), 0);

    let (mut link, mut fed) = player(&project, &sample, &[Control::Spectrum(true), note]);
    let out = render(&mut fed, &mut link, 4_800, blocks(), None);
    let mut read = Vec::new();
    link.read_spectrum(|frame| read.push(frame));
    assert!(bits(&read) == bits(&out), "stopped: the live note's frames");
    assert!(read.iter().any(|frame| frame[0].abs() > 0.1), "it sounds");
    link.send(Control::Spectrum(false)).expect("room");
    render(&mut fed, &mut link, 4_800, blocks(), None);
    assert_eq!(link.read_spectrum(|_| {}), 0, "off: no more frames");
    assert_eq!(link.spectrum_dropped(), 0, "and none counted as dropped");
}

// The ring holds half a second at the project's rate, but never less than two of the spectrum's
// 4096-frame windows: 8192 frames at 8 kHz (half a second is 4000), 11 025 at 22.05 kHz, 48 000
// at 96 kHz.
#[test]
fn the_spectrum_ring_holds_half_a_second_and_two_windows_at_least() {
    for (rate, holds) in [(8_000, 8_192), (22_050, 11_025), (96_000, 48_000)] {
        let project = f1_at(rate);
        let (mut link, mut fed) = player(
            &project,
            &tone(rate),
            &[Control::Spectrum(true), Control::Play],
        );
        render(
            &mut fed,
            &mut link,
            50_000,
            [4096].into_iter().cycle(),
            None,
        );
        assert_eq!(link.read_spectrum(|_| {}), holds, "{rate} Hz");
        assert_eq!(link.spectrum_dropped(), 50_000 - holds as u64, "{rate} Hz");
    }
}
