//! A VST3 plugin's preset files (`.vstpreset`), listed from the folders the SDK's "Preset
//! Locations" page names without running any plugin code, and read whole for a load.
//!
//! Each standard folder holds `<vendor>/<plugin name>/` ([`folder_name`] makes each name fit a
//! file name). A file is listed when its 48-byte header names the plugin's class id, in any
//! case; its subfolder is its category (`""` at the top) and its name its file name without
//! the extension. The walk is host-common's, within one open's limits (entries, time, each real
//! folder once). A load reads the whole file and checks all of it ([`read_state`]); the
//! document then holds the file's two states as the project keeps a VST3 state.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use dawsome_engine::processor::Captured;
use dawsome_host_common::catalogue::PluginRecord;
use dawsome_host_common::presets::{
    self, IndexStatus, Location, LocationKind, Preset, PresetIndex, WalkBudget,
};

use crate::{preset, uid};

/// The preset files' extension, matched in any case.
pub const EXTENSION: &str = "vstpreset";

/// The largest preset file a load reads; a bigger one is refused.
pub const MAX_FILE: u64 = 64 << 20;

/// What the list says when its folders ran past the walk's limits.
pub const TOO_BIG: &str = "its preset folders hold too many files to read";

/// The characters a vendor's or plugin's name may not hold as a folder name, each made `_`.
const NOT_IN_NAMES: &str = "\\*?/:<>|";

/// The standard preset folders on Linux, in the order they are listed: the user's
/// (`$HOME/.vst3/presets`), every user's (`/usr/share/vst3/presets`,
/// `/usr/local/share/vst3/presets`) and the program's own (`<program folder>/vst3/presets`).
/// An empty `home` or `program` adds none.
pub fn linux_folders(home: Option<&str>, program: Option<&str>) -> Vec<String> {
    let home = home.filter(|home| !home.is_empty());
    let program = program.filter(|program| !program.is_empty());
    let mut folders = Vec::new();
    folders.extend(home.map(|home| format!("{}/.vst3/presets", home.trim_end_matches('/'))));
    folders.push("/usr/share/vst3/presets".to_owned());
    folders.push("/usr/local/share/vst3/presets".to_owned());
    folders.extend(program.map(|dir| format!("{}/vst3/presets", dir.trim_end_matches('/'))));
    folders
}

/// The standard preset folders on Windows, in the order they are listed, from the
/// environment's `var`: the user's (`%USERPROFILE%\Documents\VST3 Presets`), the user's
/// factory ones (`%APPDATA%\VST3 Presets`), every user's (`%PROGRAMDATA%\VST3 Presets`) and the
/// program's own (`<program folder>\VST3 Presets`). Joined with `\` whatever system runs it, so
/// it is tested anywhere. A variable unset or empty adds none.
pub fn windows_folders(var: impl Fn(&str) -> Option<String>, program: Option<&str>) -> Vec<String> {
    let var = |name: &str| var(name).filter(|value| !value.is_empty());
    let join = |base: &str, name: &str| format!("{}\\{name}", base.trim_end_matches(['\\', '/']));
    let documents = var("USERPROFILE").map(|profile| join(&profile, "Documents"));
    let program = program
        .filter(|program| !program.is_empty())
        .map(str::to_owned);
    [documents, var("APPDATA"), var("PROGRAMDATA"), program]
        .into_iter()
        .flatten()
        .map(|base| join(&base, "VST3 Presets"))
        .collect()
}

/// This system's standard preset folders for this program: [`windows_folders`] on Windows,
/// else [`linux_folders`]. Values that are not UTF-8 add none.
pub fn standard_folders() -> Vec<PathBuf> {
    let exe = std::env::current_exe().ok();
    let program = exe.as_deref().and_then(Path::parent).and_then(Path::to_str);
    #[cfg(windows)]
    let folders = windows_folders(|name| std::env::var(name).ok(), program);
    #[cfg(not(windows))]
    let folders = linux_folders(std::env::var("HOME").ok().as_deref(), program);
    folders.into_iter().map(PathBuf::from).collect()
}

/// A vendor's or plugin's name as a preset folder's name: each of `\*?/:<>|` made `_`, and a
/// name of nothing but dots and spaces (none at all included) `_`. Why the second: `.`, `..` and
/// an empty name are no folder below but this one or the one above, and Windows drops a name's
/// last dots and spaces, so `. .` is `..` there.
pub fn folder_name(name: &str) -> String {
    if name.chars().all(|c| matches!(c, '.' | ' ')) {
        return "_".to_owned();
    }
    name.chars()
        .map(|c| if NOT_IN_NAMES.contains(c) { '_' } else { c })
        .collect()
}

/// The folder below `root` that holds `plugin`'s presets: `<vendor>/<plugin name>`.
pub fn plugin_folder(root: &Path, plugin: &PluginRecord) -> PathBuf {
    root.join(folder_name(&plugin.vendor))
        .join(folder_name(&plugin.name))
}

/// The preset files in `roots`' folders for `plugin` (a VST3 class, its id the class id's
/// text) of the module `file`, as an index the Presets page reads like a CLAP one (never
/// saved): each file whose header names the class, `vst3:<id>` its plugin. Its locations are
/// the plugin's folders in `roots`' order, so the first is where a user's preset goes. Files
/// past [`presets::MAX_PRESETS`] are counted in `more`; folders past one open's walk limits end
/// the list there, as a partial one.
pub fn list(roots: &[PathBuf], plugin: &PluginRecord, file: &Path) -> PresetIndex {
    let id = format!("vst3:{}", plugin.id);
    let extensions = [EXTENSION.to_owned()];
    let mut budget = WalkBudget::per_open();
    let mut index = PresetIndex {
        version: presets::VERSION,
        file: file.to_owned(),
        size: 0,
        mtime: 0,
        status: IndexStatus::Ok,
        reason: None,
        skipped: 0,
        failed: 0,
        errors: Vec::new(),
        more: 0,
        locations: Vec::new(),
        presets: Vec::new(),
    };
    for root in roots {
        let folder = plugin_folder(root, plugin);
        index.locations.push(Location {
            provider: id.clone(),
            name: plugin.name.clone(),
            kind: LocationKind::File,
            path: Some(folder.to_string_lossy().into_owned()),
            flags: 0,
            extensions: extensions.to_vec(),
            walk: None,
        });
        let Some(walk) = presets::walk_bounded(&folder, &extensions, &mut budget) else {
            index.status = IndexStatus::Partial;
            index.reason = Some(TOO_BIG.to_owned());
            break;
        };
        index.skipped += walk.skipped;
        for walked in walk.files {
            let Some(path) = walked.path.to_str() else {
                index.skipped += 1;
                continue;
            };
            if !names_class(&walked.path, &plugin.id) {
                continue;
            }
            if index.presets.len() == presets::MAX_PRESETS {
                index.more += 1;
                continue;
            }
            let name = Path::new(&walked.relative)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or_default();
            index.presets.push(Preset {
                name: name.to_owned(),
                kind: LocationKind::File,
                path: Some(path.to_owned()),
                key: None,
                plugins: vec![id.clone()],
                category: walked.folder().unwrap_or_default().to_owned(),
                creators: Vec::new(),
                features: Vec::new(),
                flags: 0,
            });
        }
    }
    index
}

/// Whether the file at `path` starts with a preset header naming the class `class`, in any
/// case. Only the header is read.
fn names_class(path: &Path, class: &str) -> bool {
    let mut header = Vec::with_capacity(preset::HEADER);
    let read = open_regular(path)
        .and_then(|file| file.take(preset::HEADER as u64).read_to_end(&mut header));
    read.is_ok() && preset::class_of(&header).is_some_and(|named| named.eq_ignore_ascii_case(class))
}

/// The state a project keeps for the preset file at `path`, which must be a whole preset of the
/// class `class` (its id's text): the file's component and controller states as a preset of
/// that class alone (other chunks, such as the SDK's `Info`, left out), in base64. Why it is
/// refused, in plain words, when the file cannot be read, is over [`MAX_FILE`], is not a whole
/// preset file (short, cut, a chunk past its end) or is another class's.
pub fn read_state(path: &Path, class: &str) -> Result<Captured, String> {
    let class = uid::parse(class)
        .map(|cid| uid::text(&cid))
        .ok_or_else(|| format!("“{class}” is not a VST3 class id"))?;
    let mut bytes = Vec::new();
    open_regular(path)
        .and_then(|file| file.take(MAX_FILE + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("cannot read its preset file: {error}"))?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(format!("its preset file is over {} MiB", MAX_FILE >> 20));
    }
    let preset = preset::parse(&bytes).ok_or("its preset file is broken")?;
    if !preset.class.eq_ignore_ascii_case(&class) {
        return Err("its preset file is for another plugin".to_owned());
    }
    let normal = preset::write(&class, preset.component, preset.controller);
    Ok(Captured {
        bytes: normal.len(),
        state: BASE64.encode(&normal),
    })
}

/// `path` opened for reading when it is a regular file, judged on the opened handle, so a file
/// swapped for a FIFO, socket or device after the walk is refused too; on Unix opened without
/// waiting, since opening a FIFO with no writer waits forever.
fn open_regular(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use dawsome_host_common::catalogue::{GuiSupport, PluginKind};
    use serde_json::Value;

    use super::*;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
    }

    fn answers() -> Value {
        let text = std::fs::read_to_string(fixtures().join("p47_expected.json"))
            .expect("gen_p47_expected.py --write");
        serde_json::from_str::<Value>(&text).expect("JSON")["vst3"].clone()
    }

    fn strings(value: &Value) -> Vec<String> {
        value
            .as_array()
            .expect("a list")
            .iter()
            .map(|item| item.as_str().expect("text").to_owned())
            .collect()
    }

    fn record(name: &str, class: &str) -> PluginRecord {
        PluginRecord {
            id: class.to_owned(),
            name: name.to_owned(),
            vendor: "Dawsome".to_owned(),
            version: "1".to_owned(),
            kind: PluginKind::Effect,
            gui: GuiSupport::None,
            params: 1,
        }
    }

    fn named(vendor: &str, name: &str) -> PluginRecord {
        let answers = answers();
        let class = answers["lists"]["Dawsome Test Gain"]["class"]
            .as_str()
            .expect("the class");
        PluginRecord {
            vendor: vendor.to_owned(),
            ..record(name, class)
        }
    }

    // A vendor or plugin named ".", "..", nothing, or dots and spaces alone (which Windows reads
    // as ".." or nothing) lists inside the preset folders: its folder there is "_", and that is
    // the folder the footer names.
    #[test]
    fn dot_names_stay_inside_the_preset_folders() {
        let root = PathBuf::from("/nonexistent/dawsome/presets");
        for (vendor, name) in [("..", ".."), (".", "."), ("", ""), (". .", "... ")] {
            let index = list(
                std::slice::from_ref(&root),
                &named(vendor, name),
                Path::new("/m"),
            );
            let folder = index.locations[0].path.as_deref().expect("a folder");
            assert_eq!(
                Path::new(folder),
                root.join("_").join("_"),
                "{vendor:?} {name:?}"
            );
            assert!(index.presets.is_empty(), "{vendor:?} {name:?}");
        }
    }

    // A FIFO named like a preset file never blocks: the walk lists regular files alone, and a
    // listed file swapped for a FIFO is refused on its opened handle. Each call runs on a thread
    // given 5 s, so a regression fails here instead of hanging the tests.
    #[cfg(unix)]
    #[test]
    fn a_fifo_named_like_a_preset_never_blocks() {
        use std::sync::mpsc;
        use std::time::Duration;

        let base = std::env::temp_dir().join(format!("dawsome-vst3-fifo-{}", std::process::id()));
        let folder = base.join("V/N");
        std::fs::create_dir_all(&folder).expect("the folders");
        let fifo = folder.join("Pipe.vstpreset");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo runs");
        assert!(made.success(), "mkfifo");
        let within = |job: Box<dyn FnOnce() -> String + Send>| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || sender.send(job()));
            receiver
                .recv_timeout(Duration::from_secs(5))
                .unwrap_or_else(|_| "blocked".to_owned())
        };
        let (roots, plugin) = (vec![base.clone()], named("V", "N"));
        let listed = within(Box::new(move || {
            let index = list(&roots, &plugin, Path::new("/m"));
            format!("{} listed", index.presets.len())
        }));
        let (path, class) = (fifo.clone(), named("V", "N").id);
        let read = within(Box::new(move || match read_state(&path, &class) {
            Ok(_) => "read".to_owned(),
            Err(reason) => reason,
        }));
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(listed, "0 listed");
        assert!(read.starts_with("cannot read its preset file"), "{read}");
    }

    // gen_p47's name rule table and folder tables, as pure functions on any system.
    #[test]
    fn folder_names_and_standard_folders_are_the_sdks() {
        let answers = answers();
        for case in answers["folder_names"].as_array().expect("cases") {
            let [given, want] = [&case[0], &case[1]].map(|v| v.as_str().expect("text"));
            assert_eq!(folder_name(given), want, "{given:?}");
        }
        for case in answers["linux_folders"].as_array().expect("cases") {
            let home = case["home"].as_str();
            let program = case["program"].as_str();
            assert_eq!(
                linux_folders(home, program),
                strings(&case["folders"]),
                "{case}"
            );
        }
        for case in answers["windows_folders"].as_array().expect("cases") {
            let env: BTreeMap<String, String> =
                serde_json::from_value(case["env"].clone()).expect("env");
            let folders = windows_folders(|name| env.get(name).cloned(), case["program"].as_str());
            assert_eq!(folders, strings(&case["folders"]), "{case}");
        }
    }

    // Each plugin's list from the generator's folders, the second holding a name the first
    // has: the files naming its class (in any case, any extension case), as the page shows
    // them, and the first folder where a preset goes.
    #[test]
    fn each_plugin_lists_the_files_naming_its_class() {
        let answers = answers();
        let roots: Vec<PathBuf> = strings(&answers["roots"])
            .iter()
            .map(|root| fixtures().join(root))
            .collect();
        for (name, case) in answers["lists"].as_object().expect("lists") {
            let plugin = record(name, case["class"].as_str().expect("class"));
            let index = list(&roots, &plugin, Path::new("/module.vst3"));
            let rows = presets::rows(&index, &format!("vst3:{}", plugin.id));
            assert_eq!(
                rows.len(),
                index.presets.len(),
                "{name}: every one is the plugin's"
            );
            let text = presets::rows_text(&rows) + &presets::footer(&index, rows.len()) + "\n";
            assert_eq!(text, case["text"].as_str().expect("text"), "{name}");
            assert_eq!(index.status, IndexStatus::Ok);
            let first = index.locations[0].path.as_deref().expect("a folder");
            assert_eq!(Path::new(first), plugin_folder(&roots[0], &plugin));
        }
        let none = list(
            &roots,
            &record("Nobody", "00000000000000000000000000000000"),
            Path::new("/m"),
        );
        assert!(none.presets.is_empty());
        assert_eq!(none.locations.len(), roots.len());
    }

    // Every file of the table read as a load reads it: the good ones give the generator's
    // state (the file's own states, `Info` left out, the class's text as the plugin names it);
    // a wrong class, a short file, one cut after its header and a chunk past the end are
    // refused in the generator's words.
    #[test]
    fn a_load_reads_the_whole_file_and_refuses_a_broken_one() {
        for (file, case) in answers()["files"].as_object().expect("files") {
            let path = fixtures().join(file);
            let class = case["class"].as_str().expect("class");
            match (case["state"].as_str(), case["refused"].as_str()) {
                (Some(state), None) => {
                    let read = read_state(&path, class).expect(file);
                    assert_eq!(read.state, state, "{file}");
                    assert_eq!(read.bytes, case["bytes"].as_u64().expect("bytes") as usize);
                }
                (None, Some(refused)) => {
                    assert_eq!(read_state(&path, class), Err(refused.to_owned()), "{file}")
                }
                _ => panic!("{file}: a state or a refusal"),
            }
        }
        let gone = read_state(
            Path::new("/nowhere/Gone.vstpreset"),
            "446177736F6D65546573744761696E31",
        );
        assert!(gone.is_err_and(|why| why.starts_with("cannot read its preset file: ")));
    }

    // A file one byte over the cap is refused before it is parsed; at the cap it is read.
    #[test]
    fn a_file_over_64_mib_is_refused() {
        let dir = std::env::temp_dir().join(format!("dawsome-vst3-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("Big.vstpreset");
        let file = File::create(&path).expect("file");
        file.set_len(MAX_FILE + 1).expect("size");
        let refused = read_state(&path, "446177736F6D65546573744761696E31");
        assert_eq!(refused, Err("its preset file is over 64 MiB".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
