//! The piano roll's note helpers in the engine (Chord, Arpeggiate, Strum, the scale step):
//! every case of tests/fixtures/gen_p46_expected.py through `notes::chord`, `notes::arpeggiate`,
//! `notes::strum` or `notes::scale_step` gives the counts it states and, as one `ReplaceNotes`,
//! the document after byte for byte, the inverse it states, one undo back to the bytes before
//! and a redo to the ones after; no edit where the generator says none. The table of every
//! in-key stack on every degree of every scale the roll offers, a 4-note chord's inversions, the
//! folds past 127, each rate's step length at four gates, SplitMix64's first outputs, both caps,
//! Strum's offsets, the scale step's table and its refusals likewise. With nothing selected the
//! notes acted on are the channel's that start inside the pattern, as the roll holds them.
//! Expected values come from the generator. Then the invariant every helper keeps (notes.rs's
//! module doc) on seeded cases around the pattern's end, with Chord never losing an acted root
//! and Strum keeping each chord's order, stored and as swing plays it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use dawsome_engine::edit::{self, Edit, History};
use dawsome_engine::notes::{
    self, ArpPattern, ArpRate, Arpeggio, Chord, ChordKind, Helped, KeyScale, Refused, Shape, Stack,
    Strum, StrumDirection, HELPER_CAP,
};
use dawsome_engine::project::{ChannelId, Note, PatternId, Project};
use dawsome_engine::time::Ticks;
use serde_json::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p46_expected.json"))
        .expect("p46_expected.json (run gen_p46_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

fn saved(project: &Project) -> String {
    project.to_json().expect("writes")
}

fn number(value: &Value) -> u64 {
    value
        .as_u64()
        .unwrap_or_else(|| panic!("a number: {value}"))
}

/// A form as the generator writes it.
fn chord_of(form: &Value) -> Chord {
    let name = form["name"].as_str().expect("name");
    let kind = match form["kind"].as_str().expect("kind") {
        "in_key" => ChordKind::InKey(
            *Stack::ALL
                .iter()
                .find(|stack| stack.name().to_lowercase() == name)
                .unwrap_or_else(|| panic!("no stack {name}")),
        ),
        "shape" => ChordKind::Shape(
            *Shape::ALL
                .iter()
                .find(|shape| shape.name().to_lowercase() == name)
                .unwrap_or_else(|| panic!("no shape {name}")),
        ),
        other => panic!("no kind {other}"),
    };
    Chord {
        kind,
        inversion: u8::try_from(number(&form["inversion"])).expect("fits"),
        open: form["open"].as_bool().expect("open"),
    }
}

/// A scale as the generator writes it; its steps leaked to the `'static` the roll's tables are.
fn scale_of(value: &Value) -> Option<KeyScale> {
    let steps: Vec<u8> = value["steps"]
        .as_array()?
        .iter()
        .map(|step| u8::try_from(number(step)).expect("fits"))
        .collect();
    Some(KeyScale {
        root: u8::try_from(number(&value["root"])).expect("fits"),
        steps: Box::leak(steps.into_boxed_slice()),
    })
}

fn notes_of(value: &Value) -> Vec<Note> {
    serde_json::from_value(value.clone()).expect("notes")
}

fn keys_of(value: &Value) -> Option<Vec<u8>> {
    value.as_array().map(|keys| {
        keys.iter()
            .map(|key| u8::try_from(number(key)).expect("fits"))
            .collect()
    })
}

/// The notes `selection` names (the generator's [channel, tick, key] lists), or with none every
/// note of `channel` that starts inside `pattern` (the roll's rule for the helpers).
fn acted(
    project: &Project,
    pattern: PatternId,
    channel: ChannelId,
    selection: &Value,
) -> Vec<Note> {
    let notes = &project.patterns[&pattern].notes;
    match selection.as_array() {
        None => {
            let end = project
                .pattern_signature(pattern)
                .bars_to_ticks(project.patterns[&pattern].length_bars, project.ppq);
            notes
                .iter()
                .filter(|note| note.channel == channel && note.start < end)
                .cloned()
                .collect()
        }
        Some(picked) => notes
            .iter()
            .filter(|note| {
                picked.iter().any(|key| {
                    (number(&key[0]), number(&key[1]), number(&key[2]))
                        == (
                            u64::from(note.channel.0),
                            note.start.0 as u64,
                            u64::from(note.key),
                        )
                })
            })
            .cloned()
            .collect(),
    }
}

/// The pattern's end in ticks: its bars times its bar.
fn end_of(project: &Project, pattern: PatternId) -> Ticks {
    project
        .pattern_signature(pattern)
        .bars_to_ticks(project.patterns[&pattern].length_bars, project.ppq)
}

/// Every case of `list` (at least `least` of them): `help` run on (the channel's notes, the
/// notes acted on, the case, the pattern's end, the pattern's swing) gives the counts, the
/// edit's document after and inverse, undo and redo by the bytes.
fn check_cases(
    list: &str,
    least: usize,
    help: impl Fn(&[Note], &[Note], &Value, Ticks, u16) -> Result<Helped, Refused>,
) {
    let cases = expected()[list].clone();
    let cases = cases.as_object().expect("cases");
    assert!(cases.len() >= least, "{list}: {}", cases.len());
    for (name, case) in cases {
        if case
            .get("refused")
            .is_some_and(|refused| !refused.is_null())
        {
            continue;
        }
        let before = case["before"].as_str().expect("before");
        let mut project = Project::load_json(before).expect("loads");
        assert_eq!(saved(&project), before, "{name}: the file as written");
        let pattern = PatternId(1);
        let channel = ChannelId(1);
        let mine: Vec<Note> = project.patterns[&pattern]
            .notes
            .iter()
            .filter(|note| note.channel == channel)
            .cloned()
            .collect();
        let acted = acted(&project, pattern, channel, &case["selection"]);
        let (end, swing) = (
            end_of(&project, pattern),
            project.patterns[&pattern].swing_tenths,
        );
        let helped = help(&mine, &acted, case, end, swing)
            .unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
        assert_eq!(helped.left as u64, number(&case["left"]), "{name}: left");
        // Strum's and the scale step's cases count the acted notes merged on one tick and key.
        if let Some(merged) = case.get("merged") {
            assert_eq!(helped.merged as u64, number(merged), "{name}: merged");
        }
        // Chord's cases count the starts left because a chord note would land on a hidden note.
        if let Some(blocked) = case.get("blocked") {
            assert_eq!(helped.blocked as u64, number(blocked), "{name}: blocked");
        }
        // Arpeggiate's cases count the chords too short for the rate; every other helper
        // leaves that count at 0.
        let short = if list == "arpeggios" {
            number(&case["short"])
        } else {
            0
        };
        assert_eq!(helped.short as u64, short, "{name}: short");
        if !case["chords"].is_null() {
            assert_eq!(
                helped.chords as u64,
                number(&case["chords"]),
                "{name}: chords"
            );
        }
        assert_eq!(
            helped.add.len() as u64,
            number(&case["added"]),
            "{name}: added"
        );
        if case["after"].is_null() {
            let key = |note: &Note| (note.start, note.channel, note.key, note.length);
            let (mut remove, mut add) = (helped.remove.clone(), helped.add.clone());
            remove.sort_by_key(key);
            add.sort_by_key(key);
            assert_eq!(remove, add, "{name}: no edit");
            continue;
        }
        let edit = Edit::ReplaceNotes {
            pattern,
            remove: helped.remove,
            add: helped.add,
        };
        let inverse = edit::apply(&mut project, edit.clone())
            .unwrap_or_else(|error| panic!("{name}: {error}"))
            .inverse;
        let stated = Edit::ReplaceNotes {
            pattern,
            remove: notes_of(&case["inverse"]["remove"]),
            add: notes_of(&case["inverse"]["add"]),
        };
        assert_eq!(inverse, stated, "{name}: the inverse");
        let after = case["after"].as_str().expect("after");
        assert_eq!(saved(&project), after, "{name}: the document after");
        let mut history = History::new();
        history.record(inverse);
        history.undo(&mut project).expect("undoes");
        assert_eq!(saved(&project), before, "{name}: undone");
        history.redo(&mut project).expect("redoes");
        assert_eq!(saved(&project), after, "{name}: redone");
    }
}

// Every Chord case: the counts, the edit's document after and inverse, undo and redo by the
// bytes.
#[test]
fn p46_chord_cases_give_the_documents_the_generator_states() {
    check_cases("cases", 20, |mine, acted, case, end, _| {
        notes::chord(
            mine,
            acted,
            ChannelId(1),
            chord_of(&case["form"]),
            scale_of(&case["scale"]),
            end,
        )
    });
}

/// An arpeggio as the generator writes it.
fn arpeggio_of(form: &Value) -> Arpeggio {
    let pattern = form["pattern"].as_str().expect("pattern");
    let rate = form["rate"].as_str().expect("rate");
    Arpeggio {
        pattern: *ArpPattern::ALL
            .iter()
            .find(|each| each.name().to_lowercase() == pattern)
            .unwrap_or_else(|| panic!("no pattern {pattern}")),
        rate: *ArpRate::ALL
            .iter()
            .find(|each| each.name() == rate)
            .unwrap_or_else(|| panic!("no rate {rate}")),
        gate: u8::try_from(number(&form["gate"])).expect("fits"),
        octaves: u8::try_from(number(&form["octaves"])).expect("fits"),
        seed: u32::try_from(number(&form["seed"])).expect("fits"),
    }
}

// Every Arpeggiate case (A1-A10 of the design, the ladder at the top of the range and wider
// than an octave, two keys up and down, the Chord pattern, the velocities, overlapping chords,
// step hits, a lone note, a landing, notes past the end, a hidden note on a step, a chord
// across the end, a selected chord past it, Random with two seeds and over two chords of one
// size, and the messy ones): the counts, the document after and inverse, undo and redo by the
// bytes.
#[test]
fn p46_arpeggio_cases_give_the_documents_the_generator_states() {
    check_cases("arpeggios", 20, |mine, acted, case, end, _| {
        notes::arpeggiate(
            mine,
            acted,
            ChannelId(1),
            arpeggio_of(&case["form"]),
            96,
            end,
        )
    });
}

/// A strum as the generator writes it.
fn strum_of(form: &Value) -> Strum {
    let direction = match form["direction"].as_str().expect("direction") {
        "low-to-high" => StrumDirection::LowToHigh,
        "high-to-low" => StrumDirection::HighToLow,
        "alternate" => StrumDirection::Alternate,
        other => panic!("no direction {other}"),
    };
    Strum {
        direction,
        delay: u8::try_from(number(&form["delay"])).expect("fits"),
        curve: i8::try_from(form["curve"].as_i64().expect("curve")).expect("fits"),
        keep_ends: form["keep_ends"].as_bool().expect("keep_ends"),
    }
}

// Every Strum case (S1-S8 of the design, S7 now clamped at the end, not growing; every curve
// sign; 2 and 12 notes; Alternate over two and three chords; swing at 750 and 667 and the
// tick stepped off a swung 16th, on and back at its limit; offsets past a short note with Keep
// ends, the notes before it held back to its start so none plays ahead (0.1.9); step hits and lone notes; a landing; notes past the end; a selected chord past it; the
// messy ones; the window's shot): the counts, the document after and inverse, undo and redo.
#[test]
fn p46_strum_cases_give_the_documents_the_generator_states() {
    check_cases("strums", 20, |mine, acted, case, end, swing| {
        notes::strum(
            mine,
            acted,
            ChannelId(1),
            strum_of(&case["form"]),
            96,
            swing,
            end,
        )
    });
}

// Strum's offsets for a few chords, delays and curves (the design's S3 among them).
#[test]
fn p46_strum_offsets_are_the_generators() {
    for row in expected()["strum_offsets"]
        .as_array()
        .expect("strum_offsets")
    {
        let m = number(&row["m"]) as usize;
        let delay = u8::try_from(number(&row["delay"])).expect("fits");
        let curve = i8::try_from(row["curve"].as_i64().expect("curve")).expect("fits");
        let got: Vec<i64> = (0..m)
            .map(|j| notes::strum_offset(j, m, delay, curve))
            .collect();
        let want: Vec<i64> = row["offsets"]
            .as_array()
            .expect("offsets")
            .iter()
            .map(|x| x.as_i64().expect("an offset"))
            .collect();
        assert_eq!(got, want, "{row}");
    }
}

// Every scale step case (B to C, C to B, C# up and down, A# meeting B on C, a pentatonic, A
// minor down, a mixed selection landing on a note, notes past the end, a selected one past it
// on a hidden note, the messy ones, the top and the bottom allowed): the document after and
// inverse, undo and redo; then the refusals: nothing moves, the first key named.
#[test]
fn p46_scale_step_cases_give_the_documents_the_generator_states() {
    check_cases("scale_steps", 10, |mine, acted, case, end, _| {
        let scale = scale_of(&case["scale"]).expect("a scale");
        let up = case["up"].as_bool().expect("up");
        notes::scale_step(mine, acted, ChannelId(1), scale, up, end)
    });
    let cases = expected()["scale_steps"].clone();
    let mut refused = 0;
    for (name, case) in cases.as_object().expect("cases") {
        let Some(key) = case["refused"].as_u64() else {
            continue;
        };
        let project = Project::load_json(case["before"].as_str().expect("before")).expect("loads");
        let pattern = PatternId(1);
        let mine = project.patterns[&pattern].notes.clone();
        let acted = acted(&project, pattern, ChannelId(1), &case["selection"]);
        let scale = scale_of(&case["scale"]).expect("a scale");
        let got = notes::scale_step(
            &mine,
            &acted,
            ChannelId(1),
            scale,
            case["up"].as_bool().expect("up"),
            end_of(&project, pattern),
        );
        let key = u8::try_from(key).expect("fits");
        assert_eq!(got, Err(Refused::PastKeyboard { key }), "{name}");
        refused += 1;
    }
    assert_eq!(refused, 4);
}

// The scale step's table: every degree of every scale the roll offers, from C4, up and down.
#[test]
fn p46_scale_step_table_is_the_generators() {
    let rows = expected()["scale_table"].clone();
    let rows = rows.as_array().expect("scale_table");
    assert_eq!(rows.len(), 9 * 7 + 6 + 2 * 5);
    for row in rows {
        let scale = KeyScale {
            root: 0,
            steps: row_steps(row["scale"].as_str().expect("scale")),
        };
        let key = u8::try_from(number(&row["key"])).expect("fits");
        for (up, field) in [(true, "up"), (false, "down")] {
            assert_eq!(
                notes::stepped_key(key, scale, up),
                Some(row[field].as_i64().expect("a key") as i32),
                "{row} {field}"
            );
        }
    }
}

// Each rate's first step at gates 5, 33, 50 and 100 % (a chord a bar long, so none is cut);
// SplitMix64's first outputs, which Random's shuffles are drawn by.
#[test]
fn p46_gates_round_and_the_shuffles_draw_as_the_generator_states() {
    let expected = expected();
    let chord: Vec<Note> = [60, 64]
        .map(|key| Note {
            channel: ChannelId(1),
            start: Ticks(0),
            length: Ticks(384),
            velocity: 0.75,
            key,
        })
        .to_vec();
    let rows = expected["gates"].as_array().expect("gates");
    assert_eq!(rows.len(), 6 * 4);
    for row in rows {
        let arp = Arpeggio {
            rate: *ArpRate::ALL
                .iter()
                .find(|rate| rate.name() == row["rate"].as_str().expect("rate"))
                .expect("a rate"),
            gate: u8::try_from(number(&row["gate"])).expect("fits"),
            ..Arpeggio::default()
        };
        let helped =
            notes::arpeggiate(&chord, &chord, ChannelId(1), arp, 96, Ticks(384)).expect("applies");
        assert_eq!(
            helped.add[0].length.0 as u64,
            number(&row["length"]),
            "{row}"
        );
    }
    let drawn: Vec<String> = [0, 1, 46]
        .map(|x| dawsome_engine::jam::splitmix64(x).to_string())
        .to_vec();
    assert_eq!(serde_json::json!(drawn), expected["splitmix64"]);
}

// Arpeggiate's cap: two-note chords a bar long at 1/32, 625 of them 20000 notes (applied) and
// 626 20032 (refused); a whole keyboard four bars long in the Chord pattern at 4 octaves, once
// 16384 (applied), twice 32768 (refused with the count).
#[test]
fn p46_arpeggiate_refuses_past_the_cap_and_allows_at_it() {
    for row in expected()["arp_cap"].as_array().expect("arp_cap") {
        let chords = number(&row["chords"]) as i64;
        let keys = number(&row["keys"]) as u8;
        let bars = number(&row["bars"]) as i64;
        let chord_keys: Vec<u8> = if keys == 2 {
            vec![60, 64]
        } else {
            (0..keys).collect()
        };
        let notes: Vec<Note> = (0..chords)
            .flat_map(|c| {
                chord_keys.iter().map(move |&key| Note {
                    channel: ChannelId(1),
                    start: Ticks(384 * bars * c),
                    length: Ticks(384 * bars),
                    velocity: 0.75,
                    key,
                })
            })
            .collect();
        let pattern = row["pattern"].as_str().expect("pattern");
        let arp = Arpeggio {
            pattern: *ArpPattern::ALL
                .iter()
                .find(|each| each.name().to_lowercase() == pattern)
                .expect("a pattern"),
            rate: ArpRate::ThirtySecond,
            octaves: u8::try_from(number(&row["octaves"])).expect("fits"),
            ..Arpeggio::default()
        };
        let end = Ticks(384 * bars * chords);
        let got = notes::arpeggiate(&notes, &notes, ChannelId(1), arp, 96, end);
        let added = number(&row["added"]) as usize;
        if row["refused"].as_bool().expect("refused") {
            assert_eq!(got, Err(Refused::TooMany { add: added }), "{row}");
        } else {
            assert_eq!(got.map(|helped| helped.add.len()), Ok(added), "{row}");
        }
    }
}

// The table: every stack on every degree of every scale the roll offers, from C4; then a 4-note
// chord's inversions (one asked past the last held to it) and the folds past 127.
#[test]
fn p46_chord_keys_match_the_table_the_inversions_and_the_folds() {
    let expected = expected();
    let mut rows = 0;
    for row in expected["table"].as_array().expect("table") {
        let name = row["stack"].as_str().expect("stack");
        let stack = *Stack::ALL
            .iter()
            .find(|stack| stack.name().to_lowercase() == name)
            .expect("a stack");
        let steps = row_steps(row["scale"].as_str().expect("scale"));
        let chord = Chord {
            kind: ChordKind::InKey(stack),
            inversion: 0,
            open: false,
        };
        let root = u8::try_from(number(&row["root"])).expect("fits");
        let scale = KeyScale { root: 0, steps };
        assert_eq!(
            notes::chord_keys(root, chord, Some(scale)),
            keys_of(&row["keys"]),
            "{row}"
        );
        rows += 1;
    }
    assert_eq!(
        rows,
        6 * (9 * 7 + 6 + 2 * 5),
        "every stack on every degree of 12 scales"
    );
    let major = Some(KeyScale {
        root: 0,
        steps: &[0, 2, 4, 5, 7, 9, 11],
    });
    for list in ["inversions", "folds"] {
        for row in expected[list].as_array().expect(list) {
            let root = u8::try_from(number(&row["root"])).expect("fits");
            assert_eq!(
                notes::chord_keys(root, chord_of(&row["form"]), major),
                keys_of(&row["keys"]),
                "{list}: {row}"
            );
        }
    }
}

/// The roll's own steps for a scale the generator names: the app's table is the one the roll
/// shows; the engine takes them as given, so these are the generator's names mapped by hand.
fn row_steps(name: &str) -> &'static [u8] {
    match name {
        "major" => &[0, 2, 4, 5, 7, 9, 11],
        "minor" => &[0, 2, 3, 5, 7, 8, 10],
        "dorian" => &[0, 2, 3, 5, 7, 9, 10],
        "phrygian" => &[0, 1, 3, 5, 7, 8, 10],
        "lydian" => &[0, 2, 4, 6, 7, 9, 11],
        "mixolydian" => &[0, 2, 4, 5, 7, 9, 10],
        "locrian" => &[0, 1, 3, 5, 6, 8, 10],
        "harmonic-minor" => &[0, 2, 3, 5, 7, 8, 11],
        "melodic-minor" => &[0, 2, 3, 5, 7, 9, 11],
        "major-pentatonic" => &[0, 2, 4, 7, 9],
        "minor-pentatonic" => &[0, 3, 5, 7, 10],
        "blues" => &[0, 3, 5, 6, 7, 10],
        other => panic!("no scale {other}"),
    }
}

// The cap: 5000 roots of a Seventh put in 20000 notes; 5001 are refused with the count.
#[test]
fn p46_the_cap_refuses_past_it_and_allows_at_it() {
    let cap = &expected()["cap"];
    assert_eq!(number(&cap["cap"]) as usize, HELPER_CAP);
    let seventh = Chord {
        kind: ChordKind::InKey(Stack::Seventh),
        inversion: 0,
        open: false,
    };
    let major = Some(KeyScale {
        root: 0,
        steps: &[0, 2, 4, 5, 7, 9, 11],
    });
    for (roots, row) in cap["roots"].as_object().expect("roots") {
        let roots: i64 = roots.parse().expect("a count");
        let notes: Vec<Note> = (0..roots)
            .map(|tick| Note {
                channel: ChannelId(1),
                start: Ticks(tick),
                length: Ticks(1),
                velocity: 0.75,
                key: 60,
            })
            .collect();
        let got = notes::chord(
            &notes,
            &notes,
            ChannelId(1),
            seventh,
            major,
            Ticks(14 * 384),
        );
        let added = number(&row["added"]) as usize;
        if row["refused"].as_bool().expect("refused") {
            assert_eq!(got, Err(Refused::TooMany { add: added }), "{roots}");
        } else {
            assert_eq!(got.map(|helped| helped.add.len()), Ok(added), "{roots}");
        }
    }
}

/// A seeded source for the invariant's cases (an LCG: the invariant is checked on each output,
/// whatever it is, so no known answer is drawn from it).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n.max(1)
    }

    fn coin(&mut self, percent: u64) -> bool {
        self.next(100) < percent
    }
}

/// One seeded case: a pattern of 1 to 3 bars whose channel 1 has chords and lone notes and
/// step hits on both sides of its end (some held across it), a note of channel 2 here and
/// there; the notes acted on are those starting inside (nothing selected) or a random choice
/// of the channel's (a selection, past the end too).
fn invariant_case(r: &mut Lcg) -> (Project, Vec<Note>) {
    let bars = 1 + r.next(3) as u32;
    let end = 384 * i64::from(bars);
    let mut placed: BTreeMap<(i64, u32, u8), Note> = BTreeMap::new();
    for _ in 0..1 + r.next(12) {
        let start = if r.coin(30) {
            end - 1 - r.next(48) as i64
        } else {
            r.next(2 * end as u64) as i64
        };
        let span = 1 + r.next(300) as i64;
        let base = r.next(116) as u8;
        for _ in 0..1 + r.next(6) {
            let key = base + r.next(12) as u8;
            let length = if r.coin(10) {
                0
            } else {
                1 + r.next(span as u64) as i64
            };
            let velocity = (1 + r.next(128)) as f32 / 128.0;
            let channel = if r.coin(10) { 2 } else { 1 };
            let note = Note {
                channel: ChannelId(channel),
                start: Ticks(start),
                length: Ticks(length),
                velocity,
                key,
            };
            placed.insert((start, channel, key), note);
        }
    }
    let notes: Vec<Note> = placed.into_values().collect();
    let text = format!(
        r#"{{"format_version":2,"sample_rate":48000,"tempo_mbpm":120000,"ppq":96,"next_channel_id":3,"channels":[{{"id":1,"name":"A","kind":"sampler","sample":"impulse.wav","volume":1.0,"pan":0.0,"mute":false}},{{"id":2,"name":"B","kind":"sampler","sample":"impulse.wav","volume":1.0,"pan":0.0,"mute":false}}],"patterns":[{{"id":1,"name":"Pattern 1","length_bars":{bars},"notes":[]}}]}}"#
    );
    let mut project = Project::load_json(&text).expect("loads");
    let pattern = project.patterns.get_mut(&PatternId(1)).expect("pattern 1");
    pattern.notes = notes.clone();
    pattern.swing_tenths = [500, 600, 667, 750][r.next(4) as usize];
    let mine = notes.iter().filter(|note| note.channel == ChannelId(1));
    let acted = if r.coin(50) {
        mine.filter(|note| note.start.0 < end).cloned().collect()
    } else {
        mine.filter(|_| r.coin(60)).cloned().collect()
    };
    (project, acted)
}

/// Strum and the scale step only move the notes acted on: each one is left where it was or put
/// in moved, with its velocity and its length or shorter, unless it merged into another on one
/// tick and key, which `merged` counts (none is lost to a hidden note: 0.1.9's ruling). So the
/// acted notes are as many as those left, put in and merged, and the velocities and lengths of
/// those left and put in pair off with the acted notes' (each length at most its pair's).
fn moved_notes_are_never_lost(acted: &[Note], helped: &Helped, case: &str) {
    let place = |note: &Note| (note.start, note.channel, note.key);
    let in_place: Vec<&Note> = acted
        .iter()
        .filter(|a| !helped.remove.iter().any(|r| place(r) == place(a)))
        .collect();
    assert_eq!(helped.left, in_place.len(), "{case}: left");
    assert_eq!(
        acted.len(),
        in_place.len() + helped.add.len() + helped.merged,
        "{case}: acted = left + put in + merged"
    );
    let mut before: BTreeMap<u32, Vec<i64>> = BTreeMap::new();
    for note in acted {
        before
            .entry(note.velocity.to_bits())
            .or_default()
            .push(note.length.0);
    }
    let mut after: BTreeMap<u32, Vec<i64>> = BTreeMap::new();
    for note in in_place.into_iter().chain(&helped.add) {
        after
            .entry(note.velocity.to_bits())
            .or_default()
            .push(note.length.0);
    }
    for (velocity, mut lengths) in after {
        let mut sources = before.remove(&velocity).unwrap_or_default();
        lengths.sort_unstable_by(|a, b| b.cmp(a));
        sources.sort_unstable_by(|a, b| b.cmp(a));
        assert!(lengths.len() <= sources.len(), "{case}: a velocity made up");
        for (length, source) in lengths.iter().zip(&sources) {
            assert!(
                length <= source,
                "{case}: {lengths:?} not within {sources:?}"
            );
        }
    }
}

/// Chord takes out an acted note only where it puts a chord in at that start: a start whose
/// chord would land on a hidden note is left whole (0.1.9's ruling), so no root is lost.
fn chord_roots_are_never_lost(acted: &[Note], helped: &Helped, case: &str) {
    for note in helped.remove.iter().filter(|note| {
        acted
            .iter()
            .any(|a| (a.start, a.channel, a.key) == (note.start, note.channel, note.key))
    }) {
        assert!(
            helped.add.iter().any(|added| added.start == note.start),
            "{case}: {note:?} taken out with no chord at its start"
        );
    }
}

/// Strum keeps each chord's order (0.1.9's ruling): every chord of the acted notes, strummed
/// alone in its own direction (Alternate by its ordinal among the chords), puts each note at or
/// after the one before it in strum order, stored and as `time::swung` plays it; and each note
/// the whole Strum put in is one of those, so the landings and merges only take notes away.
fn strums_keep_their_order(
    acted: &[Note],
    helped: &Helped,
    strum: Strum,
    swing: u16,
    end: Ticks,
    case: usize,
) {
    let mut starts: BTreeMap<Ticks, Vec<&Note>> = BTreeMap::new();
    for note in acted.iter().filter(|note| note.channel == ChannelId(1)) {
        starts.entry(note.start).or_default().push(note);
    }
    let played = |tick: Ticks| dawsome_engine::time::swung(tick, swing, 96);
    let mut placed: Vec<Note> = Vec::new();
    let mut ordinal = 0;
    for (&start, group) in &starts {
        let mut chord: Vec<Note> = group
            .iter()
            .filter(|note| note.length.0 > 0)
            .map(|&note| note.clone())
            .collect();
        if chord.len() < 2 {
            continue;
        }
        let low_to_high = match strum.direction {
            StrumDirection::LowToHigh => true,
            StrumDirection::HighToLow => false,
            StrumDirection::Alternate => ordinal % 2 == 0,
        };
        ordinal += 1;
        let alone = Strum {
            direction: if low_to_high {
                StrumDirection::LowToHigh
            } else {
                StrumDirection::HighToLow
            },
            ..strum
        };
        let own = notes::strum(&chord, &chord, ChannelId(1), alone, 96, swing, end)
            .expect("one chord is under the cap");
        chord.sort_by_key(|note| note.key);
        if !low_to_high {
            chord.reverse();
        }
        let at = |key: u8| {
            own.add
                .iter()
                .find(|note| note.key == key)
                .map_or(start, |note| note.start)
        };
        let ticks: Vec<Ticks> = chord.iter().map(|note| at(note.key)).collect();
        assert_eq!(ticks[0], start, "case {case}: the first note moved");
        for pair in ticks.windows(2) {
            assert!(
                pair[0] <= pair[1] && played(pair[0]) <= played(pair[1]),
                "case {case}: strum order broken at {start:?}: {ticks:?} {strum:?} swing {swing}"
            );
        }
        placed.extend(own.add);
    }
    for note in &helped.add {
        assert!(
            placed.contains(note),
            "case {case}: {note:?} is no chord's own strum"
        );
    }
}

// The invariant every helper keeps (notes.rs's module doc), on 4,000 seeded cases each of
// Chord, Arpeggiate, Strum and the scale step, forms drawn at random: no note is put to start at
// or past the pattern's end unless one acted on started there before it; no note starting at or
// past the end is taken out unless it was acted on; applied as one ReplaceNotes the pattern's
// length is unchanged and every note past the end not acted on is there exactly as it was.
#[test]
fn every_helper_leaves_notes_past_the_end_alone_and_never_grows_the_pattern() {
    let mut r = Lcg(46);
    let pattern = PatternId(1);
    let channel = ChannelId(1);
    let scales: [&'static [u8]; 3] = [
        &[0, 2, 4, 5, 7, 9, 11],
        &[0, 3, 5, 7, 10],
        &[0, 3, 5, 6, 7, 10],
    ];
    let mut applied = [0usize; 4];
    for case in 0..16_000 {
        let (mut project, acted) = invariant_case(&mut r);
        let end = end_of(&project, pattern);
        let bars = project.patterns[&pattern].length_bars;
        let swing = project.patterns[&pattern].swing_tenths;
        let mine: Vec<Note> = project.patterns[&pattern]
            .notes
            .iter()
            .filter(|note| note.channel == channel)
            .cloned()
            .collect();
        let scale = KeyScale {
            root: r.next(12) as u8,
            steps: scales[r.next(3) as usize],
        };
        let helper = case % 4;
        let mut strummed = None;
        let helped = match helper {
            0 => {
                let chord = Chord {
                    kind: if r.coin(50) {
                        ChordKind::InKey(Stack::ALL[r.next(6) as usize])
                    } else {
                        ChordKind::Shape(Shape::ALL[r.next(11) as usize])
                    },
                    inversion: r.next(4) as u8,
                    open: r.coin(50),
                };
                notes::chord(&mine, &acted, channel, chord, Some(scale), end)
            }
            1 => {
                let arp = Arpeggio {
                    pattern: ArpPattern::ALL[r.next(6) as usize],
                    rate: ArpRate::ALL[r.next(6) as usize],
                    gate: 5 + r.next(96) as u8,
                    octaves: 1 + r.next(4) as u8,
                    seed: r.next(1 << 32) as u32,
                };
                notes::arpeggiate(&mine, &acted, channel, arp, 96, end)
            }
            2 => {
                let strum = Strum {
                    direction: StrumDirection::ALL[r.next(3) as usize],
                    delay: 1 + r.next(48) as u8,
                    curve: i8::try_from(r.next(201) as i64 - 100).expect("in range"),
                    keep_ends: r.coin(50),
                };
                strummed = Some(strum);
                notes::strum(&mine, &acted, channel, strum, 96, swing, end)
            }
            _ => notes::scale_step(&mine, &acted, channel, scale, r.coin(50), end),
        };
        let Ok(helped) = helped else {
            continue;
        };
        let place = |note: &Note| (note.start, note.channel, note.key);
        let was_acted = |note: &Note| acted.iter().any(|a| place(a) == place(note));
        // The note an added one comes from: Chord's root and the scale step's note at its start,
        // a run's chord at or before it, a strummed note of its key at or before it.
        let source = |a: &Note, note: &Note| match helper {
            1 => a.start <= note.start,
            2 => a.start <= note.start && a.key == note.key,
            _ => a.start == note.start,
        };
        for note in &helped.add {
            assert!(
                note.start < end || acted.iter().any(|a| a.start >= end && source(a, note)),
                "case {case} helper {helper}: {note:?} put past the end"
            );
        }
        for note in &helped.remove {
            assert!(
                note.start < end || was_acted(note),
                "case {case} helper {helper}: {note:?} past the end taken out"
            );
        }
        let hidden: Vec<Note> = mine
            .iter()
            .filter(|note| note.start >= end && !was_acted(note))
            .cloned()
            .collect();
        if helper >= 2 {
            moved_notes_are_never_lost(&acted, &helped, &format!("case {case} helper {helper}"));
        }
        if helper == 0 {
            chord_roots_are_never_lost(&acted, &helped, &format!("case {case}"));
        }
        if let Some(strum) = strummed {
            strums_keep_their_order(&acted, &helped, strum, swing, end, case);
        }
        if helped.remove.is_empty() && helped.add.is_empty() {
            continue;
        }
        let edit = Edit::ReplaceNotes {
            pattern,
            remove: helped.remove,
            add: helped.add,
        };
        edit::apply(&mut project, edit).unwrap_or_else(|error| panic!("case {case}: {error}"));
        let after = &project.patterns[&pattern];
        assert_eq!(after.length_bars, bars, "case {case}");
        for note in &hidden {
            assert!(
                after.notes.contains(note),
                "case {case} helper {helper}: {note:?} lost"
            );
        }
        applied[helper] += 1;
    }
    assert!(applied.iter().all(|&n| n > 1000), "{applied:?}");
}
