//! `dawsome onsets`, the scripted door to Find hits: for every sound
//! tests/fixtures/gen_p42_expected.py describes, at sensitivities 0, 25, 50, 75 and 100, the
//! hits (frames and strengths, bit for bit), the slice markers they make (snapped to a rising
//! zero crossing, the found rule) and how many were found, as p42_expected.json states; at 50
//! the hits are gen_p39's onsets. A project's channel reads its sound through its edits.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::value::RawValue;
use serde_json::Value;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn expected(name: &str) -> Value {
    let path = repo_root().join("tests/fixtures").join(name);
    let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("{name} (run its generator)"));
    serde_json::from_str(&text).expect("parses")
}

fn onsets(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dawsome"))
        .current_dir(repo_root().join("tests/fixtures"))
        .arg("onsets")
        .args(args)
        .output()
        .expect("run dawsome binary")
}

fn printed(args: &[&str]) -> String {
    let output = onsets(args);
    assert!(
        output.status.success(),
        "dawsome onsets {args:?} failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("text")
}

fn frames(value: &Value) -> Vec<u64> {
    value
        .as_array()
        .expect("frames")
        .iter()
        .map(|frame| frame.as_u64().expect("a frame"))
        .collect()
}

/// The hits as frames and the bits of their strengths: each strength read from its text with
/// std's correctly rounded parse (serde_json's own reads some an ulp off).
fn hits_of(printed: &str) -> Vec<(u64, u64)> {
    let root: BTreeMap<&str, &RawValue> = serde_json::from_str(printed).expect("an object");
    let hits: Vec<BTreeMap<&str, &RawValue>> =
        serde_json::from_str(root["hits"].get()).expect("hits");
    hits.iter()
        .map(|hit| {
            let frame = hit["frame"].get().parse().expect("a frame");
            let strength: f64 = hit["strength"].get().parse().expect("a strength");
            (frame, strength.to_bits())
        })
        .collect()
}

fn wanted_hits(value: &Value) -> Vec<(u64, u64)> {
    value
        .as_array()
        .expect("hits")
        .iter()
        .map(|hit| {
            let strength: f64 = hit[1].as_str().expect("text").parse().expect("a number");
            (hit[0].as_u64().expect("a frame"), strength.to_bits())
        })
        .collect()
}

// Every sound at every sensitivity: the hits with their strengths, the slice markers and the
// count found, as the generator states them.
#[test]
fn p42_onsets_finds_the_hits_and_slice_markers_the_generator_states() {
    let want = expected("p42_expected.json");
    for (name, case) in want["detect"].as_object().expect("detect") {
        let file = case["file"].as_str().expect("file");
        for (sensitivity, at) in case["at"].as_object().expect("at") {
            let text = printed(&[
                file,
                "--sensitivity",
                sensitivity,
                "--slice-markers",
                "--json",
            ]);
            assert_eq!(
                hits_of(&text),
                wanted_hits(&at["hits"]),
                "{name} at {sensitivity}: the hits"
            );
            let object: Value = serde_json::from_str(&text).expect("json");
            assert_eq!(
                frames(&object["slice_markers"]),
                frames(&at["slice_markers"]),
                "{name} at {sensitivity}: the slice markers"
            );
            assert_eq!(
                object["found"], at["found"],
                "{name} at {sensitivity}: found"
            );
            let rise = want["rise"][sensitivity].as_str().expect("the rise's text");
            let rise: f64 = rise.parse().expect("a number");
            assert_eq!(
                object["rise"].as_f64().map(f64::to_bits),
                Some(rise.to_bits())
            );
        }
    }
}

// The plain form, one frame per line: at the default sensitivity (50) the onsets gen_p39 holds
// for its sounds; with --slice-markers the snapped ones.
#[test]
fn p42_onsets_prints_a_frame_a_line_and_the_onsets_at_its_default() {
    let p39 = expected("p39_expected.json");
    for (name, case) in p39["onsets"].as_object().expect("onsets") {
        let file = case["file"].as_str().expect("file");
        let lines: Vec<u64> = printed(&[file])
            .lines()
            .map(|line| line.parse().expect("a frame a line"))
            .collect();
        assert_eq!(lines, frames(&case["frames"]), "{name}");
    }
    let graded = &expected("p42_expected.json")["detect"]["graded"]["at"]["100"];
    let lines: Vec<u64> = printed(&[
        "p42_sound/graded.wav",
        "--sensitivity",
        "100",
        "--slice-markers",
    ])
    .lines()
    .map(|line| line.parse().expect("a frame a line"))
    .collect();
    assert_eq!(lines, frames(&graded["slice_markers"]));
}

// A project's channel: its sound through its edits at the project's rate (gen_p39's clicks on
// an audio clip), the slice markers Find hits places there.
#[test]
fn p42_onsets_reads_a_channels_sound_from_its_project() {
    let want = &expected("p42_expected.json")["split"];
    let fixture = want["fixture"].as_str().expect("fixture");
    let text = printed(&[fixture, "--channel", "1", "--slice-markers", "--json"]);
    let object: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(
        frames(&object["slice_markers"]),
        frames(&want["slice_markers"])
    );
}

// Mistyped command lines exit 2 and say why; a channel with no sound file exits 1.
#[test]
fn p42_onsets_refuses_what_it_cannot_read() {
    for args in [
        &["p42_sound/graded.wav", "--sensitivity", "101"][..],
        &["p42_sound/graded.wav", "--loud"],
        &[],
        &["p42_clicks_audio.json", "--channel", "x"],
    ] {
        let output = onsets(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}: says why");
    }
    let output = onsets(&["p42_clicks_audio.json", "--channel", "9"]);
    assert_eq!(output.status.code(), Some(1));
}
