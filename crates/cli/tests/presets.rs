//! The plugin preset index through the command line: `dawsome presets` and its child,
//! `dawsome scan --presets-child`, on copies of Dawsome's own test plugin whose file names give
//! them preset providers (crates/test-plugin/src/presets.rs), and on the fetched Surge XT. Every
//! expected value is read from tests/fixtures/p47_expected.json, which
//! tests/fixtures/gen_p47_expected.py writes from the provider's and the host's rules. Every run
//! passes --plugin-path, --cache and --cache-dir of its own and per-user folders of its own, so
//! no test reads or writes the user's catalogue, presets or index.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, UNIX_EPOCH};

use dawsome_host_common::presets::{self, IndexStatus, PresetRequest};
use dawsome_host_common::scan::{ChildCommand, Limits};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[path = "../../../tests/support/test_plugins.rs"]
mod test_plugins;

const PRESETS: &str = "dawsome_test_presets.clap";
const MANY: &str = "dawsome_test_many_presets.clap";
const STUCK: &str = "dawsome_test_stuck_presets.clap";
const FLAKY: &str = "dawsome_test_flaky_presets.clap";
const SINE: &str = "clap:org.dawsome.test.sine";
const GAIN: &str = "clap:org.dawsome.test.gain";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures() -> PathBuf {
    repo_root().join("tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p47_expected.json"))
        .expect("p47_expected.json (run gen_p47_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

fn text(value: &Value) -> &str {
    value.as_str().expect("a string")
}

/// Fresh empty directory under cargo's per-target test directory.
fn temp_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("presets")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    fs::canonicalize(&dir).expect("real path")
}

/// `dawsome` with every per-user folder under `dir`: a plugin's code runs in the children, so it
/// gets a home of its own too.
fn dawsome(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dawsome"));
    command
        .current_dir(repo_root())
        .env("HOME", dir.join("home"))
        .env("XDG_CONFIG_HOME", dir.join("home/config"))
        .env("XDG_DATA_HOME", dir.join("home/data"))
        .env("XDG_CACHE_HOME", dir.join("home/cache"))
        .env("XDG_DOCUMENTS_DIR", dir.join("home/documents"))
        .env("DAWSOME_CACHE_HOME", dir.join("cache"))
        .env("DAWSOME_CONFIG_HOME", dir.join("config"))
        .env("DAWSOME_DATA_HOME", dir.join("data"));
    command
}

/// The output of `command`, which must succeed.
fn run(command: &mut Command) -> String {
    let output = command.output().expect("dawsome runs");
    assert!(
        output.status.success(),
        "{:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8")
}

/// `dawsome presets` over the plugins in `plugins`, the catalogue and the index in `dir`.
fn presets_command(dir: &Path, plugins: &Path, plugin: &str) -> Command {
    let mut command = dawsome(dir);
    command
        .arg("presets")
        .arg("--plugin-path")
        .arg(plugins)
        .arg("--cache")
        .arg(dir.join("catalogue.json"))
        .arg("--cache-dir")
        .arg(dir.join("cache-dir"))
        .args(["--plugin", plugin]);
    command
}

fn set_mtime(file: &Path, ns: u64) {
    fs::File::options()
        .write(true)
        .open(file)
        .and_then(|f| f.set_modified(UNIX_EPOCH + Duration::from_nanos(ns)))
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
}

fn mtime_ns() -> u64 {
    expected()["mtime_ns"].as_u64().expect("mtime_ns")
}

fn otp(gain: f64) -> Vec<u8> {
    [b"OTP1".as_slice(), &gain.to_le_bytes()].concat()
}

/// A folder `plugins` in `dir` holding the test plugin as `name`; for the presets copy, the
/// generator's preset files beside it at the known modification time, and on Linux one more
/// whose name is not UTF-8 (git cannot hold it). Returns the folder and the plugin file.
fn plugin_copy(dir: &Path, name: &str) -> (PathBuf, PathBuf) {
    let plugins = dir.join("plugins");
    fs::create_dir_all(&plugins).expect("plugins");
    let file = plugins.join(name);
    fs::copy(
        test_plugins::test_plugins().join("dawsome_test_plugin.clap"),
        &file,
    )
    .expect("copy");
    if name == PRESETS || name == FLAKY {
        let ns = mtime_ns();
        let mut stack = vec![(
            fixtures().join("p47/presets"),
            plugins.join("dawsome_test_presets"),
        )];
        while let Some((from, to)) = stack.pop() {
            fs::create_dir_all(&to).expect("folder");
            for entry in fs::read_dir(&from).expect("fixtures").flatten() {
                let target = to.join(entry.file_name());
                if entry.path().is_dir() {
                    stack.push((entry.path(), target));
                } else {
                    fs::copy(entry.path(), &target).expect("copy");
                    set_mtime(&target, ns);
                }
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let odd = std::ffi::OsStr::from_bytes(b"\xff.otp");
            let odd = plugins.join("dawsome_test_presets/Pads").join(odd);
            fs::write(&odd, otp(0.5)).expect("odd name");
            set_mtime(&odd, ns);
        }
    }
    (plugins, file)
}

/// Preset files whose names are not UTF-8 in the presets copy: the one made on Linux.
const SKIPPED: u64 = if cfg!(unix) { 1 } else { 0 };

/// A JSON string's inside, as serde writes it (the paths the tests fill in).
fn json_inside(path: &Path) -> String {
    let quoted = serde_json::to_string(path.to_str().expect("UTF-8 path")).expect("json");
    quoted[1..quoted.len() - 1].to_owned()
}

/// The presets copy's index file: where `dawsome presets` with `--cache-dir dir/cache-dir`
/// keeps it.
fn index_path(dir: &Path, plugin: &Path) -> PathBuf {
    presets::index_file(&dir.join("cache-dir").join("presets"), plugin)
}

// The sine's and the gain's lists are the generator's, a file that is not a preset counted as
// unread and (Linux) a name that is not UTF-8 as skipped; the index file holds the generator's
// bytes; and the JSON form lists the same rows in the same order.
#[test]
fn the_presets_copy_lists_the_known_answers() {
    let dir = temp_dir("lists");
    let (plugins, file) = plugin_copy(&dir, PRESETS);
    let answers = expected();
    let sine = if cfg!(unix) { "sine_skipped" } else { "sine" };
    let listed = run(&mut presets_command(&dir, &plugins, SINE));
    assert_eq!(listed, text(&answers["lists"][sine]));

    let (size, mtime) = dawsome_host_common::catalogue::stamp(&file).expect("stamp");
    let index = answers["index_file"]
        .as_str()
        .expect("index_file")
        .replace(
            "$PRESETS",
            &json_inside(&plugins.join("dawsome_test_presets")),
        )
        .replace("$PLUGIN", &json_inside(&file))
        .replace("$SIZE", &size.to_string())
        .replace("$MTIME", &mtime.to_string())
        .replace("$SKIPPED", &SKIPPED.to_string());
    if cfg!(unix) {
        // The paths are written with `/` here; Windows writes its own separator.
        assert_eq!(
            fs::read_to_string(index_path(&dir, &file)).expect("index"),
            index
        );
    }

    let gain = if cfg!(unix) { "gain_skipped" } else { "gain" };
    let listed = run(&mut presets_command(&dir, &plugins, GAIN));
    assert_eq!(listed, text(&answers["lists"][gain]));

    let json: Value =
        serde_json::from_str(&run(presets_command(&dir, &plugins, SINE).arg("--json")))
            .expect("JSON");
    let rows: Vec<Value> = json["presets"]
        .as_array()
        .expect("presets")
        .iter()
        .map(|preset| Value::from(vec![preset["category"].clone(), preset["name"].clone()]))
        .collect();
    assert_eq!(Value::from(rows), answers["json_rows"]["sine"]);
    assert_eq!(
        (json["failed"].as_u64(), json["skipped"].as_u64()),
        (Some(1), Some(SKIPPED))
    );
    assert_eq!(json["status"], "ok");
}

// The child's own lines, exactly: one batch of 13 in the order declared and walked, then the
// result with the unreadable file and the locations. Linux: the expected paths use `/`.
#[cfg(unix)]
#[test]
fn the_child_prints_the_known_lines() {
    let dir = temp_dir("child");
    let (plugins, file) = plugin_copy(&dir, PRESETS);
    let printed = run(dawsome(&dir).args(["scan", "--presets-child"]).arg(&file));
    let folder = json_inside(&plugins.join("dawsome_test_presets"));
    let lines: Vec<String> = expected()["presets_child"]["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .map(|line| {
            text(line)
                .replace("$PRESETS", &folder)
                .replace("$SKIPPED", "1")
        })
        .collect();
    assert_eq!(printed.lines().collect::<Vec<_>>(), lines);
}

// The index is used again while nothing changed (a mark put into it shows), and made again when
// a preset file is touched or added, the plugin file changes, or it is of another version.
#[test]
fn the_index_is_used_while_current_and_made_again_when_stale() {
    let dir = temp_dir("stale");
    let (plugins, file) = plugin_copy(&dir, PRESETS);
    let staleness = &expected()["staleness"];
    let list = || run(&mut presets_command(&dir, &plugins, SINE));
    list();
    let index = index_path(&dir, &file);
    let mark = || {
        // After a "current" step the mark is still there; after a rebuild, "Low" is back.
        let saved = fs::read_to_string(&index).expect("index");
        let marked = saved.replace(r#""name":"Low""#, r#""name":"Marked""#);
        assert!(marked.contains(r#""name":"Marked""#));
        fs::write(&index, marked).expect("mark");
    };
    let state = |listed: &str| {
        if listed.contains("  Marked\n") {
            "current"
        } else {
            "stale"
        }
    };

    mark();
    assert_eq!(state(&list()), text(&staleness["nothing changed"]));

    mark();
    set_mtime(
        &plugins.join("dawsome_test_presets/Basses/Low.otp"),
        mtime_ns() + 100,
    );
    assert_eq!(state(&list()), text(&staleness["Basses/Low.otp touched"]));

    mark();
    let new = plugins.join("dawsome_test_presets/Basses/New.otp");
    fs::write(&new, otp(0.5)).expect("new preset");
    set_mtime(&new, mtime_ns());
    let listed = list();
    assert_eq!(state(&listed), text(&staleness["Basses/New.otp added"]));
    assert!(listed.contains("  New\n"), "{listed}");

    mark();
    let plugin_mtime = dawsome_host_common::catalogue::stamp(&file)
        .expect("stamp")
        .1;
    set_mtime(&file, plugin_mtime + 1_000_000_000);
    assert_eq!(
        state(&list()),
        text(&staleness["plugin file's mtime changed"])
    );

    mark();
    let saved = fs::read_to_string(&index).expect("index");
    fs::write(
        &index,
        saved.replacen(r#"{"version":1,"#, r#"{"version":2,"#, 1),
    )
    .expect("v2");
    assert_eq!(state(&list()), "stale");
    assert_eq!(text(&staleness["index of version 2"]), "ignored");
    assert!(fs::read_to_string(&index)
        .expect("index")
        .starts_with(r#"{"version":1,"#));
}

// A provider listing 20,001 presets: the child prints 801 batches (the last of one), the
// parent keeps the first 20,000 and counts one more, and the list is the generator's.
#[test]
fn past_the_cap_the_first_20000_are_kept() {
    let dir = temp_dir("many");
    let (plugins, file) = plugin_copy(&dir, MANY);
    let many = &expected()["many"];
    let printed = run(dawsome(&dir).args(["scan", "--presets-child"]).arg(&file));
    let batches: Vec<&str> = printed
        .lines()
        .filter_map(|line| line.strip_prefix(presets::BATCH_PREFIX))
        .collect();
    assert_eq!(
        batches.len() as u64,
        many["batch_lines"].as_u64().expect("lines")
    );
    let last: Vec<Value> = serde_json::from_str(batches.last().expect("a batch")).expect("batch");
    assert_eq!(
        last.len() as u64,
        many["last_batch"].as_u64().expect("last")
    );

    let listed = run(&mut presets_command(&dir, &plugins, SINE));
    let lines: Vec<&str> = listed.lines().collect();
    assert_eq!(
        lines.len() as u64,
        many["list_lines"].as_u64().expect("lines")
    );
    assert_eq!(lines[1].trim(), text(&many["first_row"]));
    assert_eq!(lines[lines.len() - 2].trim(), text(&many["last_row"]));
    assert_eq!(lines[lines.len() - 1], text(&many["footer"]));
    let hash: String = Sha256::digest(listed.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(hash, text(&many["list_sha256"]));
}

// A provider that hangs after 60 presets, run with short limits: the two batches printed are
// the list, saved as partial with the timeout's reason, and used again unscanned while nothing
// changed.
#[test]
fn a_provider_that_hangs_leaves_what_it_printed() {
    let dir = temp_dir("stuck");
    let (_, file) = plugin_copy(&dir, STUCK);
    let stuck = &expected()["stuck"];
    let request = PresetRequest {
        file,
        dir: dir.join("cache-dir").join("presets"),
        child: ChildCommand {
            program: PathBuf::from(env!("CARGO_BIN_EXE_dawsome")),
            args: vec!["scan".into(), "--presets-child".into()],
        },
        limits: Limits {
            quiet: Duration::from_secs_f64(stuck["quiet_s"].as_f64().expect("quiet")),
            total: Duration::from_secs(stuck["cap_s"].as_u64().expect("cap")),
        },
    };
    let started = Instant::now();
    let opened = presets::open(&request, &mut |_| {});
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    let index = &opened.index;
    let names: Vec<&str> = index
        .presets
        .iter()
        .map(|preset| preset.name.as_str())
        .collect();
    let kept: Vec<&str> = stuck["kept"]
        .as_array()
        .expect("kept")
        .iter()
        .map(text)
        .collect();
    assert_eq!(names, kept);
    assert_eq!(index.status, IndexStatus::Partial);
    assert_eq!(index.reason.as_deref(), Some(text(&stuck["reason"])));
    assert_eq!(
        presets::footer(index, index.presets.len()),
        text(&stuck["footer"])
    );
    assert!(opened.unsaved.is_none());
    let again = presets::open(&request, &mut |_| {});
    assert!(!again.scanned, "a partial index counts as current");
    assert_eq!(&again.index, index);
}

// A provider that refuses a file after reading another: a second child, asked for the refused
// files alone, lists it, so the list is the presets copy's; the file that is not a preset stays
// an error, the one the generator names.
#[test]
fn a_second_child_reads_what_the_first_was_refused() {
    let dir = temp_dir("flaky");
    let (plugins, _) = plugin_copy(&dir, FLAKY);
    let answers = expected();
    let sine = if cfg!(unix) { "sine_skipped" } else { "sine" };
    let listed = run(&mut presets_command(&dir, &plugins, SINE));
    assert_eq!(listed, text(&answers["lists"][sine]));
    let json: Value =
        serde_json::from_str(&run(presets_command(&dir, &plugins, SINE).arg("--json")))
            .expect("JSON");
    let flaky = &answers["flaky"];
    let folder = plugins.join("dawsome_test_presets");
    // The generator writes `/` below the folder; a child names a file as the system joins it
    // (`\` on Windows), the path the first child printed and the second was handed.
    let errors: Vec<Value> = flaky["errors"]
        .as_array()
        .expect("errors")
        .iter()
        .map(|error| {
            let below = text(&error["path"])
                .strip_prefix("$PRESETS/")
                .expect("a file below the folder");
            let path = below
                .split('/')
                .fold(folder.clone(), |path, name| path.join(name));
            let mut error = error.clone();
            error["path"] = Value::from(path.to_str().expect("UTF-8 path"));
            error
        })
        .collect();
    assert_eq!(json["failed"], flaky["failed"]);
    assert_eq!(json["errors"], Value::from(errors));
}

// Surge XT, the bundled plugin, when fetched: every factory patch on disk is listed under its
// folder exactly once, and the folders hold the counts the generator took from the files (the
// patches its own reader refuses in the first child are read by the second). The non-ASCII name comes through. Its user folder is the test's own home.
#[cfg(target_os = "linux")]
#[test]
fn surge_lists_its_factory_patches() {
    let Some(surge) = test_plugins::fetched("surge/linux-x86_64", "Surge XT.clap") else {
        test_plugins::skipped(
            "surge_lists_its_factory_patches",
            "surge/linux-x86_64",
            "Surge XT is not fetched (scripts/fetch-surge.sh)",
        );
        return;
    };
    let surge = fs::canonicalize(surge).expect("real path");
    let dir = temp_dir("surge");
    let answers = &expected()["surge"];
    let factory = surge.join("SurgeXTData/patches_factory");
    let listed = run(presets_command(&dir, &surge, text(&answers["plugin"])).arg("--json"));
    let json: Value = serde_json::from_str(&listed).expect("JSON");
    let below = |path: &Value| -> Option<String> {
        let path = Path::new(path.as_str()?);
        Some(path.strip_prefix(&factory).ok()?.to_str()?.to_owned())
    };
    let mut seen = std::collections::BTreeMap::<String, u64>::new();
    let mut files = std::collections::BTreeSet::new();
    for preset in json["presets"].as_array().expect("presets") {
        let Some(relative) = below(&preset["path"]) else {
            continue;
        };
        let folder = relative.rsplit_once('/').map_or("", |(folder, _)| folder);
        assert_eq!(preset["category"], folder, "{relative}");
        assert!(files.insert(relative.clone()), "{relative} listed twice");
        *seen
            .entry(folder.split('/').next().unwrap_or("").to_owned())
            .or_default() += 1;
    }
    // Its own reader refuses a varying few patches in one process (it parses XML from a buffer
    // with no terminating zero); the second child, asked for them alone, reads them all.
    let errors = json["errors"].as_array().expect("errors");
    assert_eq!(
        json["failed"].as_u64(),
        Some(0),
        "every patch read: {errors:?}"
    );
    for error in errors {
        let relative = below(&error["path"]).expect("a factory patch");
        assert!(
            files.insert(relative.clone()),
            "{relative} listed and refused"
        );
        *seen
            .entry(relative.split('/').next().unwrap_or("").to_owned())
            .or_default() += 1;
    }
    let folders: std::collections::BTreeMap<String, u64> = answers["folders"]
        .as_object()
        .expect("folders")
        .iter()
        .map(|(name, count)| (name.clone(), count.as_u64().expect("count")))
        .collect();
    assert_eq!(seen, folders);
    assert_eq!(
        files.len() as u64,
        answers["total"].as_u64().expect("total")
    );
    // Listed by its own name (Surge hands it in Latin-1, once read as U+FFFD), under its
    // folder.
    let non_ascii = json["presets"]
        .as_array()
        .expect("presets")
        .iter()
        .find(|preset| below(&preset["path"]).as_deref() == Some(text(&answers["non_ascii"])))
        .expect("the non-ASCII patch is listed");
    assert_eq!(non_ascii["name"], answers["non_ascii_name"]);
    assert_eq!(non_ascii["category"], answers["non_ascii_category"]);
}
