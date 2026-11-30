//! FLAC, Ogg Vorbis and MP3 through the decoder the app and the command line load sounds with
//! (`dawsome_media::decode`), held to tests/fixtures/gen_p45_expected.py's known answers
//! (p45_expected.json): FLAC to its source WAV's every value, Vorbis to the source's frame
//! count, MP3 to 1152 frames per MPEG frame (576 for MPEG-2) with the source at the LAME delay
//! plus 529 (and a CRC-protected file's Info frame as silence in front, as 0.1.6 decoded it), a
//! Vorbis file cut from another to that file's frames from the cut, and the lossy values within
//! a tolerance of the source's at that frame, never one frame off. FLAC deeper than 24 bits is
//! refused, naming its depth.

use std::path::{Path, PathBuf};

use dawsome_media::decode::{decode, probe, Decoded};
use dawsome_media::{StreamingSource, Waiting};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn expected() -> Value {
    let text = std::fs::read_to_string(fixtures().join("p45_expected.json"))
        .expect("p45_expected.json (run gen_p45_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

fn sound(answers: &Value, case: &Value, key: &str) -> PathBuf {
    fixtures()
        .join(answers["dir"].as_str().expect("dir"))
        .join(case[key].as_str().expect("a file name"))
}

fn uint(case: &Value, key: &str) -> u64 {
    case[key]
        .as_u64()
        .unwrap_or_else(|| panic!("{key} in {case}"))
}

fn values_sha(samples: &[f32]) -> String {
    let mut hasher = Sha256::new();
    for value in samples {
        hasher.update(value.to_le_bytes());
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The source WAV's values as hound reads them, scaled as the decoder scales integers.
fn source_values(path: &Path) -> Vec<f32> {
    let mut reader = hound::WavReader::open(path).expect("opens the source");
    let scale = 0.5f32.powi(i32::from(reader.spec().bits_per_sample) - 1);
    reader
        .samples::<i32>()
        .map(|value| value.expect("reads") as f32 * scale)
        .collect()
}

// Lossless: each FLAC decodes to its rate, channels and frame count, and to every value of the
// source it was encoded from, bit for bit (the generator's hash and hound's read of the WAV).
// The header gives the same rate, channels and length.
#[test]
fn flac_decodes_to_its_source_bit_for_bit() {
    let answers = expected();
    for (name, case) in answers["flac"].as_object().expect("flac") {
        let path = sound(&answers, case, "file");
        let decoded = decode(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
        let shape = (
            u64::from(decoded.sample_rate),
            decoded.channels as u64,
            decoded.frames() as u64,
        );
        let want = (
            uint(case, "rate"),
            uint(case, "channels"),
            uint(case, "frames"),
        );
        assert_eq!(shape, want, "{name}: rate, channels, frames");
        assert_eq!(
            values_sha(&decoded.samples),
            case["values_sha256"].as_str().expect("hash"),
            "{name}"
        );
        let source = source_values(&sound(&answers, case, "source"));
        assert!(
            decoded
                .samples
                .iter()
                .zip(&source)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "{name}: a value differs from the source's"
        );
        let info = probe(&path).expect("probes");
        let header = (
            u64::from(info.sample_rate),
            info.channels as u64,
            info.frames,
        );
        assert_eq!(header, (want.0, want.1, Some(want.2)), "{name}: header");
    }
}

/// The largest difference between `decoded`'s frame `start + i` and the source's frame `i`,
/// over every source frame from `from` (both sides); a frame before the decode's first or
/// after its last counts as silence. `from`: the first source frame a file cut from the
/// encoded one holds (0 for any other).
fn worst_error(decoded: &Decoded, source: &[f32], start: isize, from: usize) -> f32 {
    let mut worst = 0f32;
    for i in from..source.len() / 2 {
        for side in 0..2 {
            let got = usize::try_from(start + i as isize)
                .ok()
                .and_then(|at| decoded.samples.get(at * 2 + side))
                .copied()
                .unwrap_or(0.0);
            worst = worst.max((got - source[i * 2 + side]).abs());
        }
    }
    worst
}

// Lossy: Vorbis gives the frame count the encoder was told, MP3 1152 frames per audio frame
// (576 for MPEG-2) with the source starting at the LAME delay plus the decoder's 529, after a
// CRC-protected file's Info frame as 1152 (576) silent frames, and a cut Vorbis file the
// frames from its cut (a negative offset: the source frames before it are not in the file);
// every value lies within the tolerance of the source's at that frame, and one frame early or
// late does not.
#[test]
fn vorbis_and_mp3_decode_to_their_length_and_align_with_the_source() {
    let answers = expected();
    for (kind, case) in answers["lossy"].as_object().expect("lossy") {
        let decoded = decode(&sound(&answers, case, "file")).expect("decodes");
        assert_eq!(
            (u64::from(decoded.sample_rate), decoded.channels as u64),
            (uint(case, "rate"), uint(case, "channels")),
            "{kind}"
        );
        assert_eq!(
            decoded.frames() as u64,
            uint(case, "frames"),
            "{kind}: frames"
        );
        let source = source_values(&sound(&answers, case, "source"));
        assert_eq!(source.len() as u64, 2 * uint(case, "source_frames"));
        let offset = case["offset"].as_i64().expect("offset") as isize;
        let from = usize::try_from(-offset).unwrap_or(0);
        let tolerance = case["tolerance"].as_f64().expect("tolerance") as f32;
        let aligned = worst_error(&decoded, &source, offset, from);
        assert!(aligned <= tolerance, "{kind}: off by {aligned} aligned");
        for shift in [-1, 1] {
            let shifted = worst_error(&decoded, &source, offset + shift, from);
            assert!(
                shifted > tolerance,
                "{kind}: within {shifted} shifted {shift}"
            );
        }
    }
}

// FLAC deeper than 24 bits (gen_p45's "refused": 0.1.6 refused it, symphonia 0.6.1 decodes it
// to wrong values) is refused by the decode, the header read and the disk stream alike, with an
// error that names its depth.
#[test]
fn flac_deeper_than_24_bits_is_refused_naming_its_depth() {
    let answers = expected();
    for (name, case) in answers["refused"].as_object().expect("refused") {
        let path = sound(&answers, case, "file");
        let says = case["says"].as_str().expect("says");
        let errors = [
            decode(&path).err().map(|error| error.to_string()),
            probe(&path).err().map(|error| error.to_string()),
            StreamingSource::open(&path, 0, None, Waiting::UntilReady)
                .err()
                .map(|error| format!("{error:?}")),
        ];
        for (way, error) in ["decode", "probe", "stream"].iter().zip(errors) {
            let error = error.unwrap_or_else(|| panic!("{name}: the {way} opens it"));
            assert!(error.contains(says), "{name}: the {way} says {error:?}");
        }
    }
}
