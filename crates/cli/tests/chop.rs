//! Chop at the snap, Split at markers and slice markers through `dawsome render`: each project
//! tests/fixtures/gen_p41_expected.py writes renders as its rules give. A clip and its pieces left
//! touching give the same bits (plain, by step, faded, at 174.5 BPM, stretched, warped, warped
//! and faded), whatever the block size; a piece moved to another track ramps over the 2 ms
//! declick at its edges and at those it left; a sound whose list holds only slice markers plays
//! as the sound with no list.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use sha2::{Digest, Sha256};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Fresh empty directory under cargo's per-target test directory (on the build drive).
fn temp_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// The bytes of one bar of `fixture` in song mode, rendered with `extra`, and its left side.
fn render_bar(fixture: &str, dir: &Path, extra: &[&str]) -> (Vec<u8>, Vec<f32>, Vec<f32>) {
    let out = dir.join(format!("{fixture}{}.wav", extra.concat()));
    let output = Command::new(env!("CARGO_BIN_EXE_dawsome"))
        .current_dir(repo_root())
        .arg("render")
        .arg(format!("tests/fixtures/{fixture}"))
        .arg(&out)
        .args(["--song", "--bars", "1", "--cache-dir"])
        .arg(dir.join("cache"))
        .args(extra)
        .output()
        .expect("run dawsome binary");
    assert!(
        output.status.success(),
        "dawsome render {fixture} failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = hound::WavReader::open(&out).expect("open rendered wav");
    assert_eq!(reader.spec().channels, 2, "output must be stereo");
    let interleaved: Vec<f32> = reader
        .samples::<f32>()
        .collect::<Result<_, _>>()
        .expect("decode samples");
    let left = interleaved.iter().copied().step_by(2).collect();
    let right = interleaved.iter().copied().skip(1).step_by(2).collect();
    (fs::read(&out).expect("the file"), left, right)
}

fn expected() -> Value {
    let path = repo_root().join("tests/fixtures/p41_expected.json");
    let text = fs::read_to_string(&path).expect("p41_expected.json (run gen_p41_expected.py)");
    serde_json::from_str(&text).expect("parses")
}

/// The SHA-256 of `left` and `right` interleaved, as the generator writes it.
fn sha_of(left: &[f32], right: &[f32]) -> String {
    let mut hash = Sha256::new();
    for (l, r) in left.iter().zip(right) {
        hash.update(l.to_le_bytes());
        hash.update(r.to_le_bytes());
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Asserts `fixture` renders as `want` says: its frames, its probes and the SHA-256 of its
/// interleaved floats. Gives the WAV's bytes.
fn renders_as(fixture: &str, want: &Value, dir: &Path) -> Vec<u8> {
    let (bytes, left, right) = render_bar(fixture, dir, &[]);
    let count = |value: &Value| usize::try_from(value.as_u64().expect("a count")).expect("fits");
    assert_eq!(left.len(), count(&want["frames"]), "{fixture}");
    for probe in want["probes"].as_array().expect("probes") {
        let at = count(&probe[0]);
        // The generator writes each f32 as the shortest f64 that names it, so `as f32` is exact.
        let side = |index: usize| probe[index].as_f64().expect("a value") as f32;
        assert_eq!(
            (left[at], right[at]),
            (side(1), side(2)),
            "{fixture} at {at}"
        );
    }
    let mut hash = Sha256::new();
    for (l, r) in left.iter().zip(&right) {
        hash.update(l.to_le_bytes());
        hash.update(r.to_le_bytes());
    }
    let hex: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(hex, want["sha256"].as_str().expect("sha256"), "{fixture}");
    bytes
}

// Every rendered chop: the clip and its pieces left touching, both the generator's bits and the
// same file byte for byte.
#[test]
fn p41_pieces_left_touching_play_the_clips_own_bits() {
    pieces_play_the_clips_bits("chops");
}

// Split at markers, every rendered case (a plain clip at 120 and 174.5 BPM, stretched, warped,
// faded, two markers in one tick, two on the ticks of the cuts before them at 60 BPM, markers
// too close at 400 BPM and a short first piece after a start that cuts nothing; one clip
// sounding at each cut): the pieces left in place play the uncut clip's exact bytes.
#[test]
fn p41_pieces_split_at_markers_play_the_clips_own_bits() {
    pieces_play_the_clips_bits("at_markers");
}

// Three clips sounding together, one cut (gen_p41's "layered"): the uncut and the cut renders
// each give the generator's bits, which sum the clips sounding in the order they start, but the
// two are not held to one another's bits: the second piece starts after the two clips over it,
// so from the cut the sum is taken in another order, and float addition is not associative.
// Every sample is within the generator's tolerance (2e-7 of full scale) of the uncut one, and
// the generator says whether any differs at all.
#[test]
fn p41_three_clips_sounding_at_a_cut_differ_at_most_in_their_last_bits() {
    let want = &expected()["layered"];
    let dir = temp_dir("p41_layered");
    let fixture = want["fixture"].as_str().expect("fixture");
    let cut = want["cut"].as_str().expect("cut");
    renders_as(fixture, &want["render"], &dir);
    renders_as(cut, &want["render_cut"], &dir);
    let (_, whole, _) = render_bar(fixture, &dir, &[]);
    let (_, pieces, _) = render_bar(cut, &dir, &[]);
    let tolerance = want["tolerance"].as_f64().expect("tolerance");
    let worst = whole
        .iter()
        .zip(&pieces)
        .map(|(a, b)| (f64::from(*a) - f64::from(*b)).abs())
        .fold(0.0, f64::max);
    assert!(worst <= tolerance, "a sample differs by {worst}");
    assert_eq!(
        whole != pieces,
        want["differs"].as_bool().expect("differs"),
        "the bits differ where the generator says"
    );
}

// A chop at 400 BPM that left a line too close to the clip's start uncut: the same bytes.
#[test]
fn p41_a_chop_that_left_a_line_too_close_plays_the_clips_own_bits() {
    pieces_play_the_clips_bits("chops_close");
}

/// Each rendered case of `section`: its project and the cut one render the generator's bits and
/// the same file byte for byte.
fn pieces_play_the_clips_bits(section: &str) {
    for (name, case) in expected()[section].as_object().expect("the section") {
        // A case written for the window's tests alone has no render to compare.
        let (Some(fixture), false) = (case["fixture"].as_str(), case["render"].is_null()) else {
            continue;
        };
        let dir = temp_dir(&format!("p41_{section}_{name}"));
        let whole = renders_as(fixture, &case["render"], &dir);
        let cut = case["cut"].as_str().expect("the chopped project");
        let pieces = renders_as(cut, &case["render"], &dir);
        assert!(whole == pieces, "{section} {name}: the cut file differs");
    }
}

// The chopped clip at block sizes 1, 7, 64 and 4096: the default block's bytes each time.
#[test]
fn p41_a_chopped_render_does_not_depend_on_the_block_size() {
    let dir = temp_dir("p41_blocks");
    let (first, ..) = render_bar("p41_step_after.json", &dir, &[]);
    for block in ["1", "7", "64", "4096"] {
        let (bytes, ..) = render_bar("p41_step_after.json", &dir, &["--block", block]);
        assert!(
            bytes == first,
            "--block {block} differs from the default block"
        );
    }
}

// A piece moved to track 2 ramps at both its edges, and the pieces it left at the edges it left.
#[test]
fn p41_a_moved_piece_ramps_at_its_edges() {
    let want = &expected()["moved"];
    let dir = temp_dir("p41_moved");
    renders_as(
        want["fixture"].as_str().expect("fixture"),
        &want["render"],
        &dir,
    );
}

// A list of slice markers alone: the render of the sound with no list, byte for byte.
#[test]
fn p41_slice_markers_alone_change_nothing_that_plays() {
    let want = &expected()["markers_only"];
    let dir = temp_dir("p41_markers_only");
    let marked = renders_as(
        want["marked"].as_str().expect("marked"),
        &want["render"],
        &dir,
    );
    let plain = renders_as(
        want["unmarked"].as_str().expect("unmarked"),
        &want["render"],
        &dir,
    );
    assert!(marked == plain, "the marked sound's file differs");
}

// Split inside a fade, as since 0.1.6: the uncut clip renders as its rule gives, and the cut
// one as the generator states: the left piece the fade's first part up to the seam's declick,
// the right piece at full level after its own (its probes on both sides of the seam).
#[test]
fn p41_a_split_inside_a_fade_ends_the_fade_at_the_cut() {
    let want = &expected()["split_in_fade"];
    let dir = temp_dir("p41_split_in_fade");
    let (_, left, right) = render_bar(want["fixture"].as_str().expect("fixture"), &dir, &[]);
    assert_eq!(
        sha_of(&left, &right),
        want["uncut_sha256"].as_str().expect("uncut_sha256"),
        "the uncut clip"
    );
    renders_as(want["cut"].as_str().expect("cut"), &want["render"], &dir);
}
