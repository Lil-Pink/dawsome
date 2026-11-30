//! `dawsome tempo`, the scripted door to tempo detection: every case
//! tests/fixtures/gen_p44_expected.py describes, read at its song's tempo, gives the reading
//! p44_expected.json states exactly (milli-BPM, level, source, ticks), and that reading lies
//! within the case's tolerance of the tempo its sound was built at (the truth), at a level the
//! case allows. A project's channel reads its sound at the project's tempo.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn expected() -> Value {
    let path = repo_root().join("tests/fixtures/p44_expected.json");
    let text = fs::read_to_string(&path).expect("p44_expected.json (run its generator)");
    serde_json::from_str(&text).expect("parses")
}

fn tempo(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dawsome"))
        .current_dir(repo_root().join("tests/fixtures"))
        .arg("tempo")
        .args(args)
        .output()
        .expect("run dawsome binary")
}

fn read(args: &[&str]) -> Value {
    let output = tempo(args);
    assert!(
        output.status.success(),
        "dawsome tempo {args:?} failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("one JSON object")
}

fn bpm(mbpm: &Value) -> String {
    let mbpm = mbpm.as_u64().expect("milli-BPM");
    format!("{}.{:03}", mbpm / 1000, mbpm % 1000)
}

#[test]
fn every_case_reads_as_its_generator_says_and_near_its_truth() {
    let expected = expected();
    let cases = expected["cases"].as_array().expect("cases");
    assert_eq!(
        cases.len(),
        18,
        "the ten cases (2, 3, 5 and 7 read twice) and the review's four"
    );
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let sound = case["sound"].as_str().expect("sound");
        let song = bpm(&case["song_mbpm"]);
        let got = read(&[sound, "--song-tempo", &song, "--json"]);
        let want = &case["reading"];
        for field in ["level", "source", "mbpm", "ticks"] {
            assert_eq!(got[field], want[field], "{name}: {field} ({got})");
        }
        let levels: Vec<&str> = case["levels"]
            .as_array()
            .expect("levels")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(
            levels.contains(&got["level"].as_str().expect("level")),
            "{name}: {got}"
        );
        if let Some(truth) = case["truth_mbpm"].as_i64() {
            let tolerance = case["tolerance_mbpm"].as_i64().expect("tolerance");
            let read = got["mbpm"].as_i64().expect("a tempo");
            // Read as up / down of the truth (case 11: the third, never sure).
            let ratio = case["read_as"].as_array().expect("read_as");
            let (up, down) = (
                ratio[0].as_i64().expect("up"),
                ratio[1].as_i64().expect("down"),
            );
            assert!(
                (read * down - truth * up).abs() <= tolerance * down,
                "{name}: {read} vs {truth} x {up}/{down}"
            );
        } else {
            assert!(got["mbpm"].is_null(), "{name}: no tempo");
        }
        if name.starts_with("10_") {
            assert_ne!(got["level"], "sure", "{name}: never sure");
        }
    }
}

// The drifting sound is never read as sure (gen_p44's case 10).
#[test]
fn a_drifting_tempo_is_never_sure() {
    let got = read(&["p44_sound/drift.wav", "--json"]);
    assert_ne!(got["level"], "sure", "{got}");
}

// A project's channel: its sound at the project's tempo (p44_clip_loop's 120 BPM, 4/4) gives
// the loop's 128 BPM from its 2 bars, as the file alone does; the plain form prints the same.
#[test]
fn a_projects_channel_reads_at_the_projects_tempo() {
    let got = read(&["p44_clip_loop.json", "--channel", "1", "--json"]);
    assert_eq!(
        (
            got["mbpm"].as_u64(),
            got["level"].as_str(),
            got["ticks"].as_i64()
        ),
        (Some(128_000), Some("sure"), Some(768))
    );
    assert_eq!(got["song_mbpm"].as_u64(), Some(120_000));
    let plain = tempo(&["p44_sound/loop128.wav"]);
    assert_eq!(
        String::from_utf8_lossy(&plain.stdout),
        "128000 sure length 768\n"
    );
    let none = tempo(&["p44_sound/silence.wav"]);
    assert_eq!(String::from_utf8_lossy(&none.stdout), "- none none -\n");
}

#[test]
fn a_bad_song_tempo_or_a_sensitivity_is_refused() {
    for args in [
        &["p44_sound/loop128.wav", "--song-tempo", "fast"][..],
        &["p44_sound/loop128.wav", "--song-tempo", "600"],
        &["p44_sound/loop128.wav", "--sensitivity", "50"],
        &["p44_sound/loop128.wav", "p44_sound/dc.wav"],
    ] {
        let output = tempo(args);
        assert!(!output.status.success(), "{args:?} is refused");
    }
}

// The held-out set (p44_holdout.json, its truths written before the rule's constants were frozen)
// through the binary: the generator writes its sounds and its own readings (exiting 1 on any
// reading off its truth), and the binary must give each the same reading, within tolerance of
// the truth at a level the case allows.
#[test]
fn the_held_out_set_reads_near_its_truths_through_the_binary() {
    let dir = std::env::temp_dir().join(format!("dawsome-p44-holdout-{}", std::process::id()));
    let python = if cfg!(windows) { "python" } else { "python3" };
    let made = Command::new(python)
        .current_dir(repo_root())
        .args(["-I", "tests/fixtures/gen_p44_expected.py", "--holdout"])
        .arg(&dir)
        .output()
        .expect("python runs");
    assert!(
        made.status.success(),
        "gen_p44_expected.py --holdout: {}{}",
        String::from_utf8_lossy(&made.stdout),
        String::from_utf8_lossy(&made.stderr)
    );
    let spec: Value = serde_json::from_str(
        &fs::read_to_string(repo_root().join("tests/fixtures/p44_holdout.json")).expect("spec"),
    )
    .expect("parses");
    let restated: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("readings.json")).expect("readings"))
            .expect("parses");
    let cases = spec["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 6);
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let sound = dir.join(format!("{name}.wav"));
        let song = bpm(&case["song_mbpm"]);
        let got = read(&[
            sound.to_str().expect("path"),
            "--song-tempo",
            &song,
            "--json",
        ]);
        for field in ["level", "source", "mbpm", "ticks"] {
            assert_eq!(got[field], restated[name][field], "{name}: {field} ({got})");
        }
        let allowed = case["levels"].as_array().expect("levels");
        assert!(allowed.contains(&got["level"]), "{name}: {got}");
        let (truth, tolerance) = (
            case["truth_mbpm"].as_i64().expect("truth"),
            case["tolerance_mbpm"].as_i64().expect("tolerance"),
        );
        let read = got["mbpm"].as_i64().expect("a tempo");
        assert!(
            (read - truth).abs() <= tolerance,
            "{name}: {read} vs {truth}"
        );
    }
    fs::remove_dir_all(&dir).expect("remove the held-out sounds");
}
