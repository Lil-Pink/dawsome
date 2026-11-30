//! `dawsome render --report`: the loudness report of a render. The cases
//! tests/fixtures/gen_p40_expected.py names for the command line are fed, as 32-bit float WAVs,
//! to an input channel at unity (p40_input_48k.json, p40_input_44k.json: a bar is 1 s), so each
//! render is its signal frame for frame; each report reads the case within its document's
//! tolerance and within 0.01 of the generator's oracle. A report measures exactly the frames
//! the file holds, measuring changes no byte of the file, its bytes are the same for any
//! `--block`, and the flag is refused where it must be.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use dawsome_engine::dsp::loudness::Loudness;
use serde_json::Value;

#[path = "../../../tests/support/p40_signals.rs"]
mod p40_signals;

use p40_signals::{case, expected, frames_of, number, whole, within};

/// How far the report may lie from the generator's own reading: both implement one text in f64.
const ORACLE: f64 = 0.01;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures")
}

/// Fresh empty directory under cargo's per-target test directory.
fn temp_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("loudness_report")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Runs `dawsome render <project> <out> <extra>` with every per-user folder under `home`.
fn run_render(project: &Path, out: &Path, extra: &[&str], home: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dawsome"))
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
        .expect("run dawsome")
}

/// [`run_render`], requiring success.
fn render(project: &Path, out: &Path, extra: &[&str], home: &Path) {
    let output = run_render(project, out, extra, home);
    assert!(
        output.status.success(),
        "dawsome render {} {extra:?} failed: {}",
        project.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Writes `frames` as a 32-bit float stereo WAV at `rate`.
fn write_feed(path: &Path, frames: &[[f32; 2]], rate: u32) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(path, spec).expect("create feed");
    for frame in frames {
        for &value in frame {
            writer.write_sample(value).expect("write feed");
        }
    }
    writer.finalize().expect("finish feed");
}

/// A render's frames, left and right.
fn read_stereo(path: &Path) -> Vec<[f32; 2]> {
    let mut reader = hound::WavReader::open(path).expect("open rendered wav");
    assert_eq!(reader.spec().channels, 2);
    assert_eq!(reader.spec().sample_format, hound::SampleFormat::Float);
    let values: Vec<f32> = reader
        .samples::<f32>()
        .map(|v| v.expect("decodes"))
        .collect();
    values
        .chunks_exact(2)
        .map(|pair| [pair[0], pair[1]])
        .collect()
}

fn read_report(path: &Path) -> Value {
    let text = fs::read_to_string(path).expect("the report");
    serde_json::from_str(&text).expect("the report is JSON")
}

/// The report's field for a summary reading.
fn field(reading: &str) -> &'static str {
    match reading {
        "integrated" => "integrated_lufs",
        "range" => "loudness_range_lu",
        "true_peak" => "true_peak_dbtp",
        "sample_peak" => "sample_peak_dbfs",
        "non_finite" => "non_finite_samples",
        other => panic!("the report has no {other}"),
    }
}

#[test]
fn the_report_reads_the_known_answers() {
    let expected = expected();
    let dir = temp_dir("known_answers");
    for (at, entry) in expected["cli"].as_array().expect("cli").iter().enumerate() {
        let name = entry["case"].as_str().expect("a case");
        let case = case(&expected, name);
        let (frames, rate) = frames_of(&case["signal"]);
        let feed = dir.join(format!("feed{at}.wav"));
        write_feed(&feed, &frames, rate);
        let (out, report) = (
            dir.join(format!("out{at}.wav")),
            dir.join(format!("out{at}.json")),
        );
        let bars = whole(&entry["bars"]);
        let project = fixtures().join(entry["project"].as_str().expect("a project"));
        render(
            &project,
            &out,
            &[
                "--input-feed",
                feed.to_str().expect("utf-8"),
                "--bars",
                &bars.to_string(),
                "--report",
                report.to_str().expect("utf-8"),
            ],
            &dir,
        );
        let got = read_report(&report);
        if name == "full-scale floats" {
            // Every sample finite and every reading too: nothing reads as null.
            let text = fs::read_to_string(&report).expect("the report");
            assert!(!text.contains("null"), "{name}: {text}");
        }
        let rendered = bars * u64::from(rate);
        assert_eq!(got["format"], 1, "{name}");
        assert_eq!(whole(&got["sample_rate"]), u64::from(rate), "{name}");
        assert_eq!(whole(&got["frames"]), rendered, "{name}: frames");
        assert_eq!(number(&got["seconds"]), bars as f64, "{name}: seconds");
        assert!(
            frames.len() as u64 <= rendered,
            "{name}: the render holds the signal"
        );
        // The report holds the summary; momentary and short-term are the engine test's.
        let summary_checks = case["checks"]
            .as_array()
            .expect("checks")
            .iter()
            .filter(|check| check.get("span").is_none());
        for check in summary_checks {
            let reading = check["reading"].as_str().expect("a reading");
            let value = got[field(reading)].as_f64();
            assert!(
                within(check, value),
                "{name}: {reading} read {value:?}, expected {} -{}/+{} ({})",
                check["expect"],
                check["below"],
                check["above"],
                check["from"]
            );
            match (value, check["oracle"].as_f64()) {
                (None, None) => {}
                (Some(value), Some(oracle)) => assert!(
                    (value - oracle).abs() <= ORACLE,
                    "{name}: {reading} read {value}, the generator's oracle {oracle}"
                ),
                (value, oracle) => panic!("{name}: {reading} read {value:?}, oracle {oracle:?}"),
            }
        }
    }
}

const F1: &str = "f1_four_on_floor.json";

// The report measures exactly the frames the file holds (a 32-bit float file keeps them as
// they were measured), and the file is the same bytes with and without it.
#[test]
fn the_report_measures_the_file_and_changes_no_byte_of_it() {
    let dir = temp_dir("file");
    let project = fixtures().join(F1);
    let plain = dir.join("plain.wav");
    render(&project, &plain, &["--bars", "4"], &dir);
    let (measured, report) = (dir.join("measured.wav"), dir.join("measured.json"));
    render(
        &project,
        &measured,
        &["--bars", "4", "--report", report.to_str().expect("utf-8")],
        &dir,
    );
    assert!(
        fs::read(&plain).ok() == fs::read(&measured).ok(),
        "measuring changed the render"
    );
    let frames = read_stereo(&measured);
    let mut loudness = Loudness::new(44_100);
    loudness.feed(&frames);
    loudness.finish();
    let summary = loudness.summary();
    let got = read_report(&report);
    assert_eq!(whole(&got["frames"]), frames.len() as u64);
    assert_eq!(whole(&got["sample_rate"]), 44_100);
    let pairs = [
        ("integrated_lufs", summary.integrated_lufs),
        ("loudness_range_lu", summary.loudness_range_lu),
        ("true_peak_dbtp", summary.true_peak_dbtp),
        ("sample_peak_dbfs", summary.sample_peak_dbfs),
    ];
    // Within 1e-12, not equal: serde_json's default float parser may land one step off the
    // shortest form the report writes.
    for (key, value) in pairs {
        let read = got[key].as_f64();
        assert!(
            read.zip(value)
                .is_some_and(|(read, value)| (read - value).abs() < 1e-12)
                || read.is_none() && value.is_none(),
            "{key}: the report says {read:?}, the file reads {value:?}"
        );
    }
    assert!(summary.true_peak_dbtp.is_some() && summary.sample_peak_dbfs.is_some());
    // F1's clicks are 1.0: the true peak reads at least that, though the interpolator's phases
    // fall between the samples.
    assert!(
        summary.true_peak_dbtp >= summary.sample_peak_dbfs,
        "true peak {:?} under the sample peak {:?}",
        summary.true_peak_dbtp,
        summary.sample_peak_dbfs
    );
    let text = fs::read_to_string(&report).expect("the report");
    assert!(
        text.starts_with("{\"format\":1,\"sample_rate\":44100,\"frames\":")
            && text.ends_with("}\n"),
        "the report's fields in their order, one line: {text}"
    );
}

// The same render split into blocks of 1, 7, 64 and 4096 frames writes the same report bytes.
#[test]
fn the_report_is_the_same_bytes_for_any_block_size() {
    let dir = temp_dir("blocks");
    let project = fixtures().join(F1);
    let reports: Vec<Vec<u8>> = ["1", "7", "64", "4096"]
        .iter()
        .map(|block| {
            let (out, report) = (
                dir.join(format!("b{block}.wav")),
                dir.join(format!("b{block}.json")),
            );
            render(
                &project,
                &out,
                &[
                    "--bars",
                    "2",
                    "--block",
                    block,
                    "--report",
                    report.to_str().expect("utf-8"),
                ],
                &dir,
            );
            fs::read(&report).expect("the report")
        })
        .collect();
    assert!(reports.iter().all(|report| *report == reports[0]));
}

// `--report` without a file, given twice, or naming the project is refused, writing nothing.
#[test]
fn a_report_flag_out_of_place_is_refused() {
    let dir = temp_dir("refused");
    let project = fixtures().join(F1);
    let out = dir.join("out.wav");
    let report = dir.join("report.json");
    let report = report.to_str().expect("utf-8");
    let refusals: [(&[&str], &str); 3] = [
        (&["--report"], "--report needs a file"),
        (
            &["--report", report, "--report", report],
            "--report was given twice",
        ),
        (
            &["--report", project.to_str().expect("utf-8")],
            "f1_four_on_floor.json",
        ),
    ];
    for (extra, says) in refusals {
        let output = run_render(&project, &out, extra, &dir);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{extra:?} was taken");
        assert!(stderr.contains(says), "{extra:?}: {stderr}");
        assert!(!out.exists(), "{extra:?}: the render was written");
        assert!(
            !Path::new(report).exists(),
            "{extra:?}: a report was written"
        );
    }
    assert!(fs::read_to_string(&project).is_ok_and(|text| text.contains("kick")));
}

// Two of the output, `--midi-out-log` and `--report` naming one file are refused before the
// render, by the file they resolve to (`dir/./out.wav` is `dir/out.wav`): one would otherwise
// be written over the other. Nothing is written.
#[test]
fn outputs_naming_one_file_are_refused() {
    let dir = temp_dir("same_file");
    let project = fixtures().join(F1);
    let out = dir.join("out.wav");
    let both = dir.join("both.json");
    let same = |path: &Path| path.to_str().expect("utf-8").to_owned();
    let cases = [
        vec!["--report".to_owned(), same(&out)],
        vec!["--report".to_owned(), same(&dir.join(".").join("out.wav"))],
        vec![
            "--report".to_owned(),
            same(&both),
            "--midi-out-log".to_owned(),
            same(&both),
        ],
    ];
    for extra in cases {
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        let output = run_render(&project, &out, &extra, &dir);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{extra:?} was taken");
        assert!(stderr.contains("a file of its own"), "{extra:?}: {stderr}");
        assert!(!out.exists(), "{extra:?}: the render was written");
        assert!(!both.exists(), "{extra:?}: a log or report was written");
    }
}

// An output reached by a hard link, or by a link to a file not written yet, is the same file as
// that file's own name: refused, the existing render left as it was and nothing new written.
#[cfg(unix)]
#[test]
fn outputs_one_file_by_a_link_are_refused() {
    let dir = temp_dir("links");
    let project = fixtures().join(F1);
    let refused = |out: &Path, report: &Path| {
        let report = report.to_str().expect("utf-8");
        let output = run_render(&project, out, &["--report", report], &dir);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "--report {report} was taken");
        assert!(stderr.contains("a file of its own"), "{stderr}");
    };
    let a = dir.join("a.wav");
    render(&project, &a, &[], &dir);
    let before = fs::read(&a).expect("the render");
    let b = dir.join("b.wav");
    fs::hard_link(&a, &b).expect("a hard link");
    refused(&a, &b);
    assert!(fs::read(&a).ok() == Some(before), "the render was replaced");

    let real = dir.join("real");
    fs::create_dir_all(&real).expect("a folder");
    let target = real.join("target.wav");
    let out = dir.join("out.wav");
    std::os::unix::fs::symlink(Path::new("real/target.wav"), &out).expect("a link");
    refused(&out, &target);
    assert!(!target.exists(), "something was written through the link");
}

// A render holding samples that are not numbers (one NaN on both sides) still succeeds and
// reports: the bad samples counted, measured as silence, one warning line, and no number of the
// report left out or written as anything JSON cannot hold.
#[test]
fn non_finite_samples_are_counted_and_warned_of() {
    let expected = expected();
    let dir = temp_dir("non_finite");
    let (frames, rate) = frames_of(&case(&expected, "a NaN in the programme")["signal"]);
    let feed = dir.join("feed.wav");
    write_feed(&feed, &frames, rate);
    let (out, report) = (dir.join("out.wav"), dir.join("out.json"));
    let output = run_render(
        &fixtures().join("p40_input_48k.json"),
        &out,
        &[
            "--input-feed",
            feed.to_str().expect("utf-8"),
            "--bars",
            "15",
            "--report",
            report.to_str().expect("utf-8"),
        ],
        &dir,
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "the render failed: {stderr}");
    let warnings: Vec<&str> = stderr
        .lines()
        .filter(|line| line.contains("not numbers"))
        .collect();
    assert_eq!(warnings.len(), 1, "one warning: {stderr}");
    assert!(warnings[0].contains("2 samples"), "{}", warnings[0]);
    let text = fs::read_to_string(&report).expect("the report");
    for word in ["null", "NaN", "nan", "inf"] {
        assert!(!text.contains(word), "{word} in the report: {text}");
    }
    let got = read_report(&report);
    assert_eq!(whole(&got["non_finite_samples"]), 2);
    for key in [
        "integrated_lufs",
        "loudness_range_lu",
        "true_peak_dbtp",
        "sample_peak_dbfs",
    ] {
        assert!(
            got[key].as_f64().is_some_and(f64::is_finite),
            "{key}: {text}"
        );
    }
}
