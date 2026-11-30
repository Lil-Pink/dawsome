//! Where Dawsome's own test plugins are: the folders scripts/build-test-plugins.sh fills
//! (`<target dir>/test-plugins`, `<target dir>/test-plugin-variants` and
//! `<target dir>/test-plugin-gui` for CLAP,
//! `<target dir>/test-plugins-vst3` for VST3), the real plugins fetched for tests, and the line a
//! test that cannot run here prints ([`skipped`]). Included as a module by the tests that load
//! them, unit tests as well as integration tests.

use std::path::PathBuf;

/// The test plugins' folder, holding `dawsome_test_plugin.clap` (sine and gain) and
/// `dawsome_test_crash.clap` (aborts as it loads). Panics with the fix when they are not built.
// Not every test crate that includes this module plays CLAP.
#[allow(dead_code)]
pub fn test_plugins() -> PathBuf {
    built("test-plugins", "dawsome_test_plugin.clap")
}

/// The variants' folder, holding `dawsome_test_variants.clap` (the big-state, failing and timer
/// sines).
// Not every test crate that includes this module plays the variants.
#[allow(dead_code)]
pub fn test_plugin_variants() -> PathBuf {
    built("test-plugin-variants", "dawsome_test_variants.clap")
}

/// The interface's folder, holding `dawsome_test_gui.clap` (the sine with an interface).
// Not every test crate that includes this module opens plugin windows.
#[allow(dead_code)]
pub fn test_plugin_gui() -> PathBuf {
    built("test-plugin-gui", "dawsome_test_gui.clap")
}

/// The VST3 test plugins' folder, holding the bundles `Dawsome Test VST3.vst3` (the sine, gain,
/// fail, tick, latency and view classes) and `Dawsome Test VST3 Crash.vst3` (its `ModuleEntry`
/// aborts).
// Not every test crate that includes this module plays VST3.
#[allow(dead_code)]
pub fn test_plugins_vst3() -> PathBuf {
    let binary = if cfg!(windows) {
        "Dawsome Test VST3.vst3/Contents/x86_64-win/Dawsome Test VST3.vst3"
    } else {
        "Dawsome Test VST3.vst3/Contents/x86_64-linux/Dawsome Test VST3.so"
    };
    built("test-plugins-vst3", binary)
}

/// Real plugins a script fetched for the tests, never shipped: `<target dir>/<folder>` when it
/// holds `file` (Surge XT's VST3 folder, `surge/linux-x86_64-vst3`, from
/// `scripts/fetch-surge.sh --vst3`; the VST3 test plugins' `vst3-test/<name>`, from
/// `scripts/fetch-vst3-test-plugins.sh`). `None` when it is not fetched: the test that wants it
/// says so ([`skipped`], its need this `folder`) and passes, as the install check does for the
/// bundled plugin. scripts/check.sh decides what is fetched by the same rule before the tests
/// run, from the pairs in tests/scripts/skipped_tests.py's `FETCHED`: a call with a new folder
/// or file changes that table too.
// Not every test crate that includes this module plays real plugins.
#[allow(dead_code)]
pub fn fetched(folder: &str, file: &str) -> Option<PathBuf> {
    let dir = target_dir().join(folder);
    dir.join(file).is_file().then_some(dir)
}

/// What a test that cannot run here says before it passes: `SKIPPED <test> [<need>]: <reason>`,
/// printed, and appended to the file `$DAWSOME_SKIPPED_TESTS` names when it is set. `need` is
/// what it lacked: a fetched folder under the target dir as [`fetched`] takes it
/// (`surge/linux-x86_64`), a path of the system's, or a word (`alsa-seq`, `non-root`,
/// `x-display`, `nested-x`). scripts/check.sh's full tier sets the file, lists its lines after
/// the tests and fails a skip whose need is on disk. Why: cargo shows no passing test's output,
/// so a plugin lookup that broke would skip every test of it and still pass, unseen.
// Not every test crate that includes this module has a test that skips.
#[allow(dead_code)]
pub fn skipped(test: &str, need: &str, reason: &str) {
    use std::io::Write;
    let line = format!("SKIPPED {test} [{need}]: {reason}\n");
    print!("{line}");
    if let Some(path) = std::env::var_os("DAWSOME_SKIPPED_TESTS") {
        // One write of the whole line, appended: the tests of a binary run on several threads.
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| file.write_all(line.as_bytes()))
            .unwrap_or_else(|e| panic!("{}: {e}", PathBuf::from(&path).display()));
    }
}

/// `<target dir>/<folder>`, which must hold `file`.
fn built(folder: &str, file: &str) -> PathBuf {
    let dir = target_dir().join(folder);
    assert!(
        dir.join(file).is_file(),
        "no {file} in {}: run scripts/build-test-plugins.sh (scripts/check.sh does)",
        dir.display()
    );
    dir
}

/// The target dir, found from the test binary's own place, `<target dir>/<profile>/deps/
/// <binary>`. Why not `CARGO_TARGET_TMPDIR`: Cargo sets it for integration tests only, and unit
/// tests load the plugins too.
fn target_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("the test binary has a path");
    exe.ancestors()
        .nth(3)
        .expect("the test binary is inside the target dir")
        .to_owned()
}
