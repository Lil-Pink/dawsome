//! Keyed slices through the command line: each render case of tests/fixtures/gen_p43_expected.py
//! (p43_expected.json: their SHA-256, probes, sounding frames and peak), the pattern Slice to
//! keys writes played back, and the same bytes at blocks of 1 and 7 frames. Every run gets
//! per-user folders of its own under the test's temp dir.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use sha2::{Digest, Sha256};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p43_expected.json"))
        .expect("p43_expected.json (run gen_p43_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

/// Fresh empty directory under cargo's per-target test directory.
fn temp_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("keyed_slices")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Runs `dawsome render <project> <out> <extra>` with every per-user folder under `home`.
fn render(project: &Path, out: &Path, extra: &[&str], home: &Path) {
    let output = Command::new(env!("CARGO_BIN_EXE_dawsome"))
        .current_dir(repo_root())
        .env("DAWSOME_DATA_HOME", home.join("data"))
        .env("DAWSOME_CACHE_HOME", home.join("cache"))
        .env("DAWSOME_CONFIG_HOME", home.join("config"))
        .env("DAWSOME_STATE_HOME", home.join("state"))
        .arg("render")
        .arg(project)
        .arg(out)
        .args(extra)
        .output()
        .expect("run dawsome");
    assert!(
        output.status.success(),
        "dawsome render {} failed: {}",
        project.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A render's frames, left and right.
fn read_stereo(path: &Path) -> Vec<[f32; 2]> {
    let mut reader = hound::WavReader::open(path).expect("open rendered wav");
    assert_eq!(reader.spec().channels, 2);
    let values: Vec<f32> = reader
        .samples::<f32>()
        .map(|v| v.expect("decodes"))
        .collect();
    values
        .chunks_exact(2)
        .map(|pair| [pair[0], pair[1]])
        .collect()
}

/// The SHA-256 of `frames` as 32-bit floats, little-endian, left then right.
fn frames_hash(frames: &[[f32; 2]]) -> String {
    let mut hasher = Sha256::new();
    for frame in frames {
        hasher.update(frame[0].to_le_bytes());
        hasher.update(frame[1].to_le_bytes());
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Asserts `frames` is render `name` of the generator: its length, its probes to the bit, its
/// sounding frames, its peak and the hash of every frame.
fn assert_render(name: &str, frames: &[[f32; 2]], want: &Value) {
    assert_eq!(
        frames.len() as u64,
        want["frames"].as_u64().expect("frames"),
        "{name}"
    );
    for probe in want["probes"].as_array().expect("probes") {
        let at = probe[0].as_u64().expect("a frame") as usize;
        let side = |index: usize| probe[index].as_f64().expect("a value") as f32;
        assert_eq!(
            frames[at].map(f32::to_bits),
            [side(1), side(2)].map(f32::to_bits),
            "{name}, frame {at}: {:?}",
            frames[at]
        );
    }
    let sounding = frames.iter().filter(|frame| **frame != [0.0; 2]).count();
    assert_eq!(
        sounding as u64,
        want["sounding"].as_u64().expect("a count"),
        "{name}: sounding frames"
    );
    assert_eq!(
        peak(frames),
        want["peak"].as_f64().expect("a peak") as f32,
        "{name}"
    );
    assert_eq!(
        frames_hash(frames),
        want["sha256"].as_str().expect("a hash"),
        "{name}: the frames differ from the generator's"
    );
}

fn peak(frames: &[[f32; 2]]) -> f32 {
    frames
        .iter()
        .flatten()
        .fold(0.0f32, |most, value| most.max(value.abs()))
}

/// Renders `answer`'s fixture (one bar, `extra` arguments) into `dir`: its frames and bytes.
fn rendered(dir: &Path, name: &str, answer: &Value, extra: &[&str]) -> (Vec<[f32; 2]>, Vec<u8>) {
    let project = fixtures().join(answer["fixture"].as_str().expect("fixture"));
    let out = dir.join(format!("{name}{}.wav", extra.join("")));
    let mut args = vec!["--bars", "1"];
    if let Some(pattern) = answer["pattern"].as_str() {
        args.extend(["--pattern", pattern]);
    }
    args.extend_from_slice(extra);
    render(&project, &out, &args, dir);
    (read_stereo(&out), fs::read(&out).expect("the render"))
}

/// Known answers 1-6: each case renders the generator's frames (each key alone, a choke, Play
/// to end, the markers as placed, one moved, a crop in front, found markers alone, a slice
/// shorter than the fade), and the same bytes with blocks of 1 and 7 frames as with 512; a crop
/// in front and found markers alone play the marked case's frames.
#[test]
fn p43_every_case_renders_its_known_answer_at_any_block_size() {
    let dir = temp_dir("known");
    let want = expected();
    let mut hashes = std::collections::BTreeMap::new();
    for (name, answer) in want["renders"].as_object().expect("renders") {
        let (frames, whole) = rendered(&dir, name, answer, &[]);
        assert_render(name, &frames, answer);
        hashes.insert(name.clone(), frames_hash(&frames));
        for block in ["1", "7"] {
            let (_, split) = rendered(&dir, name, answer, &["--block", block]);
            assert!(
                split == whole,
                "{name}: --block {block} renders other bytes"
            );
        }
    }
    assert_eq!(
        hashes["cropped"], hashes["marked"],
        "a crop in front plays the same slices"
    );
    assert_eq!(
        hashes["found"], hashes["marked"],
        "found markers slice as the hand's"
    );
    assert_ne!(
        hashes["moved"], hashes["marked"],
        "a moved marker moves the edge"
    );
}

/// The pattern Slice to keys wrote, played alone (`--pattern`): the sound again, slice by
/// slice, each cut by the next 50 frames before its own end.
#[test]
fn p43_the_pattern_slice_to_keys_wrote_plays_the_sound_back() {
    let dir = temp_dir("slice_to_keys");
    let answer = &expected()["stk_render"];
    let (frames, _) = rendered(&dir, "stk", answer, &[]);
    assert_render("stk", &frames, answer);
}
