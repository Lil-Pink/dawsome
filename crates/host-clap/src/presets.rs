//! The preset scan's child half for CLAP files: [`list_presets`] loads one `.clap` file in this
//! process, starts each of its preset providers (CLAP's preset discovery), asks it for the
//! presets of each location it declares, walking the folders among them, and hands every preset
//! to the batcher; [`run_child`] prints that for the parent. The parent half (running the
//! child, keeping its batches, the index files) is `dawsome_host_common::presets`.

use std::ffi::{CStr, CString};
use std::path::Path;

use clack_extensions::preset_discovery::prelude::{
    FileType, Flags, IndexerImpl, Location, LocationInfo, MetadataReceiverImpl,
    PresetDiscoveryFactory, Provider, Soundpack, Timestamp, UniversalPluginId,
};
use clack_host::prelude::{HostError, HostInfo, PluginEntry};
use dawsome_host_common::presets::{self, Batcher, LocationKind, Preset, Summary, Walked};

/// The child's whole job: list `file`'s presets (only the preset files `only` names, when it
/// names any), printing them as it goes, then the result line. Returns the process exit code:
/// 0 whenever a result line was printed.
pub fn run_child(file: &Path, only: &[String]) -> i32 {
    presets::run_child_with(file, |file, batcher| list_presets(file, only, batcher))
}

/// Loads `file` in this process and hands every preset its providers list to `batcher`, in
/// the order the providers and their locations are declared, a folder's files in the order
/// [`presets::walk`] gives. With preset files in `only`, just those are asked for
/// ([`presets::pick`]) and the plugin's own presets are not. A file without a preset-discovery
/// factory lists none. `Err` when the file will not load.
pub fn list_presets(
    file: &Path,
    only: &[String],
    batcher: &mut Batcher,
) -> Result<Summary, String> {
    // SAFETY: loading a plugin file runs its code. That is what a preset scan is for, and it is
    // why the scan runs this in a child process that may crash.
    let entry = unsafe { PluginEntry::load(file) }.map_err(|error| error.to_string())?;
    let host = HostInfo::new("Dawsome", "Dawsome", "", env!("CARGO_PKG_VERSION"))
        .map_err(|error| error.to_string())?;
    let mut summary = Summary::default();
    let Some(factory) = entry.get_factory::<PresetDiscoveryFactory>() else {
        return Ok(summary);
    };
    let ids: Vec<CString> = factory
        .provider_descriptors()
        .filter_map(|descriptor| descriptor.id())
        .map(CString::from)
        .collect();
    for id in ids {
        let provider_id = id.to_string_lossy().into_owned();
        let mut provider = match Provider::instantiate(Declared::default(), &entry, &id, &host) {
            Ok(provider) => provider,
            Err(error) => {
                summary.note_error(None, format!("its preset provider {provider_id}: {error}"));
                continue;
            }
        };
        let declared = provider.indexer();
        let extensions = declared.extensions.clone();
        let locations = declared.locations.clone();
        summary.skipped += declared.skipped;
        for place in locations {
            let location = presets::Location {
                provider: provider_id.clone(),
                name: place.name,
                kind: if place.path.is_some() {
                    LocationKind::File
                } else {
                    LocationKind::Plugin
                },
                path: place.path,
                flags: place.flags,
                extensions: extensions.clone(),
                walk: None,
            };
            visit(&mut provider, &location, only, batcher, &mut summary);
            summary.locations.push(location);
        }
    }
    Ok(summary)
}

/// Asks the provider for the presets of one location: the plugin's own, or each preset file of
/// a file location (the file itself, or the matching files below a folder, or those of them
/// `only` names when it names any).
fn visit(
    provider: &mut Provider<Declared>,
    location: &presets::Location,
    only: &[String],
    batcher: &mut Batcher,
    summary: &mut Summary,
) {
    let Some(root) = &location.path else {
        if !only.is_empty() {
            return;
        }
        let mut receiver = Receiver::new(location, None, &location.name, batcher);
        provider.get_metadata(Location::Plugin, &mut receiver);
        if let Some(message) = receiver.finish() {
            summary.note_error(None, message);
        }
        return;
    };
    let walk = if only.is_empty() {
        presets::walk(Path::new(root), &location.extensions)
    } else {
        presets::pick(Path::new(root), &location.extensions, only)
    };
    summary.skipped += walk.skipped;
    for found in &walk.files {
        // The walk keeps only names that are UTF-8, below a root that is: no path here fails.
        let Some(path) = found.path.to_str() else {
            summary.skipped += 1;
            continue;
        };
        let Ok(c_path) = CString::new(path) else {
            summary.skipped += 1;
            continue;
        };
        let category = found.folder().unwrap_or(&location.name);
        let mut receiver = Receiver::new(location, Some(found), category, batcher);
        provider.get_metadata(Location::File { path: &c_path }, &mut receiver);
        if let Some(message) = receiver.finish() {
            summary.note_error(Some(path.to_owned()), message);
        }
    }
}

/// A location a provider declared, its strings copied out.
#[derive(Debug, Clone)]
struct Place {
    name: String,
    flags: u32,
    /// The file or folder; `None` for the plugin's own presets.
    path: Option<String>,
}

/// What a provider declares as it starts: its file types' extensions and its locations.
#[derive(Debug, Default)]
struct Declared {
    extensions: Vec<String>,
    locations: Vec<Place>,
    /// File locations whose paths are not UTF-8, left out.
    skipped: u64,
}

impl IndexerImpl for Declared {
    fn declare_filetype(&mut self, file_type: FileType) -> Result<(), HostError> {
        // No extension: every file is one of this type (CLAP's rule).
        self.extensions
            .push(file_type.file_extension.map_or_else(String::new, text));
        Ok(())
    }

    fn declare_location(&mut self, location: LocationInfo) -> Result<(), HostError> {
        let path = match location.location {
            Location::Plugin => None,
            Location::File { path } => match path.to_str() {
                Ok(path) => Some(path.to_owned()),
                Err(_) => {
                    self.skipped += 1;
                    return Ok(());
                }
            },
        };
        self.locations.push(Place {
            name: text(location.name),
            flags: location.flags.bits(),
            path,
        });
        Ok(())
    }

    fn declare_soundpack(&mut self, _soundpack: Soundpack) -> Result<(), HostError> {
        Ok(())
    }
}

/// Hears one `get_metadata` call: each `begin_preset` starts a preset, the calls after it
/// describe that one, and a preset goes to the batcher once the next begins or the call
/// returns ([`finish`](Self::finish)).
struct Receiver<'a> {
    location: &'a presets::Location,
    /// The preset file, for a file location.
    file: Option<String>,
    /// A preset's name when the provider gives none: the file's name without its extension.
    stem: String,
    category: String,
    open: Option<Preset>,
    /// The first error the provider reported.
    error: Option<String>,
    batcher: &'a mut Batcher,
}

impl<'a> Receiver<'a> {
    fn new(
        location: &'a presets::Location,
        found: Option<&Walked>,
        category: &str,
        batcher: &'a mut Batcher,
    ) -> Self {
        let file = found
            .and_then(|found| found.path.to_str())
            .map(str::to_owned);
        let stem = found
            .and_then(|found| found.path.file_stem())
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self {
            location,
            file,
            stem,
            category: category.to_owned(),
            open: None,
            error: None,
            batcher,
        }
    }

    /// Hands the open preset to the batcher.
    fn close(&mut self) {
        if let Some(preset) = self.open.take() {
            self.batcher.push(preset);
        }
    }

    /// The call returned: the last preset goes to the batcher; the first error, if any.
    fn finish(mut self) -> Option<String> {
        self.close();
        self.error
    }
}

impl MetadataReceiverImpl for Receiver<'_> {
    fn on_error(&mut self, error_code: i32, error_message: Option<&CStr>) {
        self.error.get_or_insert_with(|| {
            error_message.map_or_else(|| format!("error {error_code}"), text)
        });
    }

    fn begin_preset(
        &mut self,
        name: Option<&CStr>,
        load_key: Option<&CStr>,
    ) -> Result<(), HostError> {
        self.close();
        let name = name.map(text).filter(|name| !name.is_empty());
        self.open = Some(Preset {
            name: name.unwrap_or_else(|| self.stem.clone()),
            kind: self.location.kind,
            path: self.file.clone(),
            key: load_key.map(text),
            plugins: Vec::new(),
            category: self.category.clone(),
            creators: Vec::new(),
            features: Vec::new(),
            // CLAP's rule: a preset's flags are its location's until it sets its own.
            flags: self.location.flags,
        });
        Ok(())
    }

    fn add_plugin_id(&mut self, plugin_id: UniversalPluginId) {
        if let Some(preset) = &mut self.open {
            let id = format!("{}:{}", text(plugin_id.abi), text(plugin_id.id));
            preset.plugins.push(id);
        }
    }

    fn set_soundpack_id(&mut self, _soundpack_id: &CStr) {}

    fn set_flags(&mut self, flags: Flags) {
        if let Some(preset) = &mut self.open {
            preset.flags = flags.bits();
        }
    }

    fn add_creator(&mut self, creator: &CStr) {
        if let Some(preset) = &mut self.open {
            preset.creators.push(text(creator));
        }
    }

    fn set_description(&mut self, _description: &CStr) {}

    fn set_timestamps(
        &mut self,
        _creation_time: Option<Timestamp>,
        _modification_time: Option<Timestamp>,
    ) {
    }

    fn add_feature(&mut self, feature: &CStr) {
        if let Some(preset) = &mut self.open {
            preset.features.push(text(feature));
        }
    }

    fn add_extra_info(&mut self, _key: &CStr, _value: &CStr) {}
}

/// A CLAP string as text. CLAP's strings are UTF-8, but a plugin may hand Latin-1 (Surge XT
/// 1.3.4 names its factory patch `Leads/µcomputer.fxp` with the byte 0xB5): such a string is
/// read as Latin-1, each byte the character of its number, so the name keeps its letters rather
/// than a U+FFFD.
fn text(value: &CStr) -> String {
    match value.to_str() {
        Ok(text) => text.to_owned(),
        Err(_) => value
            .to_bytes()
            .iter()
            .map(|&byte| char::from(byte))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // By hand: 0xB5 is the micro sign in Latin-1 (U+00B5, UTF-8 C2 B5), the byte Surge XT's
    // "µcomputer" arrives with; UTF-8 text stays as it is, Latin-1's "é" (0xE9) too.
    #[test]
    fn a_name_that_is_not_utf8_is_read_as_latin1() {
        assert_eq!(text(c"\xB5computer"), "\u{b5}computer");
        assert_eq!(text(c"\xC2\xB5computer"), "\u{b5}computer");
        assert_eq!(text(c"caf\xE9"), "caf\u{e9}");
        assert_eq!(text(c""), "");
    }
}
