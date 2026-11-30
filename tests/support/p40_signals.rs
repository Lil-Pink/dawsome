//! The signals of tests/fixtures/p40_expected.json, made from their descriptions exactly as
//! tests/fixtures/gen_p40_expected.py's `synth` makes them: frame n counted over the whole
//! signal, f64 arithmetic in the generator's order, then rounded to f32. Included as a module
//! by the loudness tests of the engine and of the command line.

use std::f64::consts::PI;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

/// The known answers, read from the fixtures folder.
pub fn expected() -> Value {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/p40_expected.json");
    let text = fs::read_to_string(path).expect("p40_expected.json");
    serde_json::from_str(&text).expect("parses")
}

/// The case named `name`.
pub fn case<'a>(expected: &'a Value, name: &str) -> &'a Value {
    expected["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

pub fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

pub fn whole(value: &Value) -> u64 {
    value.as_u64().expect("a whole number")
}

/// The f32 values of `segments` at `rate`.
pub fn synth(segments: &Value, rate: u32) -> Vec<f32> {
    let rate64 = f64::from(rate);
    let mut values = Vec::new();
    let mut n = 0u64;
    for segment in segments.as_array().expect("segments") {
        let frames = whole(&segment["frames"]);
        let Some(hz) = segment.get("hz").map(whole) else {
            values.extend((0..frames).map(|_| 0.0f32));
            n += frames;
            continue;
        };
        let amplitude = match segment.get("amplitude") {
            Some(amplitude) => number(amplitude),
            None => 10f64.powf(number(&segment["dbfs"]) / 20.0),
        };
        let fade = whole(&segment["fade_frames"]);
        let phase = number(&segment["phase_deg"]) * PI / 180.0;
        let square = segment["shape"] == "square";
        for j in 0..frames {
            let mut v = if segment["shape"] == "constant" {
                amplitude
            } else if !square {
                amplitude * (2.0 * PI * hz as f64 * n as f64 / rate64 + phase).sin()
            } else if (2 * hz * n / u64::from(rate)).is_multiple_of(2) {
                amplitude
            } else {
                -amplitude
            };
            let edge = j.min(frames - 1 - j);
            if edge < fade {
                v *= edge as f64 / fade as f64;
            }
            values.push(v as f32);
            n += 1;
        }
    }
    values
}

/// A case's signal as stereo frames (the right channel the left's unless it has segments of
/// its own, then each `non_finite` sample put in its place), and its rate.
pub fn frames_of(signal: &Value) -> (Vec<[f32; 2]>, u32) {
    let rate = u32::try_from(whole(&signal["rate"])).expect("a rate");
    let left = synth(&signal["segments"], rate);
    let right = match signal.get("right_segments") {
        Some(segments) => synth(segments, rate),
        None => left.clone(),
    };
    assert_eq!(left.len(), right.len(), "both sides as long");
    let mut frames: Vec<[f32; 2]> = left.into_iter().zip(right).map(|(l, r)| [l, r]).collect();
    for bad in signal["non_finite"].as_array().into_iter().flatten() {
        let value = match bad["value"].as_str().expect("a value") {
            "nan" => f32::NAN,
            "inf" => f32::INFINITY,
            "-inf" => f32::NEG_INFINITY,
            other => panic!("not a non-finite value: {other}"),
        };
        let frame = usize::try_from(whole(&bad["frame"])).expect("a frame");
        for side in bad["sides"].as_array().expect("sides") {
            frames[frame][usize::try_from(whole(side)).expect("a side")] = value;
        }
    }
    (frames, rate)
}

/// Whether `value` lies within a check's tolerance of its expect (both none counts).
pub fn within(check: &Value, value: Option<f64>) -> bool {
    match (check["expect"].as_f64(), value) {
        (None, None) => true,
        (Some(expect), Some(value)) => {
            let (below, above) = (number(&check["below"]), number(&check["above"]));
            expect - below - 1e-12 <= value && value <= expect + above + 1e-12
        }
        _ => false,
    }
}
