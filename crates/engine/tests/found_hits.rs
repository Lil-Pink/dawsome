//! Find hits in the engine: the found rule (`sound_edits::found_markers`: two hits on one frame
//! one, those under the declick's 2 ms from the sound's start or end or within the reach of a
//! hand-placed marker passed over, the
//! strongest kept past the cap of 256), the Find hits and Clear found hits steps, the marker
//! edits on both lists (a found marker moved becomes a hand-placed one), each op carrying the
//! found markers as the hand's and a revert taking them back, every step one undo step back to
//! the exact bytes, and the files no sound holds refused as they load, all as
//! tests/fixtures/gen_p42_expected.py states (p42_expected.json). Expected values come from the
//! generator, never from the engine.

use std::fs;
use std::path::{Path, PathBuf};

use dawsome_engine::edit::{self, sound_edits, Edit, EditError};
use dawsome_engine::project::{ChannelId, Project, SoundOp};
use serde_json::Value;

const CHANNEL: ChannelId = ChannelId(1);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p42_expected.json"))
        .expect("p42_expected.json (run gen_p42_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

fn load(text: &str) -> Project {
    Project::load_json(text).expect("loads")
}

fn saved(project: &Project) -> String {
    project.to_json().expect("writes")
}

fn text(value: &Value) -> &str {
    value.as_str().expect("a document's text")
}

fn number(value: &Value) -> u64 {
    value.as_u64().expect("a whole number")
}

fn frames(value: &Value) -> Vec<u64> {
    value
        .as_array()
        .expect("frames")
        .iter()
        .map(number)
        .collect()
}

/// The generator's hits: each frame and its strength, written as the shortest text that names
/// the f64 so std's correctly rounded parse gives its exact bits.
fn hits(value: &Value) -> Vec<(u64, f64)> {
    value
        .as_array()
        .expect("hits")
        .iter()
        .map(|hit| {
            let strength = hit[1].as_str().expect("a strength's text");
            (number(&hit[0]), strength.parse().expect("a number"))
        })
        .collect()
}

/// Applies `change`, checks the document it leaves is `after` and that the history keeps it as
/// a step, then undoes it back to `before` byte for byte and redoes it.
fn one_step(project: &mut Project, change: Edit, before: &str, after: &str, name: &str) {
    let inverse = edit::apply(project, change.clone())
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .inverse;
    assert_eq!(saved(project), after, "{name}: the document after");
    assert!(
        !edit::changed_nothing(&change, &inverse),
        "{name}: a step the history keeps"
    );
    let redo = edit::apply(project, inverse).expect("undo").inverse;
    assert_eq!(saved(project), before, "{name}: undone to the bytes before");
    edit::apply(project, redo).expect("redo");
    assert_eq!(saved(project), after, "{name}: redone");
    assert_eq!(
        saved(&load(after)),
        after,
        "{name}: the file reads back as written"
    );
}

// The found rule on authored hits: what it keeps, and how many it found before the cap.
#[test]
fn p42_the_found_rule_keeps_what_the_generator_says() {
    for case in expected()["found"].as_array().expect("found") {
        let name = case["name"].as_str().expect("name");
        let found = sound_edits::found_markers(
            hits(&case["hits"]),
            &frames(&case["hand"]),
            u32::try_from(number(&case["rate"])).expect("a rate"),
            number(&case["frames"]),
        );
        assert_eq!(found.frames, frames(&case["kept"]), "{name}: kept");
        assert_eq!(
            found.found,
            usize::try_from(number(&case["found"])).expect("fits"),
            "{name}: found"
        );
        assert_eq!(found.capped(), found.found > found.frames.len(), "{name}");
    }
}

fn edit_of(project: &Project, case: &Value) -> Result<Edit, EditError> {
    let frame = || number(&case["frame"]);
    let sound = number(&case["frames"]);
    match case["edit"].as_str().expect("an edit") {
        "find" => {
            let sensitivity = u8::try_from(number(&case["sensitivity"])).expect("fits");
            sound_edits::find_hits(project, CHANNEL, sensitivity, hits(&case["hits"]), sound)
                .map(|(edit, _)| edit)
        }
        "clear_found" => sound_edits::clear_found_hits(project, CHANNEL),
        "add" => sound_edits::add_marker(project, CHANNEL, frame(), sound),
        "move" => sound_edits::move_marker(project, CHANNEL, frame(), number(&case["to"]), sound),
        "remove" => sound_edits::remove_marker(project, CHANNEL, frame()),
        "clear" => sound_edits::clear_markers(project, CHANNEL),
        other => panic!("no edit {other}"),
    }
}

fn refusal(error: &EditError) -> &'static str {
    match error {
        EditError::SensitivityOutOfRange(_) => "sensitivity",
        EditError::NothingToChange => "nothing",
        EditError::MarkerExists { .. } => "exists",
        EditError::MarkerOutOfRange { .. } => "out_of_range",
        EditError::NoMarker { .. } => "missing",
        EditError::TooManyMarkers { .. } => "full",
        other => panic!("not a marker refusal: {other}"),
    }
}

// Find hits, Clear found hits and the marker edits on both lists: each the document the
// generator states, one step undone to the bytes, or refused by the reason it names with
// nothing changed.
#[test]
fn p42_find_hits_and_the_marker_edits_give_their_documents_or_say_why_not() {
    for case in expected()["edits"].as_array().expect("edits") {
        let name = case["name"].as_str().expect("name");
        let before = text(&case["fixture"]);
        let mut project = load(before);
        assert_eq!(saved(&project), before, "{name}: the file as written");
        let result = edit_of(&project, case);
        match case["refused"].as_str() {
            Some(reason) => {
                let error = result.expect_err(name);
                assert_eq!(refusal(&error), reason, "{name}: {error}");
                assert_eq!(saved(&project), before, "{name}: nothing changed");
            }
            None => {
                let change = result.unwrap_or_else(|error| panic!("{name}: {error}"));
                one_step(&mut project, change, before, text(&case["after"]), name);
            }
        }
    }
}

// Each op appended carries the found markers by its frame map as it carries the hand's, a found
// one landing on a hand-placed one dropped; a chain of ops, then a revert that takes both lists
// back; each one step back to the bytes.
#[test]
fn p42_each_op_and_a_revert_carry_the_found_markers_as_the_hands() {
    let want = expected();
    for case in want["carry"]["ops"].as_array().expect("ops") {
        let name = case["name"].as_str().expect("name");
        let before = text(&case["fixture"]);
        let mut project = load(before);
        let op: SoundOp = serde_json::from_value(case["op"].clone()).expect("an op");
        let step = sound_edits::append(&project, CHANNEL, op, number(&case["frames"]))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        one_step(&mut project, step, before, text(&case["after"]), name);
    }
    let chain = &want["carry"]["chain"];
    let mut project = load(text(&chain["fixture"]));
    for (index, step) in chain["steps"].as_array().expect("steps").iter().enumerate() {
        let before = saved(&project);
        let op: SoundOp = serde_json::from_value(step["op"].clone()).expect("an op");
        let change =
            sound_edits::append(&project, CHANNEL, op, number(&step["frames"])).expect("appends");
        let name = format!("chain step {index}");
        one_step(&mut project, change, &before, text(&step["after"]), &name);
    }
    let before = saved(&project);
    let revert = &chain["revert"];
    let change =
        sound_edits::revert(&project, CHANNEL, number(&revert["frames"])).expect("reverts");
    one_step(
        &mut project,
        change,
        &before,
        text(&revert["after"]),
        "revert",
    );
}

// Found markers no sound holds are refused as the file loads: a sensitivity past 100, one at
// frame 0, out of order, twice, one that is a hand-placed marker too, more than 256 of both.
#[test]
fn p42_found_markers_no_sound_holds_are_refused() {
    for case in expected()["broken"].as_array().expect("broken") {
        let name = case["name"].as_str().expect("name");
        let error = Project::load_json(text(&case["text"])).expect_err(name);
        let words = error.to_string();
        let said = match name {
            "sensitivity" => words.contains("sensitivity 101"),
            "at_zero" | "out_of_order" | "twice" => words.contains("found slice marker"),
            "both_lists" => words.contains("frame 12000 is a slice marker"),
            "too_many" => words.contains("257 slice markers"),
            other => panic!("no case {other}"),
        };
        assert!(said, "{name}: {words}");
    }
}

// The documents: a list holding only what Find hits found (even none) is written at the edits'
// own version, plays as no list, and its slice markers are both lists together.
#[test]
fn p42_found_hits_are_kept_beside_the_hands_and_play_as_nothing() {
    let want = expected();
    for key in ["base", "only_found", "none_found"] {
        let doc = text(&want["documents"][key]);
        let project = load(doc);
        assert_eq!(saved(&project), doc, "{key}: written back byte for byte");
        let edits = &project.channels[&CHANNEL].edits;
        assert!(edits.is_empty() && !edits.nothing_to_write(), "{key}");
        assert!(
            doc.starts_with(r#"{"format_version":8,"#),
            "{key}: the edits' own version"
        );
    }
    let base = load(text(&want["documents"]["base"]));
    let edits = &base.channels[&CHANNEL].edits;
    let mut both = edits.markers.clone();
    both.extend_from_slice(edits.found_frames());
    both.sort_unstable();
    assert_eq!(edits.slice_markers(), both);
    assert_eq!(
        serde_json::to_string(&edits.markers).expect("writes"),
        text(&want["documents"]["old_read_markers"]),
        "an older build reads the hand's markers alone"
    );
}
