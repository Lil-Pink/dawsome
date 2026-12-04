//! The test plugins' preset provider (CLAP's preset discovery), the preset index's known-answer
//! oracle. tests/fixtures/gen_p47_expected.py states the same rules; which presets a file
//! offers comes from its name, as its plugins do:
//!
//! - [`PRESETS_FILE`]: the sine and the gain. Provider [`PROVIDER_ID`] declares the file type
//!   "Dawsome test preset" (`otp`) and two locations, both factory content, in this order: the
//!   folder `dawsome_test_presets` beside the plugin file ("Dawsome Test Presets"), then the
//!   plugin's own presets ("Built-in", [`BUILT_INS`]).
//! - [`MANY_PRESETS_FILE`]: the sine, with 20,001 built-in presets, "Preset 00001" to
//!   "Preset 20001" (load keys "00001" to "20001"): one past the host's cap.
//! - [`STUCK_PRESETS_FILE`]: the sine, with built-ins "Stuck 01" to "Stuck 60", after which the
//!   call never returns: a provider that hangs.
//! - [`FLAKY_PRESETS_FILE`]: what [`PRESETS_FILE`] offers, but its provider refuses
//!   [`FLAKY_FILE`] ("busy", error 0) unless it is the first preset file that provider is asked
//!   for: a provider whose refusals depend on what it read before, as Surge XT 1.3.4's do.
//!
//! Loading (CLAP's preset-load, on the sine and the gain of every file): a preset file loads
//! the gain it holds; a built-in its gain in [`BUILT_INS`]. Each is applied at once and reported
//! with `loaded`, but [`LATER_KEY`], which the processor applies at its next block and reports
//! from `on_main_thread` after asking for the callback, [`UNHEARD_KEY`] (gain
//! [`UNHEARD_GAIN`], not listed), applied at once and never reported, and [`WARNED_KEY`] (gain
//! [`WARNED_GAIN`], not listed), applied at once with `on_error` ([`WARNED_MESSAGE`]) and the
//! load returning true, as a plugin that loads a preset but misses part of it. A file that cannot be read
//! or is not a preset, or a key not listed, reports `on_error` and the load returns false.
//!
//! A preset file is exactly 12 bytes, `OTP1` and a gain as a little-endian f64 in 0..=1;
//! anything else is reported as "not a test preset" (error 0) and lists nothing. A file is
//! listed with no name and no load key, as CLAP allows for a file holding one preset, so the
//! host names it; it is for the gain when its folder is `Gain`, else for the sine. Every preset
//! has the creator "Dawsome" and the feature "test".

use std::ffi::{CStr, CString};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use clack_extensions::preset_discovery::prelude::{
    FileType, Flags, Indexer, IndexerInfo, Location, LocationInfo, MetadataReceiver,
    PresetDiscoveryFactoryImpl, ProviderDescriptor, ProviderImpl, ProviderInstance,
    UniversalPluginId,
};
use clack_plugin::prelude::PluginError;

use crate::{GAIN_ID, SINE_ID};

/// The file offering the sine and the gain with a folder of preset files and built-ins.
pub const PRESETS_FILE: &str = "dawsome_test_presets.clap";
/// The file offering the sine with one preset more than the host keeps.
pub const MANY_PRESETS_FILE: &str = "dawsome_test_many_presets.clap";
/// The file offering the sine with a provider that hangs.
pub const STUCK_PRESETS_FILE: &str = "dawsome_test_stuck_presets.clap";
/// The file offering what [`PRESETS_FILE`] does with a provider that refuses [`FLAKY_FILE`]
/// after another file.
pub const FLAKY_PRESETS_FILE: &str = "dawsome_test_flaky_presets.clap";
/// The preset file the flaky provider refuses unless asked for it first.
const FLAKY_FILE: &str = "Leads/Bright.otp";

/// The built-in applied on the audio thread and reported after it.
pub const LATER_KEY: &CStr = c"later";
/// A key loaded at once and never reported; no preset lists it.
pub const UNHEARD_KEY: &CStr = c"unheard";
pub const UNHEARD_GAIN: f64 = 0.0625;
/// A key loaded at once, with a problem reported through `on_error`; no preset lists it.
pub const WARNED_KEY: &CStr = c"warned";
pub const WARNED_GAIN: f64 = 0.875;
pub const WARNED_MESSAGE: &CStr = c"some samples are missing";

/// The provider's id, in every file that has one.
pub const PROVIDER_ID: &str = "org.dawsome.test.presets";

/// The preset folder's name, beside the plugin file.
pub const PRESETS_FOLDER: &str = "dawsome_test_presets";

const SINE: &CStr = c"org.dawsome.test.sine";
const GAIN: &CStr = c"org.dawsome.test.gain";

/// The presets file's built-ins, in the order listed: (load key, name, the plugins it is for,
/// the gain it loads). One for no plugin, so for every plugin of the file.
pub const BUILT_INS: [(&CStr, &CStr, &[&CStr], f64); 5] = [
    (c"init", c"Init", &[SINE, GAIN], 1.0),
    (c"half", c"Half", &[SINE], 0.5),
    (c"silent", c"Silent", &[SINE], 0.0),
    (LATER_KEY, c"Later", &[SINE], 0.3125),
    (c"shared", c"Shared", &[], 0.75),
];

/// The built-in whose flags the provider sets itself (factory content and a favourite); the
/// others keep their location's.
const FAVOURITE_KEY: &CStr = c"silent";

/// Presets in [`MANY_PRESETS_FILE`], and before the hang in [`STUCK_PRESETS_FILE`].
const MANY: u32 = 20_001;
const BEFORE_HANG: u32 = 60;

/// What a file's provider lists.
#[derive(Debug)]
pub enum Offered {
    /// The folder (beside the plugin file) and the built-ins; `flaky` for the flaky file's.
    Folder {
        folder: CString,
        flaky: bool,
    },
    Many,
    Stuck,
}

impl Offered {
    /// What the file at `path` offers, by its name; `None` for a file without presets.
    pub fn for_file(path: &Path) -> Option<Self> {
        match path.file_name()?.to_str()? {
            name @ (PRESETS_FILE | FLAKY_PRESETS_FILE) => {
                let folder = path.parent()?.join(PRESETS_FOLDER);
                Some(Self::Folder {
                    folder: CString::new(folder.to_str()?).ok()?,
                    flaky: name == FLAKY_PRESETS_FILE,
                })
            }
            MANY_PRESETS_FILE => Some(Self::Many),
            STUCK_PRESETS_FILE => Some(Self::Stuck),
            _ => None,
        }
    }
}

/// The preset-discovery factory: one provider.
pub struct TestPresetFactory {
    descriptor: ProviderDescriptor,
    offered: Offered,
}

impl TestPresetFactory {
    pub fn new(offered: Offered) -> Self {
        Self {
            descriptor: ProviderDescriptor::new(PROVIDER_ID, "Dawsome Test Presets")
                .with_vendor("Dawsome"),
            offered,
        }
    }
}

impl PresetDiscoveryFactoryImpl for TestPresetFactory {
    fn provider_count(&self) -> u32 {
        1
    }

    fn provider_descriptor(&self, index: u32) -> Option<&ProviderDescriptor> {
        (index == 0).then_some(&self.descriptor)
    }

    fn create_provider<'a>(
        &'a self,
        host_info: IndexerInfo<'a>,
        provider_id: &CStr,
    ) -> Option<ProviderInstance<'a>> {
        if self.descriptor.id() != Some(provider_id) {
            return None;
        }
        let offered = &self.offered;
        Some(ProviderInstance::new(
            host_info,
            &self.descriptor,
            move |mut indexer| {
                declare(&mut indexer, offered)?;
                Ok(TestProvider { offered, asked: 0 })
            },
        ))
    }
}

/// Declares the file type and the locations, as the provider starts.
fn declare(indexer: &mut Indexer, offered: &Offered) -> Result<(), PluginError> {
    if let Offered::Folder { folder, .. } = offered {
        indexer.declare_filetype(FileType {
            name: c"Dawsome test preset",
            description: None,
            file_extension: Some(c"otp"),
        })?;
        indexer.declare_location(LocationInfo {
            name: c"Dawsome Test Presets",
            flags: Flags::IS_FACTORY_CONTENT,
            location: Location::File { path: folder },
        })?;
    }
    indexer.declare_location(LocationInfo {
        name: c"Built-in",
        flags: Flags::IS_FACTORY_CONTENT,
        location: Location::Plugin,
    })?;
    Ok(())
}

struct TestProvider<'a> {
    offered: &'a Offered,
    /// The preset files asked for so far.
    asked: u32,
}

impl<'a> ProviderImpl<'a> for TestProvider<'a> {
    fn get_metadata(
        &mut self,
        location: Location,
        receiver: &mut MetadataReceiver,
    ) -> Result<(), PluginError> {
        match (self.offered, location) {
            (offered, Location::File { path }) => {
                self.asked += 1;
                let flaky = matches!(offered, Offered::Folder { flaky: true, .. });
                let refused = path
                    .to_str()
                    .is_ok_and(|path| Path::new(path).ends_with(FLAKY_FILE));
                if flaky && refused && self.asked > 1 {
                    receiver.on_error(0, Some(c"busy"));
                    return Ok(());
                }
                list_file(path, receiver)
            }
            (Offered::Folder { .. }, Location::Plugin) => {
                for (key, name, plugins, _) in BUILT_INS {
                    let preset = begin(receiver, name, key)?;
                    for &plugin in plugins {
                        preset.add_plugin_id(UniversalPluginId::clap(plugin));
                    }
                    if key == FAVOURITE_KEY {
                        preset.set_flags(Flags::IS_FACTORY_CONTENT | Flags::IS_FAVORITE);
                    }
                }
                Ok(())
            }
            (Offered::Many, Location::Plugin) => numbered(receiver, "Preset", 5, MANY),
            (Offered::Stuck, Location::Plugin) => {
                numbered(receiver, "Stuck", 2, BEFORE_HANG)?;
                loop {
                    thread::sleep(Duration::from_secs(3600));
                }
            }
        }
    }
}

/// Begins a preset with the creator and the feature every test preset has.
fn begin<'r, 'a>(
    receiver: &'r mut MetadataReceiver<'a>,
    name: &CStr,
    key: &CStr,
) -> Result<&'r mut MetadataReceiver<'a>, PluginError> {
    let preset = receiver.begin_preset(Some(name), Some(key))?;
    preset.add_creator(c"Dawsome").add_feature(c"test");
    Ok(preset)
}

/// Built-ins `"<word> <n>"` for n in 1..=count, n written with `digits` digits, and that as
/// the load key; each for the sine.
fn numbered(
    receiver: &mut MetadataReceiver,
    word: &str,
    digits: usize,
    count: u32,
) -> Result<(), PluginError> {
    for n in 1..=count {
        let number = format!("{n:0digits$}");
        let (Ok(name), Ok(key)) = (
            CString::new(format!("{word} {number}")),
            CString::new(number),
        ) else {
            continue;
        };
        begin(receiver, &name, &key)?.add_plugin_id(UniversalPluginId::clap(SINE));
    }
    Ok(())
}

/// Lists the preset file at `path`, or reports why it holds none.
fn list_file(path: &CStr, receiver: &mut MetadataReceiver) -> Result<(), PluginError> {
    let Ok(path) = path.to_str().map(Path::new) else {
        receiver.on_error(0, Some(c"not a test preset"));
        return Ok(());
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let name = path.file_name().map(|name| name.to_string_lossy());
            let message = CString::new(format!("cannot read {}", name.unwrap_or_default()))
                .unwrap_or_default();
            receiver.on_error(error.raw_os_error().unwrap_or(0), Some(&message));
            return Ok(());
        }
    };
    if gain_of(&bytes).is_none() {
        receiver.on_error(0, Some(c"not a test preset"));
        return Ok(());
    }
    let in_gain = path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|folder| folder == "Gain");
    let plugin = if in_gain { GAIN } else { SINE };
    let preset = receiver.begin_preset(None, None)?;
    preset
        .add_plugin_id(UniversalPluginId::clap(plugin))
        .add_creator(c"Dawsome")
        .add_feature(c"test");
    Ok(())
}

/// When a preset load takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// On the main thread, during the call; `reported` when `loaded` is sent.
    Now { reported: bool },
    /// At the processor's next block, `loaded` sent from `on_main_thread` after it.
    Later,
    /// On the main thread, during the call, with [`WARNED_MESSAGE`] sent through `on_error`
    /// and the call returning true.
    Warned,
}

/// The gain the preset at `location` with `key` loads and when, or why it cannot load: an OS
/// error code (0 for none) and a message.
pub fn preset_gain(
    location: Location,
    key: Option<&CStr>,
) -> Result<(f64, Applied), (i32, CString)> {
    let now = Applied::Now { reported: true };
    match location {
        Location::Plugin => {
            if key == Some(UNHEARD_KEY) {
                return Ok((UNHEARD_GAIN, Applied::Now { reported: false }));
            }
            if key == Some(WARNED_KEY) {
                return Ok((WARNED_GAIN, Applied::Warned));
            }
            let (_, _, _, gain) = BUILT_INS
                .into_iter()
                .find(|(built_in, ..)| Some(*built_in) == key)
                .ok_or((0, c"no such preset".to_owned()))?;
            Ok((
                gain,
                if key == Some(LATER_KEY) {
                    Applied::Later
                } else {
                    now
                },
            ))
        }
        Location::File { path } => {
            let path = Path::new(
                path.to_str()
                    .map_err(|_| (0, c"not a test preset".to_owned()))?,
            );
            let bytes = fs::read(path).map_err(|error| {
                let name = path.file_stem().map(|name| name.to_string_lossy());
                let message = CString::new(format!("cannot read {}", name.unwrap_or_default()));
                (
                    error.raw_os_error().unwrap_or(0),
                    message.unwrap_or_default(),
                )
            })?;
            let gain = gain_of(&bytes).ok_or((0, c"not a test preset".to_owned()))?;
            Ok((gain, now))
        }
    }
}

/// The gain a preset file holds: `OTP1` and a little-endian f64 in 0..=1, 12 bytes in all.
pub fn gain_of(bytes: &[u8]) -> Option<f64> {
    let gain = bytes
        .strip_prefix(b"OTP1")?
        .try_into()
        .ok()
        .map(f64::from_le_bytes)?;
    (0.0..=1.0).contains(&gain).then_some(gain)
}

/// Whether two byte strings are equal, at compile time.
const fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    true
}

// The ids above are the plugins' own, as C strings.
const _: () =
    assert!(same(SINE.to_bytes(), SINE_ID.as_bytes()) && same(GAIN.to_bytes(), GAIN_ID.as_bytes()));
