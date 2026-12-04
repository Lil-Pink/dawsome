//! The genre's sounds: for each Jam genre, the shipped instrument sets that play its drums, bass,
//! chords and melody, and the keys each drum voice plays on a shipped drum set. Data only, read
//! from `jam_sounds.json` (the one place they are chosen); the Jam (`app/jam.rs`) finds the sets
//! among the shipped ones the Library lists, by folder name, as [`crate::sets`]' kit tables do.
//!
//! Why the app's and not the engine's: the engine knows no files, and these are set folders.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use dawsome_engine::jam::{DrumMap, Genre};
use serde::Deserialize;

use crate::ui::jam::RoleName;
use crate::ui::library::InstrumentSet;

const FILE: &str = include_str!("jam_sounds.json");

/// A genre's band: the set folder for each part, and its drum maps by drum set folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Band {
    pub drums: String,
    pub bass: String,
    pub chords: String,
    pub melody: String,
    pub drum_maps: BTreeMap<String, DrumMap>,
}

impl Band {
    /// The set folder that plays `part`.
    pub fn set(&self, part: RoleName) -> &str {
        match part {
            RoleName::Drums => &self.drums,
            RoleName::Bass => &self.bass,
            RoleName::Chords => &self.chords,
            RoleName::Melody => &self.melody,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    #[serde(rename = "_note")]
    _note: String,
    genres: BTreeMap<String, BandFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BandFile {
    drums: String,
    bass: String,
    chords: String,
    melody: String,
    drum_maps: BTreeMap<String, MapFile>,
    #[serde(rename = "_why")]
    _why: BTreeMap<String, String>,
}

/// A drum map as the file writes it: every voice named, `null` for none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFile {
    kick: Option<u8>,
    snare: Option<u8>,
    clap: Option<u8>,
    closed_hat: Option<u8>,
    open_hat: Option<u8>,
    perc: Option<u8>,
}

impl From<MapFile> for DrumMap {
    fn from(map: MapFile) -> Self {
        DrumMap {
            kick: map.kick,
            snare: map.snare,
            clap: map.clap,
            closed_hat: map.closed_hat,
            open_hat: map.open_hat,
            perc: map.perc,
        }
    }
}

/// The bands of `text`, by genre id; why it cannot be read, else.
fn parse(text: &str) -> Result<BTreeMap<String, Band>, String> {
    let table: TableFile = serde_json::from_str(text).map_err(|error| error.to_string())?;
    Ok(table
        .genres
        .into_iter()
        .map(|(genre, band)| {
            let drum_maps = band
                .drum_maps
                .into_iter()
                .map(|(set, map)| (set, map.into()))
                .collect();
            let band = Band {
                drums: band.drums,
                bass: band.bass,
                chords: band.chords,
                melody: band.melody,
                drum_maps,
            };
            (genre, band)
        })
        .collect())
}

/// Every genre's band, read once from the built-in file (its tests hold it readable).
fn bands() -> &'static BTreeMap<String, Band> {
    static BANDS: OnceLock<BTreeMap<String, Band>> = OnceLock::new();
    BANDS.get_or_init(|| parse(FILE).unwrap_or_else(|error| panic!("jam_sounds.json: {error}")))
}

/// `genre`'s band; none for a genre the table leaves out.
pub fn band(genre: Genre) -> Option<&'static Band> {
    bands().get(genre.id())
}

/// The keys `genre` plays drums on with the set `sfz`, when the table maps that set's folder
/// for it; none, and the kit's map ([`crate::sets::drum_map`]) stands.
pub fn drum_map(genre: Genre, sfz: &Path) -> Option<DrumMap> {
    let folder = folder_of(sfz)?;
    band(genre)?.drum_maps.get(folder).copied()
}

/// The shipped set in the folder `folder`, among `shipped`.
pub fn find<'a>(shipped: &'a [InstrumentSet], folder: &str) -> Option<&'a InstrumentSet> {
    shipped
        .iter()
        .find(|set| folder_of(&set.sfz) == Some(folder))
}

/// Whether every set the table names is among `shipped`, so any genre's band can be put in.
pub fn available(shipped: &[InstrumentSet]) -> bool {
    bands().values().all(|band| {
        RoleName::ALL
            .iter()
            .all(|&part| find(shipped, band.set(part)).is_some())
    })
}

/// The folder a set's main file lies in, by name.
fn folder_of(sfz: &Path) -> Option<&str> {
    sfz.parent()?.file_name()?.to_str()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use dawsome_engine::jam::Voice;

    use super::*;
    use crate::sets::{kind_of_set, zones};
    use crate::test_plugins::{fetched, skipped};
    use crate::ui::library::Kind;

    const DRUM_SETS: [&str; 2] = ["drums-acoustic", "drums-electronic"];

    /// Every set folder the table names.
    fn named() -> BTreeSet<&'static str> {
        bands()
            .values()
            .flat_map(|band| {
                RoleName::ALL
                    .iter()
                    .map(|&part| band.set(part))
                    .chain(band.drum_maps.keys().map(String::as_str))
            })
            .collect()
    }

    // The built-in table reads; every genre has a band of four parts and no other genre is
    // listed; each genre's own drum set is a drum set it maps, and every map is of a drum set;
    // a voice the genre plays (any variant with hits) has a key in its own set's map.
    #[test]
    fn every_genre_has_a_band_of_four_and_its_own_drums_mapped() {
        let bands = parse(FILE).expect("jam_sounds.json reads");
        let ids: BTreeSet<&str> = Genre::ALL.iter().map(|genre| genre.id()).collect();
        assert_eq!(
            bands.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            ids
        );
        for genre in Genre::ALL {
            let band = band(genre).expect("a band");
            for part in RoleName::ALL {
                assert!(!band.set(part).is_empty(), "{genre:?} {part}");
            }
            assert!(DRUM_SETS.contains(&band.drums.as_str()), "{genre:?}");
            let own = band.drum_maps.get(&band.drums).expect("its own set mapped");
            for set in band.drum_maps.keys() {
                assert!(DRUM_SETS.contains(&set.as_str()), "{genre:?} maps {set}");
            }
            let table = genre.table();
            let plays = |voice: Voice| {
                let variants = match voice {
                    Voice::Kick => &table.kick,
                    Voice::Snare => &table.snare,
                    Voice::Clap => &table.clap,
                    Voice::ClosedHat => &table.closed_hat,
                    Voice::OpenHat => &table.open_hat,
                    Voice::Perc => &table.perc,
                };
                variants.iter().any(|variant| !variant.parts.is_empty())
            };
            for voice in Voice::ALL {
                if plays(voice) {
                    assert!(
                        own.key(voice).is_some(),
                        "{genre:?} plays {voice:?} unmapped"
                    );
                }
            }
        }
    }

    // A file with a misspelt part, a voice of no drum map or a key past 127 is refused.
    #[test]
    fn a_misspelt_table_is_refused() {
        let good = r#"{"_note": "", "genres": {"lofi": {"drums": "d", "bass": "b",
            "chords": "c", "melody": "m", "drum_maps": {"d": {"kick": 36, "snare": null,
            "clap": null, "closed_hat": null, "open_hat": null, "perc": null}}, "_why": {}}}}"#;
        assert!(parse(good).is_ok());
        for (from, to) in [
            ("\"melody\"", "\"melodie\""),
            ("\"perc\"", "\"cowbell\""),
            ("36", "300"),
        ] {
            assert!(parse(&good.replacen(from, to, 1)).is_err(), "{to}");
        }
    }

    // Every set the table names ships: the electronic sets in assets/instruments, the others in
    // the fetched kit, each listed in the kit's MANIFEST.json; a drums choice is a drum set and a
    // bass choice a bass by the Library's kinds; every key of every drum map is a zone of its
    // set. Skipped, with its line, while the kit is not fetched.
    #[test]
    fn every_set_named_ships_and_every_drum_key_is_a_zone() {
        let Some(kit) = fetched("kit", "MANIFEST.json") else {
            skipped(
                "every_set_named_ships_and_every_drum_key_is_a_zone",
                "kit",
                "the instrument sets are not fetched (scripts/fetch-kit.sh)",
            );
            return;
        };
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(kit.join("MANIFEST.json")).expect("the manifest"),
        )
        .expect("the manifest reads");
        let listed: BTreeSet<&str> = manifest["files"]
            .as_array()
            .expect("its files")
            .iter()
            .filter_map(|file| file["path"].as_str())
            .collect();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/instruments");
        let sfz_of = |folder: &str| -> PathBuf {
            let own = assets.join(folder).join(format!("{folder}.sfz"));
            if own.is_file() {
                return own;
            }
            let path = format!("sets/{folder}/{folder}.sfz");
            assert!(listed.contains(path.as_str()), "{path} is not in the kit");
            kit.join(path)
        };
        for folder in named() {
            let sfz = sfz_of(folder);
            assert!(
                !zones(&sfz, &[]).is_empty(),
                "{} has no zones",
                sfz.display()
            );
        }
        for genre in Genre::ALL {
            let band = band(genre).expect("a band");
            assert_eq!(
                kind_of_set(&sfz_of(&band.drums)),
                Some(Kind::Drums),
                "{genre:?}"
            );
            assert_eq!(
                kind_of_set(&sfz_of(&band.bass)),
                Some(Kind::Bass),
                "{genre:?}"
            );
            for (set, map) in &band.drum_maps {
                let keys: BTreeSet<u8> = zones(&sfz_of(set), &[])
                    .iter()
                    .flat_map(|zone| zone.keys.0..=zone.keys.1)
                    .collect();
                for voice in Voice::ALL {
                    if let Some(key) = map.key(voice) {
                        assert!(keys.contains(&key), "{genre:?} {set} {voice:?} {key}");
                    }
                }
            }
        }
    }

    // The map for a set goes by its folder's name; a set the genre does not map, none.
    #[test]
    fn a_genres_drum_map_goes_by_the_sets_folder() {
        let electronic = Path::new("any/drums-electronic/drums-electronic.sfz");
        assert_eq!(
            drum_map(Genre::Trap, electronic).and_then(|map| map.kick),
            Some(24)
        );
        assert_eq!(drum_map(Genre::LoFi, electronic), None);
        assert_eq!(drum_map(Genre::Trap, Path::new("mine/kit.sfz")), None);
    }
}
