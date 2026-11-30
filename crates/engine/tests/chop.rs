//! Chop at the snap in the engine: every case of tests/fixtures/gen_p41_expected.py's "chops"
//! through `split::chop` gives the document it states (the pieces' starts, lengths, frame
//! offsets, fades and warp markers, the new IDs), the pieces it names for the selection, one undo
//! step back to the exact bytes and a redo to the chopped ones; or the refusal it names (more
//! than 256 pieces of one clip, more than 4096 audio clips) with nothing changed; or no step at
//! all when no line falls inside a clip; lines too close to an edge left uncut and counted. Split
//! at markers likewise: each case of "at_markers" through `split::at_markers`, the cuts, counts,
//! refusals and reasons for no step the generator states. Expected values come from the generator.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use dawsome_engine::edit::split::{self, ChopBy, Cut, NothingCut, SplitRefused};
use dawsome_engine::edit::{self, History};
use dawsome_engine::project::{ChannelId, Clip, ClipId, Project};
use dawsome_engine::time::Ticks;
use serde_json::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p41_expected.json"))
        .expect("p41_expected.json (run gen_p41_expected.py --write tests/fixtures)");
    serde_json::from_str(&text).expect("parses")
}

fn saved(project: &Project) -> String {
    project.to_json().expect("writes")
}

fn ids(value: &Value) -> BTreeSet<ClipId> {
    value
        .as_array()
        .expect("ids")
        .iter()
        .map(|id| ClipId(u32::try_from(id.as_u64().expect("an id")).expect("fits")))
        .collect()
}

fn by(value: &Value) -> ChopBy {
    match value.as_str().expect("by") {
        "bar" => ChopBy::Bar,
        "beat" => ChopBy::Beat,
        "step" => ChopBy::Step,
        other => panic!("no chop by {other}"),
    }
}

// Every case: the document after (its bytes), the pieces and new IDs, the lines left uncut
// inside fades, one undo back to the bytes before and a redo to the chopped ones; the refusals
// by name; no step when nothing is cut.
#[test]
fn p41_chop_cuts_at_every_line_inside_as_the_generator_says() {
    for (name, case) in expected()["chops"].as_object().expect("chops") {
        let before = case["before"].as_str().expect("before");
        let mut project = Project::load_json(before).expect("loads");
        assert_eq!(saved(&project), before, "{name}: the file as written");
        let result = split::chop(&project, &ids(&case["ids"]), by(&case["by"]), |_| None);
        let refused = &case["refused"];
        if refused.is_object() {
            let clip = ClipId(u32::try_from(refused["clip"].as_u64().expect("clip")).expect("id"));
            let pieces = usize::try_from(refused["pieces"].as_u64().expect("n")).expect("fits");
            assert_eq!(
                result,
                Err(SplitRefused::TooManyPieces { clip, pieces }),
                "{name}"
            );
            continue;
        }
        let chopped = result.unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
        let inside = case["inside_fades"].as_u64().expect("inside_fades");
        assert_eq!(
            chopped.inside_fades as u64, inside,
            "{name}: lines inside a fade"
        );
        if case["after"].is_null() {
            assert_eq!(chopped.cut, None, "{name}: nothing to cut");
            continue;
        }
        let cut = chopped.cut.unwrap_or_else(|| panic!("{name}: cut nothing"));
        cuts_as_stated(name, &mut project, &cut, case);
    }
}

/// Asserts `cut` names the pieces and new IDs `case` states, and applied to `project` (the
/// case's "before") gives its "after", one undo back to the bytes and a redo to them again.
fn cuts_as_stated(name: &str, project: &mut Project, cut: &Cut, case: &Value) {
    let (before, after) = (saved(project), case["after"].as_str().expect("after"));
    assert_eq!(cut.pieces(), ids(&case["pieces"]), "{name}: the pieces");
    assert_eq!(cut.added, ids(&case["new"]), "{name}: the new IDs");
    let mut history = History::new();
    let inverse = edit::apply(project, cut.edit.clone())
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .inverse;
    assert!(!edit::changed_nothing(&cut.edit, &inverse), "{name}");
    history.record(inverse);
    assert_eq!(saved(project), after, "{name}: the document after");
    history.undo(project).expect("undoes");
    assert_eq!(saved(project), before, "{name}: undone");
    history.redo(project).expect("redoes");
    assert_eq!(saved(project), after, "{name}: redone");
}

/// The frames of each channel's sound a case gives the cut: `[[channel, frames], ...]`.
fn sound_frames(value: &Value) -> BTreeMap<ChannelId, u64> {
    value
        .as_array()
        .expect("frames")
        .iter()
        .map(|pair| {
            let channel = u32::try_from(pair[0].as_u64().expect("a channel")).expect("fits");
            (ChannelId(channel), pair[1].as_u64().expect("frames"))
        })
        .collect()
}

fn count(value: &Value) -> usize {
    usize::try_from(value.as_u64().expect("a count")).expect("fits")
}

// A chop at 400 BPM (a tick 75 frames, under the 96-frame declick): a line a tick after a start
// that cuts into the sound, or a tick before an end that does, is left uncut and counted as too
// close; after a start from the sound's first frame it is cut.
#[test]
fn p41_a_chop_leaves_a_line_too_close_to_a_cutting_edge_uncut() {
    for (name, case) in expected()["chops_close"].as_object().expect("chops_close") {
        let before = case["before"].as_str().expect("before");
        let mut project = Project::load_json(before).expect("loads");
        let frames = sound_frames(&case["frames"]);
        let chopped = split::chop(&project, &ids(&case["ids"]), by(&case["by"]), |channel| {
            frames.get(&channel).copied()
        })
        .unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
        assert_eq!(chopped.inside_fades, count(&case["inside_fades"]), "{name}");
        assert_eq!(
            chopped.too_close,
            count(&case["too_close"]),
            "{name}: too close"
        );
        let cut = chopped.cut.unwrap_or_else(|| panic!("{name}: cut nothing"));
        cuts_as_stated(name, &mut project, &cut, case);
    }
}

// Split at markers, every case: the marker counts, those left inside fades and too close, the
// document after (one step, undone to the bytes and redone), or the refusal it names, or no
// step and the reason why.
#[test]
fn p41_split_at_markers_cuts_where_the_generator_says() {
    for (name, case) in expected()["at_markers"].as_object().expect("at_markers") {
        let before = case["before"].as_str().expect("before");
        let mut project = Project::load_json(before).expect("loads");
        assert_eq!(saved(&project), before, "{name}: the file as written");
        let frames = sound_frames(&case["frames"]);
        let result = split::at_markers(&project, &ids(&case["ids"]), |channel| {
            frames.get(&channel).copied()
        });
        let refused = &case["refused"];
        if refused.is_object() {
            let clip = ClipId(u32::try_from(refused["clip"].as_u64().expect("clip")).expect("id"));
            let pieces = count(&refused["pieces"]);
            assert_eq!(
                result,
                Err(SplitRefused::TooManyPieces { clip, pieces }),
                "{name}"
            );
            assert_eq!(saved(&project), before, "{name}: nothing changed");
            continue;
        }
        let split = result.unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
        let counts = (
            split.markers,
            split.inside,
            split.inside_fades,
            split.too_close,
            split.on_a_cut,
        );
        let want = (
            count(&case["markers"]),
            count(&case["inside"]),
            count(&case["inside_fades"]),
            count(&case["too_close"]),
            count(&case["on_a_cut"]),
        );
        assert_eq!(
            counts, want,
            "{name}: markers, inside, inside fades, too close, on a cut"
        );
        let nothing = match case["nothing"].as_str() {
            None => None,
            Some("no_markers") => Some(NothingCut::NoMarkers),
            Some("none_inside") => Some(NothingCut::NoneInside),
            Some("all_uncut") => Some(NothingCut::AllLeftUncut),
            Some(other) => panic!("{name}: no reason {other}"),
        };
        assert_eq!(split.nothing(), nothing, "{name}: why nothing is cut");
        let Some(cut) = split.cut else {
            assert!(case["after"].is_null(), "{name}: cut nothing");
            continue;
        };
        cuts_as_stated(name, &mut project, &cut, case);
    }
}

// The song's 4096 audio clips: three slice markers that reach the limit cut, one clip more
// refuses with the song unchanged.
#[test]
fn p41_split_at_markers_past_the_audio_clip_limit_is_refused() {
    let want = &expected()["at_markers_global"];
    let mut filler = want["filler"].clone();
    filler.as_object_mut().expect("a clip").remove("id");
    let filler: Clip = serde_json::from_value(filler).expect("a clip");
    let frames = sound_frames(&want["frames"]);
    for case in want["cases"].as_array().expect("cases") {
        let mut project =
            Project::load_json(want["before"].as_str().expect("before")).expect("loads");
        let fillers = u32::try_from(case["fillers"].as_u64().expect("fillers")).expect("fits");
        let start = project.playlist.next_clip_id.0;
        for k in 0..fillers {
            project
                .playlist
                .clips
                .insert(ClipId(start + k), filler.clone());
        }
        project.playlist.next_clip_id = ClipId(start + fillers);
        let before = saved(&project);
        let result = split::at_markers(&project, &ids(&want["ids"]), |channel| {
            frames.get(&channel).copied()
        });
        if case["refused"].as_str() == Some("audio_clips") {
            assert_eq!(result, Err(SplitRefused::TooManyAudioClips), "{fillers}");
            assert_eq!(saved(&project), before);
            continue;
        }
        let cut = result.expect("goes through").cut.expect("cuts");
        assert_eq!(cut.added.len() as u64, case["new"].as_u64().expect("new"));
    }
}

// The song's 4096 audio clips: a chop that reaches the limit goes through, one past it is
// refused with the song unchanged.
#[test]
fn p41_a_chop_past_the_audio_clip_limit_is_refused() {
    let want = &expected()["global"];
    // The file keeps a clip's ID beside it; the clip itself is the rest.
    let mut filler = want["filler"].clone();
    filler.as_object_mut().expect("a clip").remove("id");
    let filler: Clip = serde_json::from_value(filler).expect("a clip");
    for case in want["cases"].as_array().expect("cases") {
        let mut project =
            Project::load_json(want["before"].as_str().expect("before")).expect("loads");
        let fillers = case["fillers"].as_u64().expect("fillers");
        let start = project.playlist.next_clip_id.0;
        for k in 0..u32::try_from(fillers).expect("fits") {
            project
                .playlist
                .clips
                .insert(ClipId(start + k), filler.clone());
        }
        project.playlist.next_clip_id = ClipId(start + u32::try_from(fillers).expect("fits"));
        let before = saved(&project);
        let result = split::chop(&project, &ids(&want["ids"]), by(&want["by"]), |_| None);
        if case["refused"].as_str() == Some("audio_clips") {
            assert_eq!(result, Err(SplitRefused::TooManyAudioClips), "{fillers}");
            assert_eq!(saved(&project), before);
            continue;
        }
        let cut = result.expect("goes through").cut.expect("cuts");
        assert_eq!(cut.added.len() as u64, case["new"].as_u64().expect("new"));
        edit::apply(&mut project, cut.edit).expect("applies");
        let audio = project
            .playlist
            .clips
            .values()
            .filter(|clip| clip.audio_channel().is_some())
            .count();
        assert_eq!(audio, 4096);
    }
}

// Split (Ctrl+E) inside a fade, as since 0.1.6: cut where asked, the left piece keeping the
// whole stored fade in, the right none; the generator's document, one undo back to the bytes.
#[test]
fn p41_a_split_inside_a_fade_cuts_where_asked() {
    let want = &expected()["split_in_fade"];
    let path = fixtures().join(want["fixture"].as_str().expect("fixture"));
    let before = fs::read_to_string(path).expect("the project");
    let mut project = Project::load_json(&before).expect("loads");
    let tick = Ticks(want["tick"].as_i64().expect("tick"));
    let (change, new) = split::at(&project, &ids(&want["ids"]), tick)
        .expect("not refused")
        .expect("cuts");
    assert_eq!(new, ids(&want["new"]));
    let inverse = edit::apply(&mut project, change).expect("applies").inverse;
    assert_eq!(saved(&project), want["after"].as_str().expect("after"));
    edit::apply(&mut project, inverse).expect("undoes");
    assert_eq!(saved(&project), before.trim_end());
}
