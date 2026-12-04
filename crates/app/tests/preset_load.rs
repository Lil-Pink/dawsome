//! The preset load through the app's own door: `dawsome-app --load-preset ... --play-to
//! --save-to`, which opens the plugin's preset index with a preset child of the app itself
//! (`--preset-scan-child`), loads the preset as the window does and renders. Expected values
//! come from tests/fixtures/p47_expected.json (gen_p47_expected.py); every per-user folder is
//! the test's own.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../../tests/support/test_plugins.rs"]
mod test_plugins;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("folder");
    for entry in fs::read_dir(from).expect("fixtures").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

/// The frames of a 32-bit float stereo WAV file.
fn frames(wav: &[u8]) -> Vec<[f32; 2]> {
    let at = wav
        .windows(4)
        .position(|w| w == b"data")
        .expect("data chunk");
    let len = u32::from_le_bytes(wav[at + 4..at + 8].try_into().expect("len")) as usize;
    wav[at + 8..at + 8 + len]
        .chunks_exact(8)
        .map(|f| {
            let side = |i: usize| f32::from_le_bytes(f[i..i + 4].try_into().expect("f32"));
            [side(0), side(4)]
        })
        .collect()
}

fn loads() -> Value {
    let text = fs::read_to_string(fixtures().join("p47_expected.json")).expect("answers");
    serde_json::from_str::<Value>(&text).expect("JSON")["loads"].clone()
}

/// A folder of the test's own holding the presets copy and its preset files.
fn presets_copy(dir: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(dir);
    let plugins = dir.join("plugins");
    fs::create_dir_all(&plugins).expect("plugins");
    fs::copy(
        test_plugins::test_plugins().join("dawsome_test_plugin.clap"),
        plugins.join("dawsome_test_presets.clap"),
    )
    .expect("copy");
    copy_tree(
        &fixtures().join("p47/presets"),
        &plugins.join("dawsome_test_presets"),
    );
    plugins
}

/// `dawsome-app --load <project> --load-preset <pick> --play-to <dir>/out.wav --save-to
/// <dir>/doc.json`, finding plugins in `plugins`, every per-user folder under `dir`.
fn door(dir: &Path, plugins: &Path, project: &Path, pick: &str) -> std::process::Output {
    door_with(dir, plugins, project, pick, &[])
}

/// [`door`], with `extra` arguments after the others.
fn door_with(
    dir: &Path,
    plugins: &Path,
    project: &Path,
    pick: &str,
    extra: &[std::ffi::OsString],
) -> std::process::Output {
    let home = dir.join("home");
    Command::new(env!("CARGO_BIN_EXE_dawsome-app"))
        .arg("--load")
        .arg(project)
        .arg("--plugin-path")
        .arg(plugins)
        .arg("--cache")
        .arg(dir.join("catalogue.json"))
        .arg("--cache-dir")
        .arg(dir.join("cache-dir"))
        .args(["--load-preset", pick])
        .arg("--play-to")
        .arg(dir.join("out.wav"))
        .arg("--save-to")
        .arg(dir.join("doc.json"))
        .args(extra)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("DAWSOME_CACHE_HOME", dir.join("cache"))
        .env("DAWSOME_CONFIG_HOME", dir.join("config"))
        .env("DAWSOME_DATA_HOME", dir.join("data"))
        .output()
        .expect("dawsome-app runs")
}

/// The door's run of `case`: it succeeds, the saved document's plugin at `state_at` holds the
/// case's state, and the render its probes.
fn door_case(name: &str, state_at: &[&str]) {
    let case = &loads()[name];
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("preset-{name}"));
    let plugins = presets_copy(&dir);
    let project = fixtures().join(case["project"].as_str().expect("project"));
    let output = door(
        &dir,
        &plugins,
        &project,
        case["pick"].as_str().expect("pick"),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved: Value =
        serde_json::from_slice(&fs::read(dir.join("doc.json")).expect("saved")).expect("JSON");
    let state = state_at
        .iter()
        .fold(&saved, |value, key| match key.parse::<usize>() {
            Ok(at) => &value[at],
            Err(_) => &value[*key],
        });
    assert_eq!(state, &case["state"], "{name}");
    let rendered = frames(&fs::read(dir.join("out.wav")).expect("rendered"));
    assert_eq!(
        rendered.len() as u64,
        case["frames"].as_u64().expect("frames")
    );
    for (frame, value) in case["probes"].as_object().expect("probes") {
        let want = value.as_f64().expect("value") as f32;
        let got = rendered[frame.parse::<usize>().expect("frame")];
        assert_eq!(got, [want, want], "{name}: frame {frame}");
    }
    assert!(dir
        .join("cache-dir/presets")
        .read_dir()
        .expect("the index")
        .next()
        .is_some());
}

#[test]
fn a_preset_loaded_at_the_door_is_in_the_document_and_the_render() {
    door_case("door", &["channels", "0", "processor", "state"]);
}

// L5: the gain on an effect slot loads Minus 6 dB, and the sine plays through it halved.
#[test]
fn an_effect_slots_preset_loads_at_the_door() {
    door_case(
        "door_effect",
        &[
            "mixer",
            "inserts",
            "1",
            "effects",
            "0",
            "processor",
            "state",
        ],
    );
}

// Later, applied on the plugin's audio thread, never lands while
// the door's player is stopped and silent; the door says so and fails, rather than render the
// plugin's own state as if the preset were in it.
#[test]
fn a_preset_that_never_lands_fails_the_door() {
    let case = &loads()["door_later"];
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("preset-door-later");
    let plugins = presets_copy(&dir);
    let project = fixtures().join(case["project"].as_str().expect("project"));
    let output = door(
        &dir,
        &plugins,
        &project,
        case["pick"].as_str().expect("pick"),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains(case["warning"].as_str().expect("warning")),
        "{stderr}"
    );
    assert!(!dir.join("doc.json").exists(), "nothing saved");
}

// Through the door, on the fetched Surge XT: its patch
// Leads/µcomputer (named in Latin-1 by the plugin) is listed under its own name and loads by it.
#[test]
fn surge_loads_its_latin1_named_patch_by_name() {
    let Some(surge) = test_plugins::fetched("surge/linux-x86_64", "Surge XT.clap") else {
        test_plugins::skipped(
            "surge_loads_its_latin1_named_patch_by_name",
            "surge/linux-x86_64",
            "Surge XT is not fetched (scripts/fetch-surge.sh)",
        );
        return;
    };
    let text = fs::read_to_string(fixtures().join("p47_expected.json")).expect("answers");
    let answers = serde_json::from_str::<Value>(&text).expect("JSON")["surge"].clone();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("preset-door-surge");
    let _ = fs::remove_dir_all(&dir);
    let project = fixtures().join(answers["project"].as_str().expect("project"));
    let pick = format!(
        "channel:1:{}/{}",
        answers["non_ascii_category"].as_str().expect("category"),
        answers["non_ascii_name"].as_str().expect("name")
    );
    let output = door(&dir, &surge, &project, &pick);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved: Value =
        serde_json::from_slice(&fs::read(dir.join("doc.json")).expect("saved")).expect("JSON");
    assert!(
        saved["channels"][0]["processor"]["state"].is_string(),
        "the patch's state"
    );
}

fn vst3_answers() -> Value {
    let text = fs::read_to_string(fixtures().join("p47_expected.json")).expect("answers");
    serde_json::from_str::<Value>(&text).expect("JSON")["vst3"].clone()
}

/// The door on a VST3 case of gen_p47: the test VST3 module, the generator's preset folders
/// (`--vst3-preset-path`, never the standard ones), every per-user folder the test's own.
fn vst3_door(name: &str) -> (std::process::Output, PathBuf, Value) {
    let answers = vst3_answers();
    let case = answers["loads"][name].clone();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("preset-vst3-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let mut extra = Vec::new();
    for root in answers["roots"].as_array().expect("roots") {
        extra.push("--vst3-preset-path".into());
        extra.push(
            fixtures()
                .join(root.as_str().expect("root"))
                .into_os_string(),
        );
    }
    let project = fixtures().join(case["project"].as_str().expect("project"));
    let pick = case["pick"].as_str().expect("pick");
    let plugins = test_plugins::test_plugins_vst3();
    (door_with(&dir, &plugins, &project, pick, &extra), dir, case)
}

/// A VST3 door case that loads: the saved document's plugin at `state_at` holds the file's
/// states and the render the case's probes.
fn vst3_door_case(name: &str, state_at: &[&str]) {
    let (output, dir, case) = vst3_door(name);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved: Value =
        serde_json::from_slice(&fs::read(dir.join("doc.json")).expect("saved")).expect("JSON");
    let state = state_at
        .iter()
        .fold(&saved, |value, key| match key.parse::<usize>() {
            Ok(at) => &value[at],
            Err(_) => &value[*key],
        });
    assert_eq!(state, &case["state"], "{name}");
    let rendered = frames(&fs::read(dir.join("out.wav")).expect("rendered"));
    assert_eq!(
        rendered.len() as u64,
        case["frames"].as_u64().expect("frames")
    );
    for (frame, value) in case["probes"].as_object().expect("probes") {
        let want = value.as_f64().expect("value") as f32;
        let got = rendered[frame.parse::<usize>().expect("frame")];
        assert_eq!(got, [want, want], "{name}: frame {frame}");
    }
}

// P4: the VST3 sine's Dark/Low.vstpreset loaded at the door: the document holds the file's two
// states and the sine plays at 0.25.
#[test]
fn a_vst3_preset_file_loaded_at_the_door_is_in_the_document_and_the_render() {
    vst3_door_case("door_sine", &["channels", "0", "processor", "state"]);
}

// P4: the VST3 gain on an effect slot loads Half (at the top of its folder: `effect:1:/Half`),
// and the VST3 sine plays through it halved.
#[test]
fn a_vst3_effect_slots_preset_file_loads_at_the_door() {
    let state_at = [
        "mixer",
        "inserts",
        "1",
        "effects",
        "0",
        "processor",
        "state",
    ];
    vst3_door_case("door_effect", &state_at);
}

// P4: a preset file cut after its header is refused at the door in plain words, and nothing
// is rendered or saved.
#[test]
fn a_broken_vst3_preset_file_fails_the_door() {
    let (output, dir, case) = vst3_door("door_cut");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains(case["refused"].as_str().expect("refused")),
        "{stderr}"
    );
    assert!(!dir.join("doc.json").exists(), "nothing saved");
    assert!(!dir.join("out.wav").exists(), "nothing rendered");
}
