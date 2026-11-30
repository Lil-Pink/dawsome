//! Keyed slices through the engine, against tests/fixtures/gen_p43_expected.py's known answers
//! (p43_expected.json): the version-14 documents and their refusals, each slice's zone, the
//! renders at every block split, the zones kept through an unrelated edit (a sounding slice goes
//! on) and made anew by a moved marker, a crop in front carrying the markers, no heap call
//! through a plan swap that brings a keyed-slice sampler in, and Slice to keys' documents with
//! one undo giving the bytes back. The command line's renders are in crates/cli/tests.

use std::convert::Infallible;
use std::fs;
use std::path::{Path, PathBuf};

use dawsome_engine::compile::{ClipHint, ClipSound, Compiler, Sounds};
use dawsome_engine::dsp::edits::apply as apply_edits;
use dawsome_engine::dsp::instrument::Instrument;
use dawsome_engine::dsp::sampler::SampleBuffer;
use dawsome_engine::edit::slices::{slice_starts, slice_to_keys};
use dawsome_engine::edit::{self, sound_edits, Edit, Touched};
use dawsome_engine::plan::{PlanUpdate, PlayMode};
use dawsome_engine::project::{
    declick_frames, ChannelId, ClipId, ClipStretch, LoadError, PatternId, Project, SliceMode,
    SoundOp, StretchMode,
};
use dawsome_engine::realtime::{self, Player, RealtimeLink};
use dawsome_engine::transport::Control;
use serde_json::Value;

#[path = "../../../tests/support/counting_allocator.rs"]
mod counting_allocator;

use counting_allocator::heap_calls_during;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p43_expected.json"))
        .expect("p43_expected.json (run gen_p43_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

fn text(name: &str) -> String {
    fs::read_to_string(fixtures().join(name)).expect("a fixture")
}

fn load(name: &str) -> Project {
    Project::load_json(&text(name)).expect("loads")
}

fn saved(project: &Project) -> String {
    project.to_json().expect("writes") + "\n"
}

fn wav(path: &Path) -> SampleBuffer {
    let mut reader = hound::WavReader::open(path).expect("a test sample");
    assert_eq!(reader.spec().channels, 1);
    SampleBuffer::mono(
        reader
            .samples::<f32>()
            .map(|value| value.expect("reads"))
            .collect(),
    )
}

/// Sounds from the fixtures folder, every file at the project's rate already (48 kHz).
struct Fixtures;

impl Sounds for Fixtures {
    type Error = Infallible;

    fn sample(&mut self, path: &Path) -> Result<Option<SampleBuffer>, Infallible> {
        Ok(Some(wav(&fixtures().join(path))))
    }

    fn clip(&mut self, path: &Path, _hint: ClipHint) -> Result<ClipSound, Infallible> {
        Ok(ClipSound::Memory(wav(&fixtures().join(path))))
    }
}

fn compile(compiler: &mut Compiler, project: &Project, touched: &Touched) -> PlanUpdate {
    compiler.set_live_channel(Some(ChannelId(1)));
    compiler
        .compile_with(
            project,
            touched,
            PlayMode::Pattern(PatternId(1)),
            &mut Fixtures,
        )
        .expect("compiles")
}

fn playing(compiler: &mut Compiler, project: &Project) -> (RealtimeLink, Player) {
    let (mut link, player) = realtime::link(
        compile(compiler, project, &Touched::default()),
        project.tempo,
    );
    link.send(Control::Play).expect("room");
    (link, player)
}

/// `frames` frames of `player`, one `process` call per size in `sizes`.
fn render(
    player: &mut Player,
    frames: usize,
    sizes: impl IntoIterator<Item = usize>,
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
    }
    assert_eq!(done, frames, "ran out of block sizes");
    out
}

/// Edge sizes, then seeded ones.
fn block_sizes(seed: u64) -> impl Iterator<Item = usize> {
    let mut state = seed;
    let random = std::iter::repeat_with(move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % 5000).expect("below 5000") + 1
    });
    [1, 7, 64, 4096].into_iter().chain(random)
}

fn bits(frames: &[[f32; 2]]) -> Vec<[u32; 2]> {
    frames.iter().map(|frame| frame.map(f32::to_bits)).collect()
}

/// `out` at the case's probes, to the bit, and its sounding frames.
fn assert_probes(name: &str, out: &[[f32; 2]], want: &Value) {
    for probe in want["probes"].as_array().expect("probes") {
        let at = probe[0].as_u64().expect("a frame") as usize;
        let value = probe[1].as_f64().expect("a value") as f32;
        assert_eq!(
            out[at].map(f32::to_bits),
            [value.to_bits(); 2],
            "{name}, frame {at}: {:?}",
            out[at]
        );
    }
    let sounding = out.iter().filter(|frame| **frame != [0.0; 2]).count();
    assert_eq!(
        sounding as u64,
        want["sounding"].as_u64().expect("sounding"),
        "{name}"
    );
}

// Known answer 8, the format: every p43 document reads and saves back to its own bytes, at
// version 14 when it holds slices ("slices" written after "cut_itself"); a version-13 file saves
// back unchanged at 13; a version-13 build refused version 14 by its number, and this build
// refuses 15 so; the broken files are refused, each by the setting's name.
#[test]
fn p43_the_documents_are_version_14_and_save_back_to_their_bytes() {
    let answers = expected();
    let mut names: Vec<String> = answers["renders"]
        .as_object()
        .expect("renders")
        .values()
        .map(|case| case["fixture"].as_str().expect("fixture").to_owned())
        .collect();
    for case in answers["slice_to_keys"]
        .as_object()
        .expect("cases")
        .values()
    {
        for side in ["before", "after"] {
            if let Some(name) = case[side].as_str() {
                names.push(name.to_owned());
            }
        }
    }
    for name in &names {
        let file = text(name);
        let project = Project::load_json(&file).expect("loads");
        assert_eq!(saved(&project), file, "{name}: the same bytes");
        let slices = project.channels.values().any(|c| c.sound.slices.is_on());
        let edits = project
            .channels
            .values()
            .any(|c| !c.edits.nothing_to_write());
        let version = match (slices, edits) {
            (true, _) => 14,
            (false, true) => 8,
            (false, false) => 2,
        };
        assert!(
            file.starts_with(&format!("{{\"format_version\":{version},")),
            "{name}"
        );
    }
    assert!(text("p43_keys.json").contains(r#""cut_itself":true,"slices":"keys"}"#));
    assert!(text("p43_to_end.json").contains(r#""resonance":0.0,"slices":"to_end"}"#));
    let format = &answers["format"];
    let old = text(format["version_13_file"].as_str().expect("a file"));
    assert!(old.starts_with(r#"{"format_version":13,"#));
    assert_eq!(saved(&Project::load_json(&old).expect("loads")), old);
    let by_13 = format["refused_by_13"].as_str().expect("refused_by_13");
    assert!(
        by_13.starts_with("format_version 14 is not supported"),
        "{by_13}"
    );
    assert!(by_13.ends_with("11, 12 and 13)"), "{by_13}");
    let later =
        text("p43_keys.json").replacen(r#""format_version":14"#, r#""format_version":15"#, 1);
    let error = Project::load_json(&later).expect_err("refused");
    assert!(
        matches!(error, LoadError::UnsupportedVersion(15)),
        "{error}"
    );
    assert_eq!(
        error.to_string(),
        format["refused_15"].as_str().expect("refused_15")
    );
    for (name, case) in format["broken"].as_object().expect("broken") {
        let error = Project::load_json(case["document"].as_str().expect("a document"))
            .expect_err(name)
            .to_string();
        let want = case["error"].as_str().expect("an error");
        assert!(error.contains(want), "{name}: {error}");
    }
}

// The zones: for each case, slice i of the edited sound on key 60 + i, its first and last frame
// and the length of its fade out (96 frames, 50 for the short slice), as the generator lists them.
#[test]
fn p43_each_slice_is_a_zone_with_its_fade() {
    for (name, case) in expected()["renders"].as_object().expect("renders") {
        let project = load(case["fixture"].as_str().expect("fixture"));
        let channel = &project.channels[&ChannelId(1)];
        let sound = apply_edits(&wav(&fixtures().join(&channel.sample)), &channel.edits);
        let starts = slice_starts(&channel.edits.slice_markers(), sound.frames());
        let zones = Instrument::slices(
            &sound,
            &starts,
            channel.sound.slices == SliceMode::ToEnd,
            declick_frames(project.sample_rate),
        );
        let want: Vec<(u8, u64, u64, u64)> = case["zones"]
            .as_array()
            .expect("zones")
            .iter()
            .map(|zone| {
                let n = |i: usize| zone[i].as_u64().expect("a number");
                (n(0) as u8, n(1), n(2), n(3))
            })
            .collect();
        assert_eq!(zones.zone_spans(), want, "{name}");
    }
}

// Known answers 1-3 and 5's bits: each case played by the player (the pattern from its start)
// gives the generator's frames at its probes, and the same bits at every block split.
#[test]
fn p43_renders_are_the_generators_at_every_block_split() {
    for (name, case) in expected()["renders"].as_object().expect("renders") {
        let project = load(case["fixture"].as_str().expect("fixture"));
        let frames = case["frames"].as_u64().expect("frames") as usize;
        let (_link, mut player) = playing(&mut Compiler::new(), &project);
        let whole = render(&mut player, frames, [frames]);
        assert_probes(name, &whole, case);
        for seed in [3, 0xfeed] {
            let (_link, mut player) = playing(&mut Compiler::new(), &project);
            let split = render(&mut player, frames, block_sizes(seed));
            assert_eq!(bits(&split), bits(&whole), "{name}: seed {seed:#x}");
        }
    }
}

// Recheck risk 1: a recompile after an edit that changes nothing of the slices (a track added)
// makes no zones and keeps those the plan plays, so the slice sounding when the plan swaps goes
// on bit for bit; a marker moved (the editor's step) makes them anew and gives gen_p43's moved
// document; an op appended (a crop in front) carries the markers to the generator's frames.
#[test]
fn p43_an_unrelated_edit_keeps_the_zones_and_a_moved_marker_makes_them_anew() {
    let marked = load("p43_marked.json");
    let mut compiler = Compiler::new();
    let (_straight_link, mut straight) = playing(&mut Compiler::new(), &marked);
    let want = render(&mut straight, 9000, [9000]);
    let (mut link, mut player) = playing(&mut compiler, &marked);
    assert_eq!(compiler.slices_made(), 1);
    let mut out = render(&mut player, 3000, [3000]);
    let mut project = marked.clone();
    let track = project.playlist.next_track_id;
    let applied = edit::apply(
        &mut project,
        Edit::AddTrack {
            id: track,
            name: format!("Track {}", track.0),
        },
    )
    .expect("adds");
    link.push_plan(compile(&mut compiler, &project, &applied.touched))
        .expect("room");
    out.extend(render(&mut player, 6000, [6000]));
    assert_eq!(
        bits(&out),
        bits(&want),
        "key 61's slice went on through the swap"
    );
    assert_eq!(compiler.slices_made(), 1, "the same zones");

    let moved = sound_edits::move_marker(&marked, ChannelId(1), 9600, 8000, 19_200).expect("moves");
    let mut project = marked.clone();
    let applied = edit::apply(&mut project, moved).expect("moves");
    assert_eq!(saved(&project), text("p43_moved.json"));
    let _ = compile(&mut compiler, &project, &applied.touched);
    assert_eq!(compiler.slices_made(), 2, "made anew");
    let _ = compile(&mut compiler, &project, &Touched::default());
    assert_eq!(compiler.slices_made(), 2, "and kept");

    let crop = sound_edits::append(
        &marked,
        ChannelId(1),
        SoundOp::Crop {
            from: 1000,
            to: 19_200,
        },
        19_200,
    )
    .expect("crops");
    let mut project = marked.clone();
    edit::apply(&mut project, crop).expect("crops");
    assert_eq!(saved(&project), text("p43_cropped.json"));
}

// Known answer 5's allocation: a plan swap that brings a keyed-slice sampler in (the same
// channel a plain sampler before), notes from the pattern and live keys played over it, a Stop
// and a Play: Player::process never touches the heap.
#[test]
fn p43_no_heap_call_through_a_swap_that_brings_keyed_slices_in() {
    let control = heap_calls_during(|| drop(std::hint::black_box(vec![0u8; 64])));
    assert!(control > 0, "the counting allocator is not counting");
    let keyed = load("p43_keys.json");
    let mut plain = keyed.clone();
    if let Some(channel) = plain.channels.get_mut(&ChannelId(1)) {
        channel.sound.slices = SliceMode::Off;
    }
    let mut compiler = Compiler::new();
    let (mut link, mut player) = playing(&mut compiler, &plain);
    let mut out = vec![[0.0; 2]; 512];
    let mut calls = 0;
    for call in 0..400 {
        if call == 20 {
            let touched = Touched {
                channels: [ChannelId(1)].into(),
                ..Touched::default()
            };
            link.push_plan(compile(&mut compiler, &keyed, &touched))
                .expect("room");
        }
        if call % 9 == 4 {
            let key = 60 + (call % 5) as u8;
            link.send(Control::LiveNoteOn { key, velocity: 0.9 })
                .expect("room");
        }
        if call == 200 {
            link.send(Control::Stop).expect("room");
        }
        if call == 230 {
            link.send(Control::Play).expect("room");
        }
        calls += heap_calls_during(|| player.process(&mut out));
        link.drain_retired();
    }
    assert_eq!(calls, 0, "Player::process made {calls} heap calls");
}

// Known answer 7: Slice to keys' step on each source gives the generator's document by hand
// (the new channel, the notes' keys and ticks, the clip on the first track below with room, or
// on a track added), and its one inverse gives the source's bytes back; 65 slices and none are
// refused with the generator's words. A stretched clip's notes are the sound's at speed 1.
#[test]
fn p43_slice_to_keys_gives_its_documents_and_undo_gives_the_bytes_back() {
    for (name, case) in expected()["slice_to_keys"].as_object().expect("cases") {
        let before = text(case["before"].as_str().expect("before"));
        let mut project = Project::load_json(&before).expect("loads");
        let channel = ChannelId(case["channel"].as_u64().expect("a channel") as u32);
        let frames = case["frames"].as_u64().expect("frames");
        let clip = case["clip"].as_u64().map(|id| ClipId(id as u32));
        let step = slice_to_keys(&project, channel, frames, clip);
        if let Some(words) = case["refused"].as_str() {
            assert_eq!(step.expect_err(name).to_string(), words, "{name}");
            continue;
        }
        let applied = edit::apply(&mut project, step.expect(name)).expect("applies");
        assert_eq!(
            saved(&project),
            text(case["after"].as_str().expect("after")),
            "{name}"
        );
        edit::apply(&mut project, applied.inverse).expect("undoes");
        assert_eq!(saved(&project), before, "{name}: one undo");
    }
    let mut stretched = load("p43_stk_clip.json");
    if let Some(clip) = stretched.playlist.clips.get_mut(&ClipId(1)) {
        if let dawsome_engine::project::ClipItem::Audio { stretch, .. } = &mut clip.item {
            *stretch = Some(ClipStretch {
                mode: StretchMode::Resample,
                frames: 36_400,
                pitch: 0,
            });
        }
    }
    let plain = load("p43_stk_clip.json");
    let notes = |project: &Project| {
        let mut project = project.clone();
        let step = slice_to_keys(&project, ChannelId(1), 18_200, Some(ClipId(1))).expect("slices");
        edit::apply(&mut project, step).expect("applies");
        project.patterns[&PatternId(2)].notes.clone()
    };
    assert_eq!(notes(&stretched), notes(&plain), "a stretch moves no note");
}

/// Known answer: a keyed-slice sampler given another file (Change sample, a drop on its row)
/// loses its markers with the old file, and its slices go off in the same step, the cut kept:
/// the generator's document, its version back to 5; one undo gives the bytes back.
#[test]
fn p43_a_new_file_turns_the_slices_off_in_the_same_step() {
    let case = &expected()["new_file"];
    let before = text(case["before"].as_str().expect("before"));
    let mut project = Project::load_json(&before).expect("loads");
    let path = case["sample"].as_str().expect("sample");
    let applied = edit::apply(
        &mut project,
        Edit::SetChannelSample {
            id: ChannelId(1),
            path: path.into(),
        },
    )
    .expect("changes");
    let after = case["after"].as_str().expect("after").to_owned() + "\n";
    assert_eq!(saved(&project), after);
    assert_eq!(project.channels[&ChannelId(1)].sound.slices, SliceMode::Off);
    edit::apply(&mut project, applied.inverse).expect("undoes");
    assert_eq!(saved(&project), before, "one undo");
}
