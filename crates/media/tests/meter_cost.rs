//! What the master's meter (`Control::Meter`) and the spectrum's feed (`Control::Spectrum`, on
//! while the Meters window is open) cost the audio thread: the demo song (examples/demo.json,
//! its own sounds) played by `Player::process` in 512-frame calls with both off, the meter on,
//! and both on, each timed three times, the fastest kept. A timing, not a check: run it in
//! release, alone, `cargo test --release -p dawsome-media --test meter_cost -- --ignored
//! --nocapture`. The records and the spectrum's frames are drained between calls, outside the
//! timing, as the UI does.

use std::path::Path;
use std::time::{Duration, Instant};

use dawsome_engine::compile::Compiler;
use dawsome_engine::edit::Touched;
use dawsome_engine::plan::PlayMode;
use dawsome_engine::project::Project;
use dawsome_engine::realtime;
use dawsome_engine::transport::Control;
use dawsome_media::{MediaSounds, Playback};

const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo.json");

/// The time `Player::process` took over the whole demo, and the frames it put out.
fn play_demo(meter: bool, spectrum: bool) -> (Duration, usize) {
    let text = std::fs::read_to_string(DEMO).expect("the demo is there");
    let project = Project::load_json(&text).expect("the demo loads");
    let base = Path::new(DEMO).parent().expect("its folder");
    let mut sounds = MediaSounds::new(base, project.sample_rate, Playback::offline(None));
    let plan = Compiler::new()
        .compile_with(&project, &Touched::default(), PlayMode::Song, &mut sounds)
        .expect("the demo compiles");
    let (mut link, mut player) = realtime::link(plan, project.tempo);
    link.send(Control::Meter(meter)).expect("room");
    link.send(Control::Spectrum(spectrum)).expect("room");
    link.send(Control::Play).expect("room");
    let ticks = project
        .playlist
        .clips
        .values()
        .map(|clip| clip.start.0 + clip.length.0)
        .max()
        .expect("the demo has clips");
    let frames = player
        .tick_to_sample(dawsome_engine::time::Ticks(ticks))
        .expect("its end fits") as usize;
    let mut out = vec![[0.0f32; 2]; 512];
    let mut records = Vec::with_capacity(1000);
    let mut spent = Duration::ZERO;
    let mut done = 0;
    while done < frames {
        let start = Instant::now();
        player.process(&mut out);
        spent += start.elapsed();
        done += out.len();
        records.clear();
        link.read_meter_records(&mut records);
        link.read_spectrum(|frame| {
            std::hint::black_box(frame);
        });
    }
    (spent, done)
}

#[test]
#[ignore = "a timing, not a check: cargo test --release -p dawsome-media --test meter_cost -- --ignored --nocapture"]
fn the_meter_costs_the_audio_thread_this_much() {
    let fastest = |meter, spectrum| {
        (0..3)
            .map(|_| play_demo(meter, spectrum))
            .min_by_key(|&(spent, _)| spent)
            .expect("three runs")
    };
    let (off, frames) = fastest(false, false);
    let (on, _) = fastest(true, false);
    let (both, _) = fastest(true, true);
    let per_frame = |spent: Duration| spent.as_nanos() as f64 / frames as f64;
    let (off, on, both) = (per_frame(off), per_frame(on), per_frame(both));
    let core_share = |more: f64| more * 48_000.0 / 1e9 * 100.0;
    println!(
        "{frames} frames: meter off {off:.1} ns/frame, on {on:.1} ns/frame, the meter \
         {:.1} ns/frame, {:.2} % of a core at 48 kHz",
        on - off,
        core_share(on - off)
    );
    println!(
        "with the spectrum's feed too {both:.1} ns/frame, the feed {:.1} ns/frame, {:.2} % of \
         a core at 48 kHz",
        both - on,
        core_share(both - on)
    );
}
