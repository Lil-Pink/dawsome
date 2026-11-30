//! A sound's slice markers in the engine: each op appended through `sound_edits::append`
//! carries them as tests/fixtures/gen_p41_expected.py states (p41_expected.json), a revert takes
//! them back through the ops, every marker edit gives the document it states or is refused by
//! name, every step is one undo step back to the exact bytes (markers an op dropped too), a list
//! no project holds is refused as it loads, and a list of markers alone is no list for what plays:
//! it compares, hashes and keys a cache as none, and reads and writes back byte for byte.
//! Expected values come from the generator, never from the engine.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use dawsome_engine::edit::{self, sound_edits, Edit, EditError, History};
use dawsome_engine::project::{ChannelId, Project, SoundEdits, SoundOp, EDITS_FORMAT_VERSION};
use serde_json::Value;

const CHANNEL: ChannelId = ChannelId(1);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p41_expected.json"))
        .expect("p41_expected.json (run gen_p41_expected.py --write tests/fixtures)");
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

fn frames(value: &Value) -> u64 {
    value.as_u64().expect("a frame count")
}

fn sound_op(value: &Value) -> SoundOp {
    serde_json::from_value(value.clone()).expect("an op")
}

/// Applies `change` to `project`, checks the document it leaves is `after`, that the session
/// would keep it as an undo step, and gives back the inverse.
fn applied(project: &mut Project, change: Edit, after: &str, name: &str) -> Edit {
    let inverse = edit::apply(project, change.clone())
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .inverse;
    assert_eq!(saved(project), after, "{name}: the document after");
    assert!(
        !edit::changed_nothing(&change, &inverse),
        "{name}: a step the history keeps"
    );
    inverse
}

// Each op on M0's 60000 frames: the markers its frame map gives, the document after, and one
// undo back to the bytes before.
#[test]
fn p41_each_op_carries_the_markers_as_its_frame_map_says() {
    let want = expected();
    let before = text(&want["chain"]["fixture"]);
    for case in want["remap"].as_array().expect("remap") {
        let name = case["name"].as_str().expect("name");
        let mut project = load(before);
        let step = sound_edits::append(
            &project,
            CHANNEL,
            sound_op(&case["op"]),
            frames(&case["frames"]),
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        let inverse = applied(&mut project, step, text(&case["after"]), name);
        let markers: Vec<u64> = serde_json::from_value(case["markers"].clone()).expect("markers");
        assert_eq!(project.channels[&CHANNEL].edits.markers, markers, "{name}");
        edit::apply(&mut project, inverse).expect("undoes");
        assert_eq!(saved(&project), before, "{name}: undone");
    }
}

// A crop, a reverse and a delete one after another, then the revert: each document stated, the
// revert taking every marker back to where it was; a crop that drops markers, reverted, leaves
// them dropped; and undoing every step in turn gives each document back to the first.
#[test]
fn p41_a_revert_takes_the_markers_back_and_undo_gives_every_one_back() {
    let want = expected();
    for chain in ["chain", "dropping"] {
        let case = &want[chain];
        let first = text(&case["fixture"]);
        let mut project = load(first);
        let mut history = History::new();
        let mut documents = vec![first.to_owned()];
        for (index, step) in case["steps"].as_array().expect("steps").iter().enumerate() {
            let change = sound_edits::append(
                &project,
                CHANNEL,
                sound_op(&step["op"]),
                frames(&step["frames"]),
            )
            .expect("appends");
            let name = format!("{chain} step {index}");
            let inverse = applied(&mut project, change, text(&step["after"]), &name);
            history.record(inverse);
            documents.push(saved(&project));
        }
        let revert = &case["revert"];
        let change =
            sound_edits::revert(&project, CHANNEL, frames(&revert["frames"])).expect("reverts");
        let inverse = applied(&mut project, change, text(&revert["after"]), chain);
        history.record(inverse);
        documents.push(saved(&project));
        while history.undo_len() > 0 {
            history.undo(&mut project).expect("undoes");
            documents.pop();
            let at = documents.last().expect("a document before");
            assert_eq!(&saved(&project), at, "{chain}: undone");
        }
        assert_eq!(saved(&project), first, "{chain}: back to the start");
    }
}

/// The marker edit a case names, built on `project`.
fn marker_edit(project: &Project, case: &Value) -> Result<Edit, EditError> {
    let at = || frames(&case["frame"]);
    let sound = frames(&case["frames"]);
    match case["edit"].as_str().expect("edit") {
        "add" => sound_edits::add_marker(project, CHANNEL, at(), sound),
        "move" => sound_edits::move_marker(project, CHANNEL, at(), frames(&case["to"]), sound),
        "remove" => sound_edits::remove_marker(project, CHANNEL, at()),
        "clear" => sound_edits::clear_markers(project, CHANNEL),
        other => panic!("no marker edit {other}"),
    }
}

// Add, move, remove and clear: the document each leaves (one undo step back to the bytes
// before), or the refusal it names with the document left as it was.
#[test]
fn p41_marker_edits_give_their_documents_or_say_why_not() {
    for case in expected()["marker_edits"].as_array().expect("marker_edits") {
        let name = case["name"].as_str().expect("name");
        let before = text(&case["fixture"]);
        let mut project = load(before);
        let built = marker_edit(&project, case);
        match case["refused"].as_str() {
            Some(refused) => {
                let error = built.expect_err(name);
                let named = match error {
                    EditError::MarkerOutOfRange { .. } => "out_of_range",
                    EditError::MarkerExists { .. } => "exists",
                    EditError::NoMarker { .. } => "missing",
                    EditError::TooManyMarkers { .. } => "full",
                    EditError::NothingToChange => "nothing",
                    other => panic!("{name}: refused as {other}"),
                };
                assert_eq!(named, refused, "{name}: {error}");
                assert_eq!(saved(&project), before, "{name}: unchanged");
            }
            None => {
                let change = built.unwrap_or_else(|error| panic!("{name}: {error}"));
                let inverse = applied(&mut project, change, text(&case["after"]), name);
                edit::apply(&mut project, inverse).expect("undoes");
                assert_eq!(saved(&project), before, "{name}: undone");
            }
        }
    }
}

// Markers out of order, twice, at frame 0 or more than 256: no project holds them, so the file
// is refused as it loads.
#[test]
fn p41_a_list_of_markers_no_sound_holds_is_refused() {
    for case in expected()["broken"].as_array().expect("broken") {
        let name = case["name"].as_str().expect("name");
        assert!(
            Project::load_json(text(&case["text"])).is_err(),
            "{name} loads"
        );
    }
}

fn hash(edits: &SoundEdits) -> u64 {
    let mut hasher = DefaultHasher::new();
    edits.hash(&mut hasher);
    hasher.finish()
}

// A list of markers alone reads and writes back byte for byte at the edits' version (8), and is
// no list for what plays: equal, ordered and hashed as none, its cache text none's, and it
// holds no op; the separate predicate says it has something to write.
#[test]
fn p41_a_list_of_markers_alone_is_written_and_plays_as_none() {
    let marked_text = fs::read_to_string(fixtures().join("p41_marked.json")).expect("marked");
    let marked = load(&marked_text);
    assert_eq!(
        saved(&marked),
        marked_text.trim_end(),
        "read and written back"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&marked_text).expect("json")["format_version"],
        EDITS_FORMAT_VERSION
    );
    let edits = &marked.channels[&CHANNEL].edits;
    assert_eq!(edits.markers, [12000, 30000]);
    let none = SoundEdits::default();
    assert!(edits.is_empty(), "no op");
    assert!(!edits.nothing_to_write());
    assert!(none.nothing_to_write());
    assert_eq!(*edits, none);
    assert_eq!(edits.cmp(&none), std::cmp::Ordering::Equal);
    assert_eq!(hash(edits), hash(&none));
    assert_eq!(edits.key_text(), none.key_text());
    let unmarked_text = fs::read_to_string(fixtures().join("p41_unmarked.json")).expect("unmarked");
    let unmarked = load(&unmarked_text);
    assert_eq!(saved(&unmarked), unmarked_text.trim_end());
    assert!(unmarked.channels[&CHANNEL].edits.nothing_to_write());
}
