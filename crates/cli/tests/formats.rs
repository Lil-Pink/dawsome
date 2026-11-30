//! FLAC, Ogg Vorbis and MP3 sounds played by a project through the command line: each of
//! tests/fixtures/gen_p45_expected.py's projects plays its sound from tick 0 on a clip one beat
//! long, at the sound's rate, and renders what the same project renders with the source WAV
//! the sound was encoded from: a FLAC's to the bit, a Vorbis's and an MP3's within their
//! tolerance at the frame p45_expected.json gives (MP3: the LAME delay plus 529 later).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn temp_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("formats")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p45_expected.json"))
        .expect("p45_expected.json (run gen_p45_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

/// `dawsome render <fixture> <dir>/<fixture>.wav --song --bits 32f`, every per-user folder under
/// `dir`; the frames it wrote, left and right.
fn render(fixture: &str, dir: &Path) -> Vec<[f32; 2]> {
    let out = dir.join(format!("{fixture}.wav"));
    let home = dir.join("home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dawsome"));
    for (name, folder) in [
        ("DAWSOME_DATA_HOME", "data"),
        ("DAWSOME_CACHE_HOME", "cache"),
        ("DAWSOME_CONFIG_HOME", "config"),
        ("DAWSOME_STATE_HOME", "state"),
        ("XDG_DATA_HOME", "xdg-data"),
        ("XDG_CACHE_HOME", "xdg-cache"),
        ("XDG_CONFIG_HOME", "xdg-config"),
        ("XDG_STATE_HOME", "xdg-state"),
    ] {
        command.env(name, home.join(folder));
    }
    let output = command
        .arg("render")
        .arg(fixtures().join(format!("{fixture}.json")))
        .arg(&out)
        .args(["--song", "--bits", "32f"])
        .output()
        .expect("run dawsome");
    assert!(
        output.status.success(),
        "dawsome render {fixture} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = hound::WavReader::open(&out).expect("open rendered wav");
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

// A FLAC plays exactly as the WAV it was encoded from: the same frames, bit for bit.
#[test]
fn a_flac_renders_as_its_source_wav() {
    let dir = temp_dir("flac");
    for name in expected()["flac"].as_object().expect("flac").keys() {
        let flac = render(&format!("p45_{name}"), &dir);
        let wav = render(&format!("p45_{name}_wav"), &dir);
        assert!(flac.iter().any(|frame| *frame != [0.0; 2]), "{name} sounds");
        assert_eq!(flac.len(), wav.len(), "{name}: length");
        let same = flac
            .iter()
            .zip(&wav)
            .all(|(a, b)| a[0].to_bits() == b[0].to_bits() && a[1].to_bits() == b[1].to_bits());
        assert!(same, "{name}: a frame differs from the WAV's");
    }
}

// Vorbis and MP3 play the source at the frame their decode puts it (0 and 1105), within their
// tolerance; one frame either side is further off than that.
#[test]
fn vorbis_and_mp3_render_their_source_at_its_frame() {
    let dir = temp_dir("lossy");
    let wav = render("p45_lossy_wav", &dir);
    for (kind, fixture) in [("vorbis", "p45_lossy_ogg"), ("mp3", "p45_lossy_mp3")] {
        let case = &expected()["lossy"][kind];
        let lossy = render(fixture, &dir);
        let offset = case["offset"].as_u64().expect("offset") as usize;
        let frames = case["source_frames"].as_u64().expect("frames") as usize;
        let tolerance = case["tolerance"].as_f64().expect("tolerance") as f32;
        let worst = |start: usize| {
            (0..frames)
                .map(|i| {
                    let got = lossy.get(start + i).copied().unwrap_or([0.0; 2]);
                    (got[0] - wav[i][0]).abs().max((got[1] - wav[i][1]).abs())
                })
                .fold(0f32, f32::max)
        };
        assert!(
            worst(offset) <= tolerance,
            "{kind}: off by {}",
            worst(offset)
        );
        assert!(worst(offset + 1) > tolerance, "{kind}: one frame late");
        if offset > 0 {
            assert!(worst(offset - 1) > tolerance, "{kind}: one frame early");
        }
    }
}
