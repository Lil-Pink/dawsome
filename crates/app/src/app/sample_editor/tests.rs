//! The sample editor through the app's messages, against tests/fixtures/gen_p30_expected.py's
//! known answers (p30_expected.json): its window's rules (one of its own, above the app while
//! the app has the keyboard, its place kept, the ways it closes), a selection by drag snapped
//! to the zero crossings the generator finds, zoom and scroll from the layout constants, every
//! op through the window one undo step to the documents the generator writes, the sound shown
//! the bits of `dsp::edits::apply` over the file, Play through the preview, the keys of its
//! window, Save as new file, what it holds of ten minutes, and a player that touches no heap
//! while it edits.

use std::fs;
use std::path::{Path, PathBuf};

use dawsome_engine::dsp::edits::apply;
use dawsome_engine::dsp::sampler::SampleBuffer;
use dawsome_engine::project::{Channel, ChannelId, ClipId, ClipItem, Project, SoundEdits, SoundOp};
use dawsome_engine::realtime::Player;
use dawsome_media::load_channel_sample;
use iced::keyboard::key::{Code, Named};
use iced::keyboard::{Key, Modifiers};
use iced::{window, Point, Size};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::super::plugins::app_tests::channel_menu_row;
use super::super::tests::app_hosted;
use super::super::widget_events::Window;
use super::super::{App, FileMessage, KeyInput, Message, PlayMode, WindowChange};
use crate::counting_allocator::{heap_bytes_during, heap_calls_during};
use crate::desktop::PopOut;
use crate::document::Host;
use crate::project_file;
use crate::settings::{Settings, WindowPlace};
use crate::ui::hint::{self, ChannelRow, Hover, HoverMessage, SoundPart};
use crate::ui::instrument_window::WINDOW_SIZE as INSTRUMENT_WINDOW;
use crate::ui::layout::TOOLBAR_HEIGHT;
use crate::ui::panels::Panel;
use crate::ui::playlist_layout::ClipPart;
use crate::ui::playlist_layout::{HEADER_HEIGHT, RULER_HEIGHT as PLAYLIST_RULER};
use crate::ui::sample_editor::{EditorOp, SampleEditorMessage as M, WINDOW_SIZE};
use dawsome_engine::edit::Edit;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn expected() -> Value {
    let text = fs::read_to_string(fixtures().join("p30_expected.json")).expect("the answers");
    serde_json::from_str(&text).expect("parses")
}

/// An app on `project`, named as the file at `path`, with `host`'s settings, told its main
/// window's id as main tells it.
fn app_of(project: Project, path: &Path, host: Host) -> (App, Player, window::Id) {
    let (mut app, player) = app_hosted(project, path, host);
    let main = window::Id::unique();
    app.set_main_window(main);
    (app, player, main)
}

/// An app on the fixture `name`.
fn app_on(name: &str) -> (App, Player, window::Id) {
    let path = fixtures().join(name);
    let project = project_file::open(&path).expect("opens").project;
    app_of(project, &path, Host::offline())
}

fn send(app: &mut App, message: M) {
    let _ = app.update(Message::SampleEditor(message));
}

fn open(app: &mut App, channel: u32) -> window::Id {
    let _ = app.update(Message::OpenSampleEditor(ChannelId(channel)));
    app.editor.window.expect("a window of its own")
}

fn shown(app: &App) -> (bool, bool) {
    (app.sample_editor.is_some(), app.editor.window.is_some())
}

fn saved(app: &App) -> String {
    app.session.project().to_json().expect("writes")
}

/// The frames the editor shows.
fn view(app: &App) -> Vec<f32> {
    let open = app.sample_editor.as_ref().expect("open");
    open.sound.as_ref().expect("made").samples().to_vec()
}

/// What the channel the editor is on plays: its file at the project's rate through its list,
/// as `dsp::edits::apply` makes it (its bits are gen_p30's, as the engine's sound-edit tests hold them).
fn played(app: &App) -> SampleBuffer {
    let channel = app.sample_editor_on().expect("open");
    let shown = &app.session.project().channels[&channel];
    let file = load_channel_sample(
        app.session.samples_dir(),
        &shown.sample,
        app.session.project().sample_rate,
    );
    apply(&file.buffer, &shown.edits)
}

fn selection(app: &App) -> Option<(u64, u64)> {
    let open = app.sample_editor.as_ref()?;
    open.selection.map(|part| (part.from, part.to))
}

fn sha(values: &[f32]) -> String {
    let mut hash = Sha256::new();
    for value in values {
        hash.update(value.to_le_bytes());
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn op_of(value: &Value) -> SoundOp {
    serde_json::from_value(value.clone()).expect("an op")
}

/// A key pressed in `window`.
fn key(app: &mut App, window: window::Id, key: Key, code: Option<Code>, modifiers: Modifiers) {
    let _ = app.update(Message::Key(KeyInput {
        window,
        key,
        code,
        modifiers,
        pressed: true,
        repeat: false,
    }));
}

/// A temp folder of this test's own.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "dawsome-sample-editor-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a temp folder");
    dir
}

// The editor is a window of its own, one at a time, titled "<channel> · <file> — Sample
// editor": on p30_undo's sampler "Ramp ·
// ramp48000.wav", then opened on the audio channel the same window, retitled "Long ·
// ramp72000.wav"; a channel playing no file opens nothing and says so. Its Close, Esc in it
// (the selection first, then the window), its X and the system closing it close it alone; Esc
// in the main window closes it after a menu; the main window's X closes the app with it.
#[test]
fn the_sample_editor_is_one_window_of_its_own() {
    let path = fixtures().join("p30_undo.json");
    let mut project = project_file::open(&path).expect("opens").project;
    project
        .channels
        .insert(ChannelId(3), Channel::sampler("Empty", ""));
    project.next_channel_id = ChannelId(4);
    let (mut app, _player, main) = app_of(project, &path, Host::offline());
    assert_eq!(shown(&app), (false, false));
    let id = open(&mut app, 1);
    assert_ne!(Some(id), app.main_window);
    assert_eq!(
        app.window_title(id),
        "Ramp \u{b7} ramp48000.wav \u{2014} Sample editor"
    );
    assert_eq!(app.window_title(main), app.title());
    assert_eq!(view(&app).len(), 48_000, "its sound, made");
    assert_eq!(open(&mut app, 2), id, "the same window");
    assert_eq!(
        app.window_title(id),
        "Long \u{b7} ramp72000.wav \u{2014} Sample editor"
    );
    assert_eq!(app.sample_editor_on(), Some(ChannelId(2)));
    assert_eq!(view(&app).len(), 72_000);
    let _ = app.update(Message::OpenSampleEditor(ChannelId(3)));
    assert_eq!(
        app.sample_editor_on(),
        Some(ChannelId(2)),
        "no file: not opened"
    );
    assert_eq!(
        app.notice.as_deref(),
        Some("Empty plays no sound file to edit")
    );

    send(&mut app, M::Close);
    assert_eq!(shown(&app), (false, false), "its Close");
    let id = open(&mut app, 1);
    send(&mut app, M::Select { from: 10, to: 20 });
    let _ = app.update(Message::Escape(id));
    assert_eq!(shown(&app), (true, true), "Esc: the selection first");
    assert_eq!(selection(&app), None);
    let _ = app.update(Message::Escape(id));
    assert_eq!(shown(&app), (false, false), "then the window");

    let id = open(&mut app, 1);
    let _ = app.update(Message::ToggleEditMenu);
    let _ = app.update(Message::Escape(main));
    assert_eq!(
        app.editor.window,
        Some(id),
        "Esc in the main window: its menu"
    );
    let _ = app.update(Message::Escape(main));
    assert_eq!(shown(&app), (false, false), "then it");

    let id = open(&mut app, 1);
    let _ = app.update(Message::WindowCloseRequested(id));
    assert_eq!(shown(&app), (false, false), "its X");
    assert!(!app.exiting(), "closes it alone");
    let id = open(&mut app, 1);
    let _ = app.update(Message::WindowClosed(id));
    assert_eq!(shown(&app), (false, false), "the system closing it");
    let _ = app.update(Message::WindowCloseRequested(id));
    assert!(!app.exiting(), "a request from a window gone asks nothing");

    let _ = open(&mut app, 1);
    let _ = app.update(Message::WindowCloseRequested(main));
    assert!(app.exiting(), "the main window's X closes the app");
}

// It floats above the main window while one of the app's windows has the keyboard, its own
// too, and is stacked as any window once another program has it.
#[test]
fn the_sample_editor_stays_above_while_the_app_has_the_keyboard() {
    let (mut app, _player, main) = app_on("p30_undo.json");
    let focus = |app: &mut App, id, focused| {
        let _ = app.update(Message::Windowed(id, WindowChange::Focus(focused)));
    };
    focus(&mut app, main, true);
    let id = open(&mut app, 1);
    assert!(app.editor.above, "opened above");
    focus(&mut app, main, false);
    focus(&mut app, id, true);
    assert!(app.editor.above, "its own keyboard: still above");
    focus(&mut app, id, false);
    assert!(!app.editor.above, "another program has it");
    focus(&mut app, main, true);
    assert!(app.editor.above);
}

// Its size and place are kept in the settings when it closes and when the app closes with it
// open, and it opens there again in a later start; its first size is 900 x 440. Snap to zero
// is on until switched off, written only when off.
#[test]
fn the_sample_editors_place_and_snap_are_kept_in_the_settings() {
    let dir = temp_dir("place");
    let file = dir.join("dawsome/settings.json");
    let mut host = Host::offline();
    host.settings_file = Some(file.clone());
    host.saves_settings = true;
    let path = fixtures().join("p30_undo.json");
    let project = project_file::open(&path).expect("opens").project;
    let (mut app, _player, main) = app_of(project.clone(), &path, host.clone());
    assert_eq!(app.editor.place.size(PopOut::SampleEditor), WINDOW_SIZE);
    assert_eq!(WINDOW_SIZE, Size::new(900.0, 440.0));
    let id = open(&mut app, 1);
    let changed = |app: &mut App, change| {
        let _ = app.update(Message::Windowed(id, change));
    };
    changed(&mut app, WindowChange::Resized(Size::new(700.0, 500.0)));
    changed(&mut app, WindowChange::Moved(Point::new(30.0, 40.0)));
    let _ = app.update(Message::Escape(id));
    assert_eq!(
        Settings::load(Some(&file)).sample_editor_window,
        Some(WindowPlace::of(
            Size::new(700.0, 500.0),
            Some(Point::new(30.0, 40.0))
        ))
    );
    assert!(app.settings.snap_to_zero(), "on at first");
    let id = open(&mut app, 1);
    send(&mut app, M::Snap);
    let text = fs::read_to_string(&file).expect("saved");
    assert!(text.contains(r#""snap_to_zero": false"#), "{text}");
    send(&mut app, M::Snap);
    let text = fs::read_to_string(&file).expect("saved");
    assert!(!text.contains("snap_to_zero"), "{text}");
    let _ = app.update(Message::Windowed(
        id,
        WindowChange::Resized(Size::new(640.0, 360.0)),
    ));
    let _ = app.update(Message::WindowCloseRequested(main));
    assert!(app.exiting());
    let (later, _player, _main) = app_of(project, &path, host);
    assert_eq!(
        later.editor.place.size(PopOut::SampleEditor),
        Size::new(640.0, 360.0)
    );
    assert_eq!(later.editor.place.position(), Some(Point::new(30.0, 40.0)));
    fs::remove_dir_all(&dir).expect("removed");
}

// It closes when its channel goes (the sampler deleted; the audio channel's delete is refused
// while it has clips) and when another document comes (File → New).
#[test]
fn the_sample_editor_closes_when_its_channel_goes() {
    let (mut app, _player, _main) = app_on("p30_undo.json");
    let _ = open(&mut app, 1);
    let _ = app.update(Message::Channel(crate::app::ChannelCommand::Delete(
        ChannelId(1),
    )));
    assert_eq!(
        shown(&app),
        (false, false),
        "its channel deleted: {:?}",
        app.error
    );
    let _ = app.update(Message::Undo);
    let _ = open(&mut app, 1);
    let _ = app.update(Message::File(FileMessage::New));
    assert_eq!(shown(&app), (false, false), "another document");
}

// gen_p30's "editor" crop: frames 1000 to 2000 selected on p30_undo's audio channel and
// cropped through the window is one undo step ("Crop") to the document the generator writes:
// the channel's list that one crop, its clip at 48000 moved to 1000 and the stretched one
// (30000 of 108000) to 1500 of 1500 frames. The window then shows 1000 frames, the bits of
// `apply` over the file, whose SHA-256 the generator states; undo gives the file's bytes and
// frames back exactly, redo the crop's. On the sampler, the same crop moves nothing.
#[test]
fn a_selection_cropped_through_the_window_is_one_step_moving_the_clips() {
    let want = expected();
    for channel in ["2", "1"] {
        let case = &want["editor"]["crop"][channel];
        let (mut app, _player, _main) = app_on(case["fixture"].as_str().expect("fixture"));
        let before = saved(&app);
        let id: u32 = channel.parse().expect("an id");
        let _ = open(&mut app, id);
        let file = view(&app);
        let range = case["selection"].as_array().expect("a selection");
        let (from, to) = (
            range[0].as_u64().expect("from"),
            range[1].as_u64().expect("to"),
        );
        send(&mut app, M::Select { from, to });
        send(&mut app, M::Op(EditorOp::Crop));
        assert_eq!(
            saved(&app),
            case["after"].as_str().expect("after"),
            "{channel}"
        );
        assert_eq!(app.session.history().undo_len(), 1, "one step");
        assert_eq!(app.session.history().undo_name(), Some("Crop"));
        let shown = &app.session.project().channels[&ChannelId(id)];
        assert_eq!(shown.edits.ops, [op_of(&case["op"])]);
        let offsets: Vec<u64> = app
            .session
            .project()
            .playlist
            .clips
            .values()
            .filter_map(|clip| match clip.item {
                ClipItem::Audio {
                    channel,
                    frame_offset,
                    ..
                } if channel == ChannelId(id) => Some(frame_offset),
                _ => None,
            })
            .collect();
        let want_offsets: Vec<u64> = case["frame_offsets"]
            .as_array()
            .expect("offsets")
            .iter()
            .map(|offset| offset.as_u64().expect("an offset"))
            .collect();
        assert_eq!(offsets, want_offsets, "{channel}");
        let cropped = view(&app);
        assert_eq!(
            cropped.len() as u64,
            case["frames"].as_u64().expect("frames")
        );
        assert_eq!(sha(&cropped), case["sha256"].as_str().expect("sha256"));
        assert_eq!(cropped, played(&app).samples(), "the bits of apply");
        assert_eq!(selection(&app), None, "a crop leaves no selection");
        let _ = app.update(Message::Undo);
        assert_eq!(saved(&app), before, "undone: the bytes as before");
        assert_eq!(view(&app), file, "and the file's frames");
        let _ = app.update(Message::Redo);
        assert_eq!(saved(&app), case["after"].as_str().expect("after"));
        assert_eq!(view(&app), cropped);
    }
}

// gen_p30's "undo" steps, each through the window's own controls: a selection (or none, for an
// op over the whole sound), then the op's button (Gain by its readout's drag, 10 hundredths of
// a dB a pixel: -300 is 30 px down, +600 60 px up). Each is one undo step, named as the
// generator names it, to the document it writes; the window shows the bits of `apply` after
// each. Undone one by one, each document before comes back byte for byte, the frames with it;
// redone, the last.
#[test]
fn every_op_through_the_window_is_one_undo_step_to_the_generators_document() {
    let want = expected();
    let undo = &want["undo"];
    let (mut app, _player, _main) = app_on(undo["fixture"].as_str().expect("fixture"));
    assert_eq!(
        want["editor"]["gain_per_pixel"].as_f64(),
        Some(f64::from(super::GAIN_PER_PIXEL))
    );
    let mut documents = vec![saved(&app)];
    let steps = undo["steps"].as_array().expect("steps");
    for (index, step) in steps.iter().enumerate() {
        let channel = step["channel"].as_u64().expect("channel") as u32;
        let id = open(&mut app, channel);
        let op = op_of(&step["op"]);
        let frames = step["frames"].as_u64().expect("frames");
        assert_eq!(
            view(&app).len() as u64,
            frames,
            "step {index}: the sound before"
        );
        let (from, to) = op.span();
        if (from, to) == (0, frames) {
            if selection(&app).is_some() {
                let _ = app.update(Message::Escape(id));
            }
        } else {
            send(&mut app, M::Select { from, to });
            assert_eq!(selection(&app), Some((from, to)));
        }
        match op {
            SoundOp::Gain { centi_db, .. } => {
                send(&mut app, M::GainPressed);
                send(&mut app, M::GainMoved(300.0));
                send(&mut app, M::GainMoved(300.0 + centi_db as f32 / 10.0));
                assert_eq!(
                    app.sample_editor.as_ref().map(|open| open.gain),
                    Some(centi_db)
                );
                send(&mut app, M::GainReleased);
            }
            other => {
                let button = match other {
                    SoundOp::Crop { .. } => EditorOp::Crop,
                    SoundOp::Delete { .. } => EditorOp::Delete,
                    SoundOp::Silence { .. } => EditorOp::Silence,
                    SoundOp::FadeIn { .. } => EditorOp::FadeIn,
                    SoundOp::FadeOut { .. } => EditorOp::FadeOut,
                    SoundOp::Normalize { .. } => EditorOp::Normalize,
                    SoundOp::Reverse { .. } => EditorOp::Reverse,
                    SoundOp::Gain { .. } => unreachable!(),
                };
                send(&mut app, M::Op(button));
            }
        }
        let after = step["after"].as_str().expect("after");
        assert_eq!(saved(&app), after, "step {index}: {op:?}");
        assert_eq!(app.session.history().undo_len(), index + 1, "one step each");
        assert_eq!(
            app.session.history().undo_name(),
            step["name"].as_str(),
            "step {index}"
        );
        assert_eq!(
            view(&app),
            played(&app).samples(),
            "step {index}: the bits of apply"
        );
        documents.push(after.to_owned());
    }
    for index in (0..steps.len()).rev() {
        let _ = app.update(Message::Undo);
        assert_eq!(saved(&app), documents[index], "undone to {index}");
        assert_eq!(
            view(&app),
            played(&app).samples(),
            "undone to {index}: the frames"
        );
    }
    for _ in steps {
        let _ = app.update(Message::Redo);
    }
    assert_eq!(&saved(&app), documents.last().expect("the last"));
}

/// A sampler on a sound of `values` (mono, 44.1 kHz) written to `dir`, in p30_undo's project.
fn app_on_values(dir: &Path, values: &[f32]) -> (App, Player, window::Id) {
    let file = dir.join("sound.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&file, spec).expect("a WAV");
    for &value in values {
        writer.write_sample(value).expect("written");
    }
    writer.finalize().expect("finished");
    let path = fixtures().join("p30_undo.json");
    let mut project = project_file::open(&path).expect("opens").project;
    let sampler = project
        .channels
        .get_mut(&ChannelId(1))
        .expect("the sampler");
    sampler.sample = file;
    sampler.edits = SoundEdits::default();
    app_of(project, &path, Host::offline())
}

// A drag selects between its press and its release, each edge snapped to the nearest zero
// crossing within 10 ms (441 frames at 44.1 kHz) while Snap to zero is on: gen_p30's triangle
// (3, 2, 1, 0, -1, ... quartered; zeros at 3, 9 and 15), 18 frames at 16 px a frame (the
// nearest zoom: they fill 288 of the 876 px), so x 112 is frame 7 and x 80 frame 5. Pressed at 7
// and let go of at 5: 3 to 9, as the generator snaps 7 to 9 and 5 to 3. Snap off: 5 to 7. A
// click puts the cursor there and selects nothing; a second click within 400 ms selects it
// all; Shift+click at frame 15 stretches 5..7 to 5..15 (its far edge kept).
#[test]
fn a_drag_selects_and_snaps_its_edges_to_the_zero_crossings() {
    let want = expected();
    let cases = want["zero_crossings"].as_array().expect("cases");
    let triangle = cases
        .iter()
        .find(|case| case["sound"] == "triangle" && case["reach"] == 441)
        .expect("the triangle");
    let values: Vec<f32> = triangle["values"]
        .as_array()
        .expect("values")
        .iter()
        .map(|value| value.as_f64().expect("a value") as f32)
        .collect();
    let snapped = |press: u64| {
        cases
            .iter()
            .find(|case| {
                case["sound"] == "triangle" && case["press"] == press && case["reach"] == 441
            })
            .and_then(|case| case["snap"].as_u64())
            .expect("a case")
    };
    let dir = temp_dir("snap");
    let (mut app, _player, _main) = app_on_values(&dir, &values);
    let _ = open(&mut app, 1);
    let view = app.sample_editor.as_ref().expect("open").view;
    assert_eq!(
        (view.first, view.per_px, view.width),
        (0.0, 1.0 / 16.0, 876.0)
    );
    let drag = |app: &mut App, from: f32, to: f32| {
        send(app, M::Pressed(from));
        send(app, M::Dragged((from + to) / 2.0));
        send(app, M::Dragged(to));
        send(app, M::Released(to));
    };
    drag(&mut app, 112.0, 80.0);
    assert_eq!(selection(&app), Some((snapped(5), snapped(7))));
    assert_eq!(selection(&app), Some((3, 9)));
    send(&mut app, M::Snap);
    drag(&mut app, 112.0, 80.0);
    assert_eq!(selection(&app), Some((5, 7)), "snap off");
    send(&mut app, M::Pressed(112.0));
    send(&mut app, M::Released(112.0));
    assert_eq!(selection(&app), None, "a click selects nothing");
    assert_eq!(app.sample_editor.as_ref().map(|open| open.cursor), Some(7));
    send(&mut app, M::Pressed(112.0));
    send(&mut app, M::Released(112.0));
    assert_eq!(selection(&app), Some((0, 18)), "a double-click: all of it");
    drag(&mut app, 80.0, 112.0);
    let _ = app.update(Message::ModifiersChanged(Modifiers::SHIFT));
    send(&mut app, M::Pressed(240.0));
    send(&mut app, M::Released(240.0));
    assert_eq!(selection(&app), Some((5, 15)), "Shift+click stretches it");
    let _ = fs::remove_dir_all(&dir);
}

// Zoom and scroll through the window, by hand from the layout: the window 824 px wide leaves
// the waveform 800 (12 px of padding a side), so p30_undo's 48000-frame ramp fits at 60 frames
// a pixel. Ctrl+wheel up at x 200: 30 a pixel from 6000 (frame 12000 kept under x 200); the
// wheel down a notch: an eighth of the 24000 shown later, from 9000; Fit: 0 and 60 again;
// frames 1000..2000 selected and zoomed to: 1.25 a pixel from 1000; the scroll bar to 5000.
#[test]
fn the_wheel_zooms_and_scrolls_the_waveform() {
    let (mut app, _player, _main) = app_on("p30_undo.json");
    let id = open(&mut app, 1);
    let _ = app.update(Message::Windowed(
        id,
        WindowChange::Resized(Size::new(824.0, 440.0)),
    ));
    let at = |app: &App| {
        let view = app.sample_editor.as_ref().expect("open").view;
        (view.first, view.per_px)
    };
    assert_eq!(at(&app), (0.0, 60.0));
    let _ = app.update(Message::ModifiersChanged(Modifiers::CTRL));
    send(
        &mut app,
        M::Wheel {
            x: 200.0,
            across: 0.0,
            up: 1.0,
        },
    );
    assert_eq!(at(&app), (6000.0, 30.0));
    let _ = app.update(Message::ModifiersChanged(Modifiers::empty()));
    send(
        &mut app,
        M::Wheel {
            x: 200.0,
            across: 0.0,
            up: -1.0,
        },
    );
    assert_eq!(at(&app), (9000.0, 30.0));
    send(&mut app, M::Fit);
    assert_eq!(at(&app), (0.0, 60.0));
    send(
        &mut app,
        M::Select {
            from: 1000,
            to: 2000,
        },
    );
    send(&mut app, M::ZoomToSelection);
    assert_eq!(at(&app), (1000.0, 1.25));
    send(
        &mut app,
        M::Bar(crate::ui::scroll::BarMessage::To {
            offset: 5000.0,
            held: true,
        }),
    );
    assert_eq!(at(&app), (5000.0, 1.25));
}

// Play plays the selection alone, as it sounds now, through the Library's preview, the song
// stopped: frames 1000..2000 of the ramp (frame k = k/65536) on both sides, at the preview's
// level, a new channel's step (× 225/512; pin moved from unity): (1000 + k) · 225 / 2^25, exact
// in f32 (1999 · 225 < 2^24), then silence; Stop stops it. Space in the editor's window plays it
// too.
#[test]
fn play_plays_the_selection_alone_through_the_preview() {
    let (mut app, mut player, _main) = app_on("p30_undo.json");
    let id = open(&mut app, 1);
    send(
        &mut app,
        M::Select {
            from: 1000,
            to: 2000,
        },
    );
    send(&mut app, M::Play);
    let mut out = vec![[9.0f32; 2]; 1200];
    player.process(&mut out);
    let want: Vec<[f32; 2]> = (0..1200)
        .map(|k| {
            let value = if k < 1000 {
                (1000 + k) as f32 * 225.0 / 33_554_432.0
            } else {
                0.0
            };
            [value, value]
        })
        .collect();
    assert_eq!(out, want);
    send(
        &mut app,
        M::Select {
            from: 0,
            to: 48_000,
        },
    );
    send(&mut app, M::Play);
    player.process(&mut out[..10]);
    assert_ne!(out[5], [0.0; 2], "playing");
    send(&mut app, M::Stop);
    player.process(&mut out);
    assert!(out.iter().all(|&frame| frame == [0.0; 2]), "stopped");
    key(
        &mut app,
        id,
        Key::Named(Named::Space),
        Some(Code::Space),
        Modifiers::empty(),
    );
    player.process(&mut out[..4]);
    // Frame 1 of the ramp, 1/65536, at the preview's level: 225 / 2^25.
    assert_eq!(
        out[1],
        [225.0 / 33_554_432.0; 2],
        "Space plays it from its start"
    );
    assert!(!app.transport_on, "the song stays stopped");
}

// The window's own keys: Ctrl+A selects the whole sound, Delete deletes the selection (one
// step, "Delete part"); the same Delete in the main window is the main window's.
#[test]
fn delete_and_select_all_act_on_the_editor_in_its_window() {
    let (mut app, _player, main) = app_on("p30_undo.json");
    let id = open(&mut app, 1);
    key(
        &mut app,
        id,
        Key::Character("a".into()),
        Some(Code::KeyA),
        Modifiers::CTRL,
    );
    assert_eq!(selection(&app), Some((0, 48_000)));
    send(&mut app, M::Select { from: 100, to: 200 });
    key(
        &mut app,
        main,
        Key::Named(Named::Delete),
        None,
        Modifiers::empty(),
    );
    assert_eq!(
        app.session.history().undo_len(),
        0,
        "the main window's Delete"
    );
    key(
        &mut app,
        id,
        Key::Named(Named::Delete),
        None,
        Modifiers::empty(),
    );
    assert_eq!(app.session.history().undo_name(), Some("Delete part"));
    assert_eq!(
        app.session.project().channels[&ChannelId(1)].edits.ops,
        [SoundOp::Delete { from: 100, to: 200 }]
    );
    assert_eq!(view(&app).len(), 47_900);
}

/// A file's SHA-256 and time: what "never written" is checked by.
fn identity(path: &Path) -> (String, std::time::SystemTime) {
    let bytes = fs::read(path).expect("reads");
    let hash = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let time = fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .expect("a time");
    (hash, time)
}

/// One bar of `project` rendered by the window's own `--play-to` path, as its WAV's bytes.
fn rendered(project: &Path, out: &Path) -> Vec<u8> {
    let request = crate::play_to::PlayTo {
        out: out.to_path_buf(),
        bars: 1,
        song: true,
        bits: None,
        record: None,
        record_notes: false,
        quantize: true,
        count_in: true,
        save_to: None,
        load_preset: None,
        stream_threshold: None,
        midi_events: None,
        cache_dir: None,
        vst3_presets: Vec::new(),
        dump_notes_at: None,
        midi_out_log: None,
    };
    crate::play_to::run(project, &request, None).expect("renders");
    fs::read(out).expect("written")
}

// Save as new file: a copy of p30_undo beside its sounds; the audio channel's sound cropped to
// 1000..2000 and faded in, saved: "samples/ramp72000 (edited).wav" beside the project (where
// takes go), a 32-bit float mono WAV at 44.1 kHz holding exactly the frames shown, the notice
// naming it; saved again: "(edited 2)". The sound files' bytes and times never change, through
// every op and save. The project with its edits renders (song, a bar) the bytes of the same
// project playing the saved file with no edits. A file the project reads is refused as a
// target, and stays as it was.
#[test]
fn save_as_new_file_writes_the_sound_as_it_plays() {
    let dir = temp_dir("save");
    fs::create_dir_all(dir.join("p30_sound")).expect("a folder");
    for sound in ["ramp48000.wav", "ramp72000.wav"] {
        fs::copy(
            fixtures().join("p30_sound").join(sound),
            dir.join("p30_sound").join(sound),
        )
        .expect("copied");
    }
    let path = dir.join("p30_undo.json");
    fs::copy(fixtures().join("p30_undo.json"), &path).expect("copied");
    let project = project_file::open(&path).expect("opens").project;
    let (mut app, _player, _main) = app_of(project, &path, Host::offline());
    let sounds = [
        dir.join("p30_sound/ramp48000.wav"),
        dir.join("p30_sound/ramp72000.wav"),
    ];
    let before: Vec<_> = sounds.iter().map(|sound| identity(sound)).collect();
    let unchanged = |what: &str| {
        let now: Vec<_> = sounds.iter().map(|sound| identity(sound)).collect();
        assert_eq!(now, before, "a sound file was written: {what}");
    };
    let _ = open(&mut app, 2);
    send(
        &mut app,
        M::Select {
            from: 1000,
            to: 2000,
        },
    );
    send(&mut app, M::Op(EditorOp::Crop));
    unchanged("crop");
    send(&mut app, M::Select { from: 0, to: 300 });
    send(&mut app, M::Op(EditorOp::FadeIn));
    unchanged("fade in");
    send(&mut app, M::SaveAs);
    let saved_file = dir.join("samples/ramp72000 (edited).wav");
    assert!(saved_file.is_file(), "{:?}", app.error);
    assert_eq!(
        app.notice.as_deref(),
        Some(
            format!(
                "Saved ramp72000 (edited).wav in {}",
                dir.join("samples").display()
            )
            .as_str()
        )
    );
    unchanged("save");
    let mut reader = hound::WavReader::open(&saved_file).expect("a WAV");
    let spec = reader.spec();
    assert_eq!(
        (spec.channels, spec.sample_rate, spec.bits_per_sample),
        (1, 44_100, 32)
    );
    assert_eq!(spec.sample_format, hound::SampleFormat::Float);
    let written: Vec<f32> = reader
        .samples::<f32>()
        .collect::<Result<_, _>>()
        .expect("decodes");
    assert_eq!(written, view(&app), "exactly the frames shown");
    assert_eq!(written.len(), 1000);
    send(&mut app, M::SaveAs);
    assert!(dir.join("samples/ramp72000 (edited 2).wav").is_file());
    unchanged("save again");

    let edited = dir.join("edited.json");
    fs::write(&edited, saved(&app) + "\n").expect("written");
    let mut swapped = app.session.project().clone();
    let channel = swapped
        .channels
        .get_mut(&ChannelId(2))
        .expect("the audio channel");
    channel.sample = PathBuf::from("samples/ramp72000 (edited).wav");
    channel.edits = SoundEdits::default();
    let plain = dir.join("plain.json");
    fs::write(&plain, swapped.to_json().expect("writes") + "\n").expect("written");
    let with_edits = rendered(&edited, &dir.join("edited.wav"));
    let with_file = rendered(&plain, &dir.join("plain.wav"));
    assert_eq!(
        with_edits, with_file,
        "the saved file plays as the edits do"
    );
    assert!(with_edits.len() > 44);
    unchanged("renders");

    let input = dir.join("p30_sound/ramp72000.wav");
    let refused = app
        .save_job(input.clone(), dir.join("p30_sound"))
        .map(|_| ())
        .expect_err("an input file");
    assert!(refused.contains("input file"), "{refused}");
    unchanged("a refused save");
    let _ = fs::remove_dir_all(&dir);
}

/// Frame `k` of gen_p30's ten-minute sound ("long"): a sawtooth of `period` frames, its right
/// side its left halved and negated.
fn long_frame(k: u64, period: u64) -> [f32; 2] {
    let left = ((k % period) as f64 - (period / 2) as f64) / period as f64;
    [left as f32, (-left / 2.0) as f32]
}

// The ten-minute case's bound: the editor holds one buffer of the sound and its peaks. Ten minutes of
// stereo at 48 kHz (gen_p30's "long", its two ops), opened in the window: what it holds is
// 230,400,000 bytes of frames and 1,800,000 of peaks (the generator's figures), and what
// opening it left on the heap is that and under 64 KiB more. One op more (Gain over the whole
// sound) is applied where the frames are: it holds the same, and the op takes nothing more from
// the heap. The most opening it held on the way is printed, for the performance figures.
/// gen_p30's ten-minute sound ("long") written into the temp folder `name`, beside a copy of
/// p30_long.json with its clip taken out (the session leaves the sound to the editor: a clip
/// would make it for playback), and an app on that project: the app, its player, the folder
/// and the sound's frames.
fn ten_minutes(name: &str) -> (App, Player, PathBuf, u64) {
    let frames = expected()["long"]["frames"].as_u64().expect("frames");
    long_sound(name, frames)
}

/// As [`ten_minutes`], the sound's first `frames` frames.
fn long_sound(name: &str, frames: u64) -> (App, Player, PathBuf, u64) {
    let want = expected();
    let long = &want["long"];
    let dir = temp_dir(name);
    let period = long["sawtooth"].as_u64().expect("period");
    let rate = long["rate"].as_u64().expect("rate") as u32;
    let sound = dir.join(long["sound"].as_str().expect("sound"));
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&sound, spec).expect("a WAV");
    for k in 0..frames {
        for value in long_frame(k, period) {
            writer.write_sample(value).expect("written");
        }
    }
    writer.finalize().expect("finished");
    let path = dir.join("p30_long.json");
    fs::copy(fixtures().join("p30_long.json"), &path).expect("copied");
    let mut project = project_file::open(&path).expect("opens").project;
    project.playlist.clips.clear();
    let (app, player, _main) = app_of(project, &path, Host::offline());
    (app, player, dir, frames)
}

#[test]
fn the_editor_holds_one_buffer_and_its_peaks_of_ten_minutes() {
    let want = expected();
    let held_answer = &want["editor"]["long"];
    let (mut app, _player, dir, frames) = ten_minutes("long");
    let (held, most) = heap_bytes_during(|| {
        let _ = app.update(Message::OpenSampleEditor(ChannelId(1)));
    });
    let open = app.sample_editor.as_ref().expect("open");
    let sound = open.sound.as_ref().expect("made");
    assert_eq!(sound.frames(), frames);
    let buffer = held_answer["buffer_bytes"].as_u64().expect("bytes") as usize;
    let peaks = held_answer["peaks_bytes"].as_u64().expect("bytes") as usize;
    assert_eq!(
        sound.held_bytes(),
        buffer + peaks,
        "one buffer and its peaks"
    );
    let held = usize::try_from(held).expect("held");
    assert!(
        (buffer + peaks..buffer + peaks + 65_536).contains(&held),
        "opening left {held} bytes held"
    );
    println!("ten minutes in the editor: {held} bytes held, {most} at the most while opening");
    let (op_held, op_most) = heap_bytes_during(|| {
        let open = app.sample_editor.as_mut().expect("open");
        let sound = open.sound.as_mut().expect("made");
        sound.append(SoundOp::Gain {
            from: 0,
            to: frames,
            centi_db: 300,
        });
    });
    let sound = app
        .sample_editor
        .as_ref()
        .and_then(|open| open.sound.as_ref());
    assert_eq!(sound.map(|sound| sound.held_bytes()), Some(buffer + peaks));
    assert!(
        op_most < 65_536,
        "an op in place took {op_most} bytes ({op_held} held)"
    );
    let _ = fs::remove_dir_all(&dir);
}

// The engine's no-heap test through the window: the song playing p30_undo's clips, the editor
// open, a crop of the audio channel's sound, a fade in of the sampler's, an undo and Play of a
// selection, each between two of the player's calls; the player's 300 calls touch the heap not
// once, and every edit sent a plan.
#[test]
fn the_player_touches_no_heap_while_the_editor_edits() {
    let control = heap_calls_during(|| drop(std::hint::black_box(vec![0u8; 64])));
    assert!(control > 0, "the counting allocator is not counting");
    let (mut app, mut player, _main) = app_on("p30_undo.json");
    let _ = app.update(Message::ModeSelected(PlayMode::Song));
    let _ = app.update(Message::Play);
    let _ = open(&mut app, 2);
    let plans = app.session.plans_sent();
    let mut out = vec![[0.0f32; 2]; 512];
    let mut calls = 0;
    for call in 0..300 {
        match call {
            30 => {
                send(
                    &mut app,
                    M::Select {
                        from: 1000,
                        to: 40_000,
                    },
                );
                send(&mut app, M::Op(EditorOp::Crop));
            }
            90 => {
                let _ = open(&mut app, 1);
                send(&mut app, M::Select { from: 0, to: 4800 });
                send(&mut app, M::Op(EditorOp::FadeIn));
            }
            150 => {
                let _ = app.update(Message::Undo);
            }
            210 => send(&mut app, M::Play),
            _ => {}
        }
        app.session.flush();
        calls += heap_calls_during(|| player.process(&mut out));
    }
    assert_eq!(calls, 0, "heap calls in Player::process");
    assert!(
        app.session.plans_sent() >= plans + 3,
        "every edit sent a plan"
    );
    assert_eq!(app.session.history().undo_len(), 1);
    assert_eq!(selection(&app), Some((0, 4800)), "Play kept the selection");
}

/// The point of `points` where the cursor, moved there through `window`'s widgets, comes over
/// `target` (its control says so to the hint bar): how a test finds a button no layout
/// constant places.
fn find_hover(
    window: &mut Window,
    app: &mut App,
    target: &Hover,
    points: impl IntoIterator<Item = Point>,
) -> Option<Point> {
    points.into_iter().find(|&at| {
        let moved = window.mouse(
            app,
            iced::mouse::Event::CursorMoved { position: at },
            iced::mouse::Cursor::Available(at),
        );
        moved.iter().any(
            |message| matches!(message, Message::Hover(HoverMessage::Over(over)) if over == target),
        )
    })
}

/// The top of the playlist's tracks in the main window: under the toolbar, the playlist's
/// header and its ruler.
const TRACKS_TOP: f32 = TOOLBAR_HEIGHT + HEADER_HEIGHT + PLAYLIST_RULER;

// The doors, through the widgets a press reaches. p30_undo with the playlist alone in a 1000 x
// 560 window (as the drop tests lay it out: a bar 64 px from x 120, a row every 51 px in the
// 50 px lanes its 8 tracks are fitted to, so clip 2 is read at 51 + 30 = 81; every 48 px in 47
// px lanes before, read at 78, and every 65 in 64 px ones, at 95; the
// clip's title the top 10 px of its lane): a double-click on clip 1's body (track 1, x 120..184)
// opens the editor on its channel, Long, and the clip's properties strip beside it (both, by
// default). Its window, a bar at 120 BPM and 44.1 kHz (88200 frames) from frame 48000,
// reaches past the 72000-frame sound: 48000..72000 is bracketed and shown across the window
// (876 px). A wheel turn up over the waveform, through the editor's own widgets, scrolls it an
// eighth earlier: 45000. The stretched clip 2 (track 2, its 108000 frames from 30000 over the
// sound's 72000) retargets the bracket to 20000..72000. Edit sample… in a channel's
// right-click menu (rows of a sampler with a file and of the audio channel, none for a sampler
// without one) and in the instrument window's footer (found by the hint its button gives) open
// it on that channel with no bracket. The clip's hint names the editor.
#[test]
fn the_doors_open_the_editor_from_a_clip_the_rack_menu_and_the_instrument_window() {
    let path = fixtures().join("p30_undo.json");
    let mut project = project_file::open(&path).expect("opens").project;
    project
        .channels
        .insert(ChannelId(3), Channel::sampler("Empty", ""));
    project.next_channel_id = ChannelId(4);
    let (mut app, _player, _main) = app_of(project, &path, Host::offline());
    let _ = app.update(Message::TogglePanel(Panel::Playlist));
    let _ = app.update(Message::TogglePanel(Panel::Rack));
    let _ = app.update(Message::WindowResized(Size::new(1000.0, 560.0)));
    app.hints_flag = Some(false);
    let mut window = Window::new(&app);
    let _ = window.mouse(
        &mut app,
        iced::mouse::Event::CursorLeft,
        iced::mouse::Cursor::Unavailable,
    );
    assert_eq!(app.arranger.grid.lane, 50.0);
    let clip_1 = Point::new(150.0, TRACKS_TOP + 30.0);
    let _ = window.click(&mut app, clip_1);
    assert_eq!(shown(&app), (false, false), "one click selects");
    let _ = window.click(&mut app, clip_1);
    assert_eq!(
        app.sample_editor_on(),
        Some(ChannelId(2)),
        "{:?}",
        app.error
    );
    assert!(app.editor.window.is_some());
    assert_eq!(app.arranger.properties, Some(ClipId(1)), "and the strip");
    let bracket = |app: &App| app.clip_window().map(|part| (part.from, part.to));
    assert_eq!(bracket(&app), Some((48_000, 72_000)));
    let view_of = |app: &App| app.sample_editor.as_ref().expect("open").view;
    let shown_view = view_of(&app);
    assert!((shown_view.first - 48_000.0).abs() < 1e-6, "{shown_view:?}");
    assert!(
        (shown_view.shown() - 24_000.0).abs() < 1e-6,
        "{shown_view:?}"
    );
    let editor = app.editor.window.expect("its window");
    let mut widgets = Window::pop_out(&app, editor, WINDOW_SIZE);
    let _ = widgets.wheel(&mut app, Point::new(450.0, 250.0), 1.0);
    assert!(
        (view_of(&app).first - 45_000.0).abs() < 1e-6,
        "{:?}",
        view_of(&app)
    );
    let clip_2 = Point::new(150.0, TRACKS_TOP + 51.0 + 30.0);
    let _ = window.click(&mut app, clip_2);
    let _ = window.click(&mut app, clip_2);
    assert_eq!(app.editor.window, Some(editor), "the same window");
    assert_eq!(bracket(&app), Some((20_000, 72_000)));
    let context = app.hint_context();
    let words = hint::words(
        &Hover::Clip {
            clip: ClipId(1),
            part: ClipPart::Body,
        },
        &context,
    );
    assert!(words.contains("double-click: the sample editor"), "{words}");

    let (mut app, _player, _main) = app_of(
        {
            let mut project = project_file::open(&path).expect("opens").project;
            project
                .channels
                .insert(ChannelId(3), Channel::sampler("Empty", ""));
            project.next_channel_id = ChannelId(4);
            project
        },
        &path,
        Host::offline(),
    );
    for (channel, offered) in [(1, true), (2, true), (3, false)] {
        app.open_channel_menu(ChannelId(channel));
        let rows: Vec<ChannelRow> = app
            .channel_menu_rows()
            .into_iter()
            .map(|row| row.0)
            .collect();
        assert_eq!(rows.contains(&ChannelRow::EditSample), offered, "{channel}");
    }
    let message = channel_menu_row(&mut app, ChannelId(1), ChannelRow::EditSample);
    let _ = app.update(message);
    assert_eq!(
        app.sample_editor_on(),
        Some(ChannelId(1)),
        "the rack's menu"
    );
    assert_eq!(app.clip_window(), None, "no clip bracketed");
    send(&mut app, M::Close);

    let _ = app.update(Message::OpenInstrument(ChannelId(2)));
    let id = app.instrument_window.expect("the instrument window");
    let mut widgets = Window::pop_out(&app, id, INSTRUMENT_WINDOW);
    let right = INSTRUMENT_WINDOW.width - 20.0;
    let footer = find_hover(
        &mut widgets,
        &mut app,
        &Hover::Sound(SoundPart::Close),
        (0..INSTRUMENT_WINDOW.height as u32).map(|y| Point::new(right, y as f32)),
    )
    .expect("the footer's Close");
    let edit = find_hover(
        &mut widgets,
        &mut app,
        &Hover::Sound(SoundPart::EditSample),
        (0..right as u32)
            .rev()
            .map(|x| Point::new(x as f32, footer.y)),
    )
    .expect("Edit sample… left of Close");
    let _ = widgets.click(&mut app, edit);
    assert_eq!(app.sample_editor_on(), Some(ChannelId(2)), "its footer");
    assert_eq!(app.clip_window(), None);
    send(&mut app, M::Close);

    // A scripted run's --open-sample-editor clip:1 with a selection: opened as the clip's
    // double-click opens it, the clip's window shown, the part selected in it.
    let _ = app.open_sample_editor_at_start(crate::args::EditorAtStart {
        on: crate::args::EditorOn::Clip(1),
        select: Some((50_000, 60_000)),
        size: None,
    });
    assert_eq!(app.sample_editor_on(), Some(ChannelId(2)));
    assert_eq!(bracket(&app), Some((48_000, 72_000)));
    assert_eq!(selection(&app), Some((50_000, 60_000)));
    assert!(
        (view_of(&app).first - 48_000.0).abs() < 1e-6,
        "{:?}",
        view_of(&app)
    );
}

// Every reader of a sound's length reads the edited one, against gen_p30's "editor" crop of
// frames 1000 to 2000 on p30_undo's audio channel (1000 frames left, the stretched clip 1500
// frames over them): the playlist's look of the sound (its waveform and the length its clips'
// titles and the strip read) is the peaks of the cropped frames, made at once from the
// editor's own while it shows them, and made from the file through the list when the project
// is opened with the edits; the properties strip of the stretched clip says 1500 / 1000 =
// 150 %, as it said 108000 / 72000 before; Resample chosen on the unstretched clip fits it to
// the cropped 1000 frames, not the file's 72000. Undone, the file's own look is back, 72000.
#[test]
fn every_length_the_playlist_reads_is_the_edited_sounds() {
    use crate::ui::arranger::PlaylistMessage;
    use crate::ui::clips::{self, FileLook};
    use crate::ui::playlist::ClipProperties;
    use dawsome_engine::project::StretchMode;
    use dawsome_media::Peaks;
    let want = expected();
    let case = &want["editor"]["crop"]["2"];
    let frames = case["frames"].as_u64().expect("frames");
    let stretched = case["stretched"][0].as_u64().expect("stretched");
    let (mut app, _player, _main) = app_on("p30_undo.json");
    let look = |app: &App| {
        let channel = &app.session.project().channels[&ChannelId(2)];
        match clips::look_of(&app.looks.files, channel) {
            Some(FileLook::Ready(peaks, _)) => Some(peaks.clone()),
            _ => None,
        }
    };
    assert_eq!(look(&app).map(|peaks| peaks.frames), Some(72_000));
    let _ = open(&mut app, 2);
    send(
        &mut app,
        M::Select {
            from: 1000,
            to: 2000,
        },
    );
    send(&mut app, M::Op(EditorOp::Crop));
    assert_eq!(saved(&app), case["after"].as_str().expect("after"));
    let cropped = look(&app).expect("made at once from the editor's");
    assert_eq!(cropped.frames, frames);
    assert_eq!(cropped, Peaks::of(&played(&app)), "the peaks of what plays");
    assert_eq!(
        (stretched * 100 / frames, stretched * 100 % frames),
        (150, 0)
    );
    app.arranger.properties = Some(ClipId(2));
    assert_eq!(
        app.clip_properties(),
        Some(ClipProperties {
            mode: Some(StretchMode::Resample),
            pitch: 0,
            percent: Some(150),
            warp: false,
        })
    );
    app.arranger.properties = Some(ClipId(1));
    let _ = app.update(Message::Playlist(PlaylistMessage::ClipMode(Some(
        StretchMode::Resample,
    ))));
    let fitted = match app.session.project().playlist.clips[&ClipId(1)].item {
        ClipItem::Audio { stretch, .. } => stretch.map(|stretch| stretch.frames),
        _ => None,
    };
    assert_eq!(fitted, Some(frames), "{:?}", app.notice);
    let _ = app.update(Message::Undo);
    let _ = app.update(Message::Undo);
    assert_eq!(look(&app).map(|peaks| peaks.frames), Some(72_000), "undone");

    // Opened with the edits, no editor: made from the file through the list.
    let project = Project::load_json(case["after"].as_str().expect("after")).expect("loads");
    let (app, _player, _main) = app_of(project, &fixtures().join("p30_undo.json"), Host::offline());
    let made = look(&app).expect("made from the file");
    assert_eq!(made.frames, frames);
    assert_eq!(made, cropped);
}

// The editor's peaks show at once, but the onsets of the sound it shows (the marks on its
// clips) are found on a worker, as a loaded file's are: the window's thread never pays for
// them (ten minutes of stereo took 96 ms there in a release build, with a 230 MB copy). Right
// after a crop with the app's work in the background they are not there yet; then they are
// the onsets of what plays.
#[test]
fn the_editors_sound_finds_its_onsets_on_a_worker() {
    use crate::app::MediaMessage;
    use crate::ui::clips::{self, FileLook};
    use std::time::{Duration, Instant};
    let (mut app, _player, _main) = app_on("p30_undo.json");
    let _ = open(&mut app, 2);
    app.host.background = true;
    send(
        &mut app,
        M::Select {
            from: 1000,
            to: 2000,
        },
    );
    send(&mut app, M::Op(EditorOp::Crop));
    let onsets = |app: &App| {
        let channel = &app.session.project().channels[&ChannelId(2)];
        match clips::look_of(&app.looks.files, channel) {
            Some(FileLook::Ready(_, marks)) => Some(marks.as_ref().map(|m| m.onsets.clone())),
            _ => None,
        }
    };
    assert_eq!(
        onsets(&app),
        Some(None),
        "the peaks at once, the onsets not yet"
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while onsets(&app) == Some(None) {
        assert!(Instant::now() < deadline, "the worker's onsets never came");
        std::thread::sleep(Duration::from_millis(5));
        let _ = app.update(Message::Media(MediaMessage::Tick));
    }
    let found = dawsome_media::onsets::of(&played(&app));
    assert_eq!(onsets(&app), Some(Some(found)));
}

// gen_p30's "stale": the editor's crop of p30_undo's audio channel, its list's source the
// 72000 frames at 44.1 kHz the crop found. On its own file the editor says nothing; with the
// file swapped for the 48000-frame ramp it says the file changed, and the crop still applies,
// by frame, to what the file holds now (1000 frames, the first 1000/65536), an op more too.
// A list written before sources were kept (p30_crop.json's) never says so.
#[test]
fn a_file_changed_since_its_edits_is_said_and_the_edits_still_apply() {
    let want = expected();
    let stale = &want["stale"];
    let channel = ChannelId(stale["channel"].as_u64().expect("channel") as u32);
    let mut project = Project::load_json(stale["after"].as_str().expect("after")).expect("loads");
    let found = project.channels[&channel].edits.source;
    assert_eq!(
        found.map(|source| (u64::from(source.rate), source.frames)),
        Some((
            stale["source"]["rate"].as_u64().expect("rate"),
            stale["source"]["frames"].as_u64().expect("frames")
        ))
    );
    let path = fixtures().join("p30_undo.json");
    let (mut app, _player, _main) = app_of(project.clone(), &path, Host::offline());
    let _ = open(&mut app, channel.0);
    assert!(!app.editor_file_changed(), "its own file");
    project
        .channels
        .get_mut(&channel)
        .expect("the audio channel")
        .sample = PathBuf::from(stale["sample"].as_str().expect("sample"));
    let (mut app, _player, _main) = app_of(project, &path, Host::offline());
    let _ = open(&mut app, channel.0);
    assert!(app.editor_file_changed(), "another length");
    let shown = view(&app);
    assert_eq!(
        shown.len() as u64,
        stale["frames"].as_u64().expect("frames")
    );
    assert_eq!(
        f64::from(shown[0]),
        stale["first"][0].as_f64().expect("first")
    );
    assert_eq!(shown, played(&app).samples(), "the crop, by frame");
    send(&mut app, M::Select { from: 0, to: 100 });
    send(&mut app, M::Op(EditorOp::Silence));
    assert_eq!(app.session.history().undo_name(), Some("Silence"));
    assert_eq!(view(&app), played(&app).samples());
    assert!(
        app.editor_file_changed(),
        "said until the edits are taken back"
    );
    let (mut app, _player, _main) = app_on("p30_crop.json");
    let _ = open(&mut app, 1);
    assert_eq!(
        app.session.project().channels[&ChannelId(1)].edits.source,
        None
    );
    assert!(!app.editor_file_changed(), "a list that kept nothing");
}

// Save as new file and Play of the whole ten-minute sound (gen_p30's "long", 230,400,000 bytes
// of frames) leave the window's thread at once while the app runs its work in the background:
// each message takes under 64 KiB of that thread's heap (a copy of the frames on it would take
// 230 MB, twice for Play) and under one tick of the editor's timer (33 ms), the editor dim
// meanwhile (no op runs), "Saving…" on its button. The worker's file lands (a 32-bit float
// stereo WAV at 48 kHz of every frame), and the message its work ends with lights the editor
// again and names the file. Play's copy, once made, plays the sound from its first frame; a
// copy let go of by Stop, or one for another Play, is not played.
#[test]
fn saving_and_playing_ten_minutes_leave_the_window_at_once() {
    use super::{Busy, COPY_INLINE_SECONDS};
    use crate::app::editor_sound::part_of;
    use crate::ui::sample_editor::{save_words, Part, SaveDone};
    use std::time::{Duration, Instant};
    const TICK: Duration = Duration::from_millis(33);
    let (mut app, mut player, dir, frames) = ten_minutes("worker");
    let _ = app.update(Message::OpenSampleEditor(ChannelId(1)));
    app.host.background = true;
    let busy = |app: &App| app.sample_editor.as_ref().and_then(|open| open.busy);
    let timed = |app: &mut App, message: M| {
        let started = Instant::now();
        let (_, most) = heap_bytes_during(|| {
            let _ = app.update(Message::SampleEditor(message));
        });
        (started.elapsed(), most)
    };

    let (took, most) = timed(&mut app, M::SaveAs);
    println!("Save as new file: {took:?}, {most} bytes at the most on the window's thread");
    assert!(
        most < 65_536,
        "the save took {most} bytes on the window's thread"
    );
    assert!(took < TICK, "the save held the window {took:?}");
    assert_eq!(busy(&app), Some(Busy::Saving));
    assert_eq!(save_words(true), "Saving\u{2026}");
    assert!(!app.editor_ready(), "the buttons dim");
    send(&mut app, M::Op(EditorOp::Reverse));
    assert_eq!(app.session.history().undo_len(), 0, "no op while it saves");
    let samples = dir.join("samples");
    let target = samples.join("p30_long (edited).wav");
    let deadline = Instant::now() + Duration::from_secs(300);
    while !target.is_file() {
        assert!(Instant::now() < deadline, "the worker's file never landed");
        std::thread::sleep(Duration::from_millis(50));
    }
    let reader = hound::WavReader::open(&target).expect("a WAV");
    let spec = reader.spec();
    assert_eq!(
        (spec.channels, spec.sample_rate, spec.bits_per_sample),
        (2, 48_000, 32)
    );
    assert_eq!(u64::from(reader.duration()), frames);
    drop(reader);
    send(
        &mut app,
        M::Saved(SaveDone {
            target: target.clone(),
            dir: samples.clone(),
            result: Ok(()),
        }),
    );
    assert_eq!(busy(&app), None);
    assert!(app.editor_ready(), "lit again");
    assert_eq!(
        app.notice.as_deref(),
        Some(format!("Saved p30_long (edited).wav in {}", samples.display()).as_str())
    );

    send(&mut app, M::SelectAll);
    assert!(frames > COPY_INLINE_SECONDS * 48_000);
    let (took, most) = timed(&mut app, M::Play);
    println!("Play: {took:?}, {most} bytes at the most on the window's thread");
    assert!(
        most < 65_536,
        "Play took {most} bytes on the window's thread"
    );
    assert!(took < TICK, "Play held the window {took:?}");
    let Some(Busy::Copying {
        token,
        from,
        frames: copied,
    }) = busy(&app)
    else {
        panic!("Play's copy is made on a worker: {:?}", busy(&app));
    };
    assert_eq!((from, copied), (0, frames));
    assert!(!app.editor_ready());
    let sound = view(&app);
    let part = part_of(&sound, 2, 0, frames);
    send(
        &mut app,
        M::Copied {
            token: token + 1,
            part: Some(Part(part.clone())),
        },
    );
    assert!(busy(&app).is_some(), "another Play's copy waits on");
    send(
        &mut app,
        M::Copied {
            token,
            part: Some(Part(part)),
        },
    );
    assert_eq!(busy(&app), None);
    let mut out = vec![[9.0f32; 2]; 4];
    player.process(&mut out);
    // At the preview's level, a new channel's step: each side times 225/512 (one f32 product,
    // as the player makes it; pin moved from unity).
    let first: Vec<[f32; 2]> = sound
        .chunks(2)
        .take(4)
        .map(|pair| [pair[0] * (225.0 / 512.0), pair[1] * (225.0 / 512.0)])
        .collect();
    assert_eq!(out, first, "plays from its first frame");

    send(&mut app, M::Stop);
    send(
        &mut app,
        M::Select {
            from: 0,
            to: 11 * 48_000,
        },
    );
    let _ = app.update(Message::SampleEditor(M::Play));
    let Some(Busy::Copying { token, .. }) = busy(&app) else {
        panic!("eleven seconds go to a worker: {:?}", busy(&app));
    };
    send(&mut app, M::Stop);
    assert_eq!(busy(&app), None, "Stop lets the copy go");
    let late = part_of(&sound, 2, 0, 11 * 48_000);
    send(
        &mut app,
        M::Copied {
            token,
            part: Some(Part(late)),
        },
    );
    player.process(&mut out);
    assert_eq!(out, [[0.0; 2]; 4], "a copy let go of plays nothing");
    let _ = fs::remove_dir_all(&dir);
}

/// Sends the editor's timer until no sound is being made, as the app's timer does while
/// `editor_ticks` says so.
fn tick_until_made(app: &mut App) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while app.editor_ticks() {
        assert!(
            std::time::Instant::now() < deadline,
            "the sound was never made"
        );
        send(app, M::Tick);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

// A sound made after the editor closed: with the app's work in the background, the editor on
// p30_undo's audio channel closed before its sound was made: the editor's timer runs on until
// the sound lands, which is then let go of (nothing waits in the window: a ten-minute sound
// would be 232 MB held), and the timer stops. Opened, closed and opened again while its sound
// is made, the editor waits for that one: one build, whose 72000 frames it then shows.
#[test]
fn a_sound_made_after_the_editor_closed_is_let_go_of() {
    use std::time::{Duration, Instant};
    let (mut app, _player, _main) = app_on("p30_undo.json");
    app.host.background = true;
    let _ = open(&mut app, 2);
    send(&mut app, M::Close);
    assert_eq!(shown(&app), (false, false));
    assert!(
        app.editor_ticks(),
        "the timer runs while the sound asked for is made"
    );
    tick_until_made(&mut app);
    assert!(
        app.editor.built.1.try_recv().is_err(),
        "a sound waits in the window after the editor closed"
    );
    assert!(!app.editor_ticks(), "the timer stops");

    let _ = open(&mut app, 2);
    send(&mut app, M::Close);
    let _ = open(&mut app, 2);
    // Every sound asked of a worker, taken as it lands (both, were there two: 72000 frames are
    // made in milliseconds), then handed back for the timer to take.
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut landed = Vec::new();
    while landed.is_empty() {
        assert!(Instant::now() < deadline, "the sound was never made");
        landed.extend(app.editor.built.1.try_iter());
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(500));
    landed.extend(app.editor.built.1.try_iter());
    assert_eq!(landed.len(), 1, "one build for the reopened editor");
    for sound in landed {
        app.editor
            .built
            .0
            .send(sound)
            .expect("the window's channel");
    }
    tick_until_made(&mut app);
    assert_eq!(view(&app), played(&app).samples());
    assert_eq!(view(&app).len(), 72_000);
    assert!(!app.editor_ticks());
}

// The app quitting while Save as new file… writes two minutes of stereo (the document clean,
// so the main window's X closes it at once) waits for the write: once the quit is through, the
// samples folder holds the file whole under its name, every frame, and no temporary file.
#[test]
fn a_quit_while_a_sound_saves_waits_for_the_write() {
    use super::Busy;
    let (mut app, _player, dir, frames) = long_sound("quit", 2 * 60 * 48_000);
    let _ = app.update(Message::OpenSampleEditor(ChannelId(1)));
    app.host.background = true;
    send(&mut app, M::SaveAs);
    assert_eq!(
        app.sample_editor.as_ref().and_then(|open| open.busy),
        Some(Busy::Saving)
    );
    let _ = app.update(Message::File(FileMessage::CloseRequested));
    assert!(app.files.exiting, "a clean document closes without asking");
    let samples = dir.join("samples");
    let mut names: Vec<String> = fs::read_dir(&samples)
        .expect("the samples folder")
        .map(|entry| {
            let entry = entry.expect("an entry");
            entry.file_name().to_string_lossy().into_owned()
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["p30_long (edited).wav"],
        "the file whole, nothing else"
    );
    let reader =
        hound::WavReader::open(samples.join("p30_long (edited).wav")).expect("a whole WAV");
    assert_eq!(u64::from(reader.duration()), frames);
    drop(reader);
    let _ = fs::remove_dir_all(&dir);
}

/// Sets the time `path` was last written (a folder's too).
fn set_written(path: &Path, time: std::time::SystemTime) {
    let file = if path.is_dir() {
        open_folder(path)
    } else {
        fs::File::options().write(true).open(path)
    };
    file.and_then(|file| file.set_modified(time))
        .expect("dated");
}

/// A folder opened so its times can be set.
#[cfg(not(windows))]
fn open_folder(path: &Path) -> std::io::Result<fs::File> {
    fs::File::open(path)
}

/// A folder opened so its times can be set: Windows opens a folder only with backup semantics,
/// and sets a time only through a handle that may write attributes (a plain open is refused
/// with "Access is denied").
#[cfg(windows)]
fn open_folder(path: &Path) -> std::io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    fs::File::options()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
}

/// The names in `dir`, sorted.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("a folder")
        .map(|entry| {
            let entry = entry.expect("an entry");
            entry.file_name().to_string_lossy().into_owned()
        })
        .collect();
    names.sort();
    names
}

// What a Save as new file… cut short by more than a quit (the app killed mid-write) left in a
// project's samples folder goes as the project opens, at the app's start and by File → Open:
// files named as the writer names its temporary files ("<name>.wav.<process>-<write>.partial")
// and written over a minute ago. A fresh one (a write under way, maybe another instance's),
// every other name (sounds, another .partial, a process id that is no number, another
// extension, a name after the suffix, no stem) and a folder of such a name stay.
#[test]
fn opening_a_project_sweeps_what_a_killed_save_left() {
    use std::time::{Duration, SystemTime};
    let dir = temp_dir("sweep");
    fs::create_dir_all(dir.join("p30_sound")).expect("a folder");
    for sound in ["ramp48000.wav", "ramp72000.wav"] {
        fs::copy(
            fixtures().join("p30_sound").join(sound),
            dir.join("p30_sound").join(sound),
        )
        .expect("copied");
    }
    let path = dir.join("p30_undo.json");
    fs::copy(fixtures().join("p30_undo.json"), &path).expect("copied");
    let samples = dir.join("samples");
    fs::create_dir_all(&samples).expect("a folder");
    let old = SystemTime::now() - Duration::from_secs(120);
    let stale = "ramp72000 (edited).wav.4242-0.partial";
    let kept = [
        "ramp72000 (edited).wav",
        "take 1.wav",
        "notes.partial",
        "ramp.wav.42a-0.partial",
        "ramp.flac.42-0.partial",
        "ramp.wav.42-0.partial.txt",
        ".wav.42-0.partial",
    ];
    let leave = |name: &str| {
        let file = samples.join(name);
        fs::write(&file, b"RIFF").expect("written");
        set_written(&file, old);
    };
    leave(stale);
    for name in kept {
        leave(name);
    }
    fs::write(
        samples.join("ramp72000 (edited 2).wav.4242-1.partial"),
        b"RIFF",
    )
    .expect("written");
    let folder = samples.join("folder.wav.42-0.partial");
    fs::create_dir_all(&folder).expect("a folder");
    set_written(&folder, old);
    let mut stays: Vec<String> = kept.iter().map(|name| (*name).to_owned()).collect();
    stays.push("ramp72000 (edited 2).wav.4242-1.partial".to_owned());
    stays.push("folder.wav.42-0.partial".to_owned());
    stays.sort();

    let project = project_file::open(&path).expect("opens").project;
    let (mut app, _player, _main) = app_of(project, &path, Host::offline());
    assert_eq!(names_in(&samples), stays, "the app started on the project");
    leave(stale);
    let _ = app.update(Message::File(FileMessage::OpenPicked(Some(path.clone()))));
    assert_eq!(app.error, None);
    assert_eq!(
        names_in(&samples),
        stays,
        "the project opened by File → Open"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ---------- slice markers ----------
//
// On gen_p41's projects: p41_at_markers_stretched.json's audio channel plays gen_p39's "tone",
// 24000 frames of the saw ((k * 7919) % 4096) / 8192 - 0.25 at 48 kHz, slice markers at 6000,
// 12345 and 20000. The saw falls 273/8192 a frame and wraps up every 15 frames, so it rises
// through zero (sum(i - 1) <= 0 <= sum(i)) at 9003, 9018, 9033, 9048, ... (worked out by hand
// from the formula): a marker asked at 9000 snaps 3 frames on to 9003, one at 9041 to 9048
// (7 on, against 8 back to 9033), both within the 96 frames of 2 ms. gen_p38's ramp
// (p41_marked.json: k / 2^18, never below zero) rises through zero nowhere past frame 1, so
// there a marker stays where it is asked. Fitted across the first window's 876 px a frame is
// 24000 / 876 px wide: x 330 is the edge at frame 9041, x 500 at 13699.

/// The slice markers of the channel the editor is on, as the document holds them.
fn slice_markers(app: &App) -> Vec<u64> {
    let channel = app.sample_editor_on().expect("open");
    app.session.project().channels[&channel]
        .edits
        .markers
        .clone()
}

/// The editor's marker row's notice.
fn marker_notice(app: &App) -> Option<String> {
    app.sample_editor.as_ref()?.notice.clone()
}

/// `fixture`'s channel 1 in the editor, its sound made.
fn on_marked(fixture: &str) -> (App, Player, window::Id) {
    let (mut app, player, _main) = app_on(fixture);
    let editor = open(&mut app, 1);
    assert!(app.editor_ready(), "the sound is made");
    (app, player, editor)
}

/// The step just taken is named `name`, an undo gives `before` back byte for byte and a redo
/// the bytes it left.
fn one_named_step(app: &mut App, before: &str, steps: usize, name: &str) {
    let after = saved(app);
    assert_ne!(after, before, "{name}: a change");
    assert_eq!(
        app.session.history().undo_len(),
        steps + 1,
        "{name}: one step"
    );
    assert_eq!(app.session.history().undo_name(), Some(name));
    let _ = app.update(Message::Undo);
    assert_eq!(saved(app), before, "{name}: undone");
    let _ = app.update(Message::Redo);
    assert_eq!(saved(app), after, "{name}: redone");
}

fn m_key(app: &mut App, editor: window::Id, modifiers: Modifiers) {
    let _ = app.update(Message::ModifiersChanged(modifiers));
    key(
        app,
        editor,
        Key::Character("m".into()),
        Some(Code::KeyM),
        modifiers,
    );
    let _ = app.update(Message::ModifiersChanged(Modifiers::empty()));
}

// M adds a slice marker at the selection's start, snapped to the nearest rising crossing
// (9000 -> 9003); Alt+M where it is (9000); each one step named "Add slice marker", undone and
// redone byte for byte. With no selection the cursor is the place (a click at x 500, frame
// 13699, where no rising crossing lies within 2 ms: it stays).
#[test]
fn p41_m_adds_a_slice_marker_at_the_cursor_snapped_to_a_rising_crossing() {
    let (mut app, _player, editor) = on_marked("p41_at_markers_stretched.json");
    send(
        &mut app,
        M::Select {
            from: 9000,
            to: 9100,
        },
    );
    let before = saved(&app);
    m_key(&mut app, editor, Modifiers::empty());
    assert_eq!(slice_markers(&app), [6000, 9003, 12345, 20000]);
    one_named_step(&mut app, &before, 0, "Add slice marker");
    let before = saved(&app);
    m_key(&mut app, editor, Modifiers::ALT);
    assert_eq!(
        slice_markers(&app),
        [6000, 9000, 9003, 12345, 20000],
        "Alt: not snapped"
    );
    one_named_step(&mut app, &before, 1, "Add slice marker");
    send(&mut app, M::Pressed(500.0));
    send(&mut app, M::Released(500.0));
    m_key(&mut app, editor, Modifiers::empty());
    assert!(
        slice_markers(&app).contains(&13699),
        "{:?}",
        slice_markers(&app)
    );
    assert_eq!(marker_notice(&app), None);
}

// A handle dragged to x 330 lands where a new marker would: frame 9041 snapped to 9048, one
// step "Move slice marker"; with Alt held at frame 9041 itself. A press let go of where it went
// down moves nothing and takes no step; a second press soon after on the same handle removes
// it ("Remove slice marker"), as a right press does.
#[test]
fn p41_a_slice_markers_handle_drags_and_a_right_press_or_double_click_removes_it() {
    let (mut app, _player, _editor) = on_marked("p41_at_markers_stretched.json");
    let drag = |app: &mut App, marker: u64, to: f32| {
        send(app, M::MarkerPressed(marker));
        send(app, M::Dragged(200.0));
        send(app, M::Dragged(to));
        send(app, M::Released(to));
    };
    let before = saved(&app);
    drag(&mut app, 12345, 330.0);
    assert_eq!(slice_markers(&app), [6000, 9048, 20000]);
    one_named_step(&mut app, &before, 0, "Move slice marker");
    let before = saved(&app);
    let _ = app.update(Message::ModifiersChanged(Modifiers::ALT));
    drag(&mut app, 9048, 330.0);
    let _ = app.update(Message::ModifiersChanged(Modifiers::empty()));
    assert_eq!(slice_markers(&app), [6000, 9041, 20000], "Alt: not snapped");
    one_named_step(&mut app, &before, 1, "Move slice marker");
    let steps = app.session.history().undo_len();
    send(&mut app, M::MarkerPressed(6000));
    send(&mut app, M::Released(100.0));
    assert_eq!(
        app.session.history().undo_len(),
        steps,
        "a click moves nothing"
    );
    let before = saved(&app);
    send(&mut app, M::MarkerPressed(6000));
    assert_eq!(
        slice_markers(&app),
        [9041, 20000],
        "a double-click removes it"
    );
    one_named_step(&mut app, &before, steps, "Remove slice marker");
    let before = saved(&app);
    send(&mut app, M::MarkerRightPressed(20000));
    assert_eq!(slice_markers(&app), [9041]);
    one_named_step(&mut app, &before, steps + 1, "Remove slice marker");
}

// Clear slice markers: every marker gone in one step ("Clear slice markers"), the row's count
// "No slice markers" after "3 slice markers"; and with none left the button does nothing.
#[test]
fn p41_clear_slice_markers_takes_them_all_in_one_step() {
    let (mut app, _player, _editor) = on_marked("p41_at_markers_stretched.json");
    assert_eq!(
        crate::ui::sample_editor::marker_count(slice_markers(&app).len(), None),
        "3 slice markers"
    );
    let before = saved(&app);
    send(&mut app, M::ClearMarkers);
    assert!(slice_markers(&app).is_empty());
    assert_eq!(
        crate::ui::sample_editor::marker_count(0, None),
        "No slice markers"
    );
    assert_eq!(
        crate::ui::sample_editor::marker_count(1, None),
        "1 slice marker"
    );
    one_named_step(&mut app, &before, 0, "Clear slice markers");
    let _ = app.update(Message::Redo);
    let steps = app.session.history().undo_len();
    send(&mut app, M::ClearMarkers);
    assert_eq!(
        app.session.history().undo_len(),
        steps,
        "no step with none to clear"
    );
}

// What the engine refuses is said on the marker row and changes nothing: a marker where one
// is (12000 on p41_marked's ramp), one at the sound's first frame (Alt+M with the cursor at 0;
// M snaps it to frame 1, where the ramp leaves zero), one more on a sound holding 256
// (gen_p41's cap_257 case). The next gesture that goes through clears the notice.
#[test]
fn p41_a_refused_slice_marker_is_said_on_the_marker_row() {
    let (mut app, _player, editor) = on_marked("p41_marked.json");
    let before = saved(&app);
    m_key(&mut app, editor, Modifiers::ALT);
    assert_eq!(
        marker_notice(&app).as_deref(),
        Some("A slice marker goes inside the sound: not on its first frame or at its end")
    );
    send(
        &mut app,
        M::Select {
            from: 12000,
            to: 13000,
        },
    );
    m_key(&mut app, editor, Modifiers::empty());
    assert_eq!(
        marker_notice(&app).as_deref(),
        Some("A slice marker is there already")
    );
    assert_eq!(saved(&app), before, "nothing changed");
    assert_eq!(app.session.history().undo_len(), 0);
    send(
        &mut app,
        M::Select {
            from: 15000,
            to: 16000,
        },
    );
    m_key(&mut app, editor, Modifiers::empty());
    assert_eq!(
        slice_markers(&app),
        [12000, 15000, 30000],
        "the ramp: no snap"
    );
    assert_eq!(marker_notice(&app), None);
    let answers: Value = serde_json::from_str(
        &fs::read_to_string(fixtures().join("p41_expected.json")).expect("p41's answers"),
    )
    .expect("parses");
    let full = answers["at_markers"]["cap_257"]["before"]
        .as_str()
        .expect("the text");
    let project = Project::load_json(full).expect("loads");
    let (mut app, _player, _main) =
        app_of(project, &fixtures().join("p41_full.json"), Host::offline());
    let editor = open(&mut app, 1);
    send(&mut app, M::Select { from: 100, to: 200 });
    m_key(&mut app, editor, Modifiers::ALT);
    assert_eq!(
        marker_notice(&app).as_deref(),
        Some("A sound holds 256 slice markers at most")
    );
    assert_eq!(slice_markers(&app).len(), 256);
}

// The markers drawn follow every sound edit as the engine carried them (gen_p41's rules, by
// hand on p41_marked's 12000 and 30000 of 60000 frames): a crop to 6000..54000 takes 6000 off
// each (6000, 24000 of 48000); a reverse of the whole turns them round (48000 - m: 24000,
// 42000); a delete of 0..6000 closes up on them (18000, 36000 of 42000). Undo brings each list
// back.
#[test]
fn p41_slice_markers_redraw_as_the_engine_carries_them_through_an_edit() {
    let (mut app, _player, _editor) = on_marked("p41_marked.json");
    let drawn = |app: &App| app.shown_markers();
    assert_eq!(drawn(&app), [12000, 30000]);
    send(
        &mut app,
        M::Select {
            from: 6000,
            to: 54000,
        },
    );
    send(&mut app, M::Op(EditorOp::Crop));
    assert_eq!(
        (slice_markers(&app), drawn(&app)),
        (vec![6000, 24000], vec![6000, 24000])
    );
    send(&mut app, M::Op(EditorOp::Reverse));
    assert_eq!(drawn(&app), [24000, 42000]);
    send(&mut app, M::Select { from: 0, to: 6000 });
    send(&mut app, M::Op(EditorOp::Delete));
    assert_eq!(drawn(&app), [18000, 36000]);
    for want in [[24000, 42000], [6000, 24000], [12000, 30000]] {
        let _ = app.update(Message::Undo);
        app.keep_sample_editor();
        assert_eq!(slice_markers(&app), want);
    }
}

// A double-click on the waveform's body selects the whole sound, as before slice markers: no
// marker, no undo step. On an empty spot of the handle strip it adds one there (x 330, frame
// 9041, snapped to 9048), one step "Add slice marker"; on a handle, removes it.
#[test]
fn p41_a_double_click_selects_all_on_the_body_and_adds_a_marker_in_the_strip() {
    let (mut app, _player, _editor) = on_marked("p41_at_markers_stretched.json");
    let before = saved(&app);
    for _ in 0..2 {
        send(&mut app, M::Pressed(330.0));
        send(&mut app, M::Released(330.0));
    }
    assert_eq!(selection(&app), Some((0, 24_000)), "the whole sound");
    assert_eq!(slice_markers(&app), [6000, 12345, 20000], "no marker");
    assert_eq!(saved(&app), before);
    assert_eq!(app.session.history().undo_len(), 0, "no step");
    send(&mut app, M::Pressed(10.0));
    send(&mut app, M::Released(10.0));
    for _ in 0..2 {
        send(&mut app, M::StripPressed(330.0));
        send(&mut app, M::Released(330.0));
    }
    assert_eq!(slice_markers(&app), [6000, 9048, 12345, 20000]);
    one_named_step(&mut app, &before, 0, "Add slice marker");
    let before = saved(&app);
    send(&mut app, M::MarkerPressed(9048));
    send(&mut app, M::Released(330.0));
    send(&mut app, M::MarkerPressed(9048));
    assert_eq!(
        slice_markers(&app),
        [6000, 12345, 20000],
        "a double-click on a handle"
    );
    one_named_step(&mut app, &before, 1, "Remove slice marker");
}

// Over a handle the foot line says what its gestures do; over the strip and the waveform, how
// to add one.

#[test]
fn p41_the_foot_line_names_the_slice_marker_gestures() {
    use crate::ui::sample_editor::EditorPart;
    let (mut app, _player, _editor) = on_marked("p41_marked.json");
    app.hints_flag = Some(true);
    let _ = app.update(Message::Hover(HoverMessage::Over(Hover::SampleEditor(
        EditorPart::SliceMarker,
    ))));
    let words = app.sample_editor_hint();
    assert!(
        words.contains("drag moves it") && words.contains("right-click"),
        "{words}"
    );
    let _ = app.update(Message::Hover(HoverMessage::Over(Hover::SampleEditor(
        EditorPart::Waveform,
    ))));
    let words = app.sample_editor_hint();
    assert!(
        words.contains("double-click or Ctrl+A selects it all"),
        "{words}"
    );
    assert!(
        words.contains("M adds a slice marker at the cursor"),
        "{words}"
    );
    let _ = app.update(Message::Hover(HoverMessage::Over(Hover::SampleEditor(
        EditorPart::MarkerStrip,
    ))));
    let words = app.sample_editor_hint();
    assert!(words.contains("double-click adds one here"), "{words}");
}

// ---------- Find hits ----------

fn p42() -> Value {
    let text = fs::read_to_string(fixtures().join("p42_expected.json")).expect("the answers");
    serde_json::from_str(&text).expect("parses")
}

fn frames_of(value: &Value) -> Vec<u64> {
    value
        .as_array()
        .expect("frames")
        .iter()
        .map(|frame| frame.as_u64().expect("a frame"))
        .collect()
}

/// gen_p42's clicks on an audio clip, its sound swapped for `sound` (a gen_p42 or gen_p39
/// file), in the editor with its sound and its block energies made.
fn on_hits(sound: &str) -> (App, Player, window::Id) {
    let path = fixtures().join("p42_clicks_audio.json");
    let mut project = project_file::open(&path).expect("opens").project;
    project
        .channels
        .get_mut(&ChannelId(1))
        .expect("channel 1")
        .sample = PathBuf::from(sound);
    let (mut app, player, _main) = app_of(project, &path, Host::offline());
    let editor = open(&mut app, 1);
    assert!(app.editor_ready(), "the sound is made");
    assert!(app.hits_ready(), "Find hits can run");
    (app, player, editor)
}

/// The found slice markers and their sensitivity as the document holds them.
fn found(app: &App) -> Option<(u8, Vec<u64>)> {
    let channel = app.sample_editor_on().expect("open");
    let edits = &app.session.project().channels[&channel].edits;
    edits
        .found_hits
        .as_ref()
        .map(|found| (found.sensitivity, found.frames.clone()))
}

// Find hits at the slider's 50 places the found markers gen_p42 states for the sound, one step
// named "Find hits", undone to the bytes; the hand-placed markers stay as they are.
#[test]
fn p42_find_hits_places_the_found_markers_as_one_step() {
    let want = p42();
    let (mut app, _player, _editor) = on_hits("p42_sound/graded.wav");
    send(&mut app, M::AddMarker);
    let hand = slice_markers(&app);
    let before = saved(&app);
    let steps = app.session.history().undo_len();
    send(&mut app, M::FindHits);
    let at50 = frames_of(&want["detect"]["graded"]["at"]["50"]["slice_markers"]);
    let reach = want["reach"].as_u64().expect("reach");
    let kept: Vec<u64> = at50
        .iter()
        .copied()
        .filter(|&frame| hand.iter().all(|&h| h.abs_diff(frame) > reach))
        .collect();
    assert_eq!(found(&app), Some((50, kept)));
    assert_eq!(slice_markers(&app), hand, "the hand's own stay");
    one_named_step(&mut app, &before, steps, "Find hits");
}

// The slider previews the hits its value finds while it is dragged (pressed), the document and
// the history untouched; its release finds them as one step, and one undo gives back the found
// markers and the sensitivity before the drag, byte for byte.
#[test]
fn p42_the_sensitivity_slider_previews_and_commits_one_step_a_drag() {
    let want = p42();
    let at = |s: &str| frames_of(&want["detect"]["graded"]["at"][s]["slice_markers"]);
    let (mut app, _player, editor) = on_hits("p42_sound/graded.wav");
    send(&mut app, M::FindHits);
    let before = saved(&app);
    let steps = app.session.history().undo_len();
    send(&mut app, M::SensitivityPressed);
    for value in [60, 80, 100] {
        send(&mut app, M::Sensitivity(value));
        assert_eq!(saved(&app), before, "a preview changes no document");
        assert_eq!(app.session.history().undo_len(), steps, "and takes no step");
    }
    assert_eq!(app.shown_found(), at("100"), "the preview drawn");
    assert_eq!(app.shown_markers(), at("100"));
    send(&mut app, M::SensitivityReleased);
    assert_eq!(found(&app), Some((100, at("100"))));
    one_named_step(&mut app, &before, steps, "Find hits");
    let _ = app.update(Message::Undo);
    assert_eq!(
        found(&app),
        Some((50, at("50"))),
        "undone to the drag's start"
    );
    // Esc lets a drag go unkept.
    send(&mut app, M::SensitivityPressed);
    send(&mut app, M::Sensitivity(0));
    let _ = app.update(Message::Escape(editor));
    send(&mut app, M::SensitivityReleased);
    assert_eq!(found(&app), Some((50, at("50"))));
}

// A change no press holds (the arrow keys or Ctrl+wheel over the slider, which no release
// follows) finds the hits at once, one "Find hits" step a change: nothing is left drawn that the
// document does not hold.
#[test]
fn p42_a_sensitivity_change_without_a_press_is_found_at_once() {
    let want = p42();
    let at = |s: &str| frames_of(&want["detect"]["graded"]["at"][s]["slice_markers"]);
    let (mut app, _player, _editor) = on_hits("p42_sound/graded.wav");
    send(&mut app, M::FindHits);
    for value in [75, 100] {
        let before = saved(&app);
        let steps = app.session.history().undo_len();
        send(&mut app, M::Sensitivity(value));
        assert_eq!(found(&app), Some((value, at(&value.to_string()))));
        assert_eq!(app.shown_found(), at(&value.to_string()), "drawn as held");
        one_named_step(&mut app, &before, steps, "Find hits");
    }
}

// Esc during a drag lets it go unkept for good: the moves after it preview nothing and the
// release finds nothing.
#[test]
fn p42_escape_lets_a_slider_drag_go_until_its_release() {
    let want = p42();
    let at50 = frames_of(&want["detect"]["graded"]["at"]["50"]["slice_markers"]);
    let (mut app, _player, editor) = on_hits("p42_sound/graded.wav");
    send(&mut app, M::FindHits);
    let (before, steps) = (saved(&app), app.session.history().undo_len());
    send(&mut app, M::SensitivityPressed);
    send(&mut app, M::Sensitivity(0));
    let _ = app.update(Message::Escape(editor));
    assert_eq!(app.shown_found(), at50, "the document's drawn again");
    send(&mut app, M::Sensitivity(5));
    assert_eq!(app.shown_found(), at50, "a move after Esc previews nothing");
    send(&mut app, M::SensitivityReleased);
    assert_eq!(found(&app), Some((50, at50)));
    assert_eq!(
        (saved(&app), app.session.history().undo_len()),
        (before, steps)
    );
    assert!(
        app.sample_editor.is_some(),
        "one Esc: the drag went, not the window"
    );
    // The next drag previews again.
    send(&mut app, M::SensitivityPressed);
    send(&mut app, M::Sensitivity(100));
    send(&mut app, M::SensitivityReleased);
    assert_eq!(found(&app).map(|f| f.0), Some(100));
}

// Whatever the slider's messages, once no press holds it the found markers drawn are the
// document's: 3000 seeded messages of presses, moves, releases, Esc in a drag, Find hits and
// ticks.
#[test]
fn p42_with_no_press_held_the_drawn_found_markers_are_the_documents() {
    let (mut app, _player, editor) = on_hits("p42_sound/graded.wav");
    let mut seed: u64 = 0x2026_1125;
    let mut next = |below: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };
    let (mut held, mut escaped) = (false, false);
    for round in 0..3000 {
        let value = u8::try_from(next(101)).expect("fits");
        let pick = next(5);
        let what = match (held, pick) {
            (false, 0) => {
                held = true;
                escaped = false;
                M::SensitivityPressed
            }
            (false, 1) => M::FindHits,
            (false, 2) => M::Tick,
            (true, 0) => {
                held = false;
                M::SensitivityReleased
            }
            (true, 1) if !escaped => {
                escaped = true;
                let _ = app.update(Message::Escape(editor));
                M::Tick
            }
            _ => M::Sensitivity(value),
        };
        send(&mut app, what.clone());
        if !held {
            let document = found(&app).map(|f| f.1).unwrap_or_default();
            assert_eq!(app.shown_found(), document, "round {round}: {what:?}");
        }
    }
}

// The slider in the editor's own window, through iced's widgets: Ctrl+wheel over it (no press,
// no release) finds the hits at once; a drag on it previews, nothing kept, until the release,
// past its end, finds them as one step.
#[test]
fn p42_the_slider_in_its_window_tells_a_drag_from_a_wheel() {
    use crate::ui::sample_editor::{MARKS_SPACING, SENSITIVITY_WIDTH};
    use iced::mouse::{self, Button, Cursor};
    let want = p42();
    let at = |s: &str| frames_of(&want["detect"]["graded"]["at"][s]["slice_markers"]);
    let (mut app, _player, editor) = on_hits("p42_sound/graded.wav");
    send(&mut app, M::Sensitivity(74));
    let dump = super::super::layout_dump::dump(
        app.view_window(editor),
        WINDOW_SIZE,
        crate::zoom::Zoom::DEFAULT,
        1.0,
    );
    let values: Vec<&Value> = dump["texts"]
        .as_array()
        .expect("texts")
        .iter()
        .filter(|text| text["text"] == "74")
        .collect();
    assert_eq!(values.len(), 1, "the slider's value, once");
    let number = |key: &str| values[0][key].as_f64().expect("a number") as f32;
    // The slider ends MARKS_SPACING left of its value's box, SENSITIVITY_WIDTH long.
    let left = number("x") - MARKS_SPACING - SENSITIVITY_WIDTH;
    let y = number("y") + number("height") / 2.0;
    let mut widgets = Window::pop_out(&app, editor, WINDOW_SIZE);
    let wheel = |widgets: &mut Window, app: &mut App| {
        widgets.hold(app, Modifiers::CTRL);
        let published = widgets.wheel(app, Point::new(left + SENSITIVITY_WIDTH / 2.0, y), 1.0);
        widgets.hold(app, Modifiers::empty());
        published
    };
    let (before, steps) = (saved(&app), app.session.history().undo_len());
    let published = wheel(&mut widgets, &mut app);
    assert!(
        published
            .iter()
            .any(|m| matches!(m, Message::SampleEditor(M::Sensitivity(75)))),
        "{published:?}"
    );
    assert_eq!(found(&app), Some((75, at("75"))));
    assert_eq!(app.shown_found(), at("75"));
    one_named_step(&mut app, &before, steps, "Find hits");
    let (before, steps) = (saved(&app), app.session.history().undo_len());
    let press = |widgets: &mut Window, app: &mut App, event, x: f32| {
        widgets.mouse(app, event, Cursor::Available(Point::new(x, y)))
    };
    let mut published = press(
        &mut widgets,
        &mut app,
        mouse::Event::ButtonPressed(Button::Left),
        left + SENSITIVITY_WIDTH / 2.0,
    );
    let past = left + SENSITIVITY_WIDTH + 20.0;
    let to = Point::new(past, y);
    published.extend(press(
        &mut widgets,
        &mut app,
        mouse::Event::CursorMoved { position: to },
        past,
    ));
    assert_eq!(app.shown_found(), at("100"), "the drag's preview");
    assert_eq!(
        (saved(&app), app.session.history().undo_len()),
        (before.clone(), steps),
        "nothing kept yet"
    );
    published.extend(press(
        &mut widgets,
        &mut app,
        mouse::Event::ButtonReleased(Button::Left),
        past,
    ));
    // The hover messages around them aside: the press first, the release last.
    let slider: Vec<&Message> = published
        .iter()
        .filter(|m| matches!(m, Message::SampleEditor(_)))
        .collect();
    assert!(
        matches!(
            slider.first(),
            Some(Message::SampleEditor(M::SensitivityPressed))
        ),
        "{published:?}"
    );
    assert!(
        matches!(
            slider.last(),
            Some(Message::SampleEditor(M::SensitivityReleased))
        ),
        "{published:?}"
    );
    assert_eq!(found(&app), Some((100, at("100"))));
    one_named_step(&mut app, &before, steps, "Find hits");
}

// A found marker dragged becomes a hand-placed one, one step ("Move slice marker"); removing
// one takes it from the found list; Clear found hits keeps the hand's and Clear slice markers
// takes both, each one step.
#[test]
fn p42_a_found_marker_dragged_becomes_your_own_and_the_clears_take_their_lists() {
    let (mut app, _player, _editor) = on_hits("p42_sound/graded.wav");
    send(&mut app, M::Sensitivity(100));
    send(&mut app, M::SensitivityReleased);
    let (_, all) = found(&app).expect("found");
    let (moved, removed) = (all[1], all[2]);
    let before = saved(&app);
    let steps = app.session.history().undo_len();
    send(&mut app, M::MarkerPressed(moved));
    send(&mut app, M::Dragged(200.0));
    send(&mut app, M::Dragged(400.0));
    assert!(
        !app.shown_found().contains(&moved),
        "the held one is drawn as your own"
    );
    send(&mut app, M::Released(400.0));
    let mine = slice_markers(&app);
    assert_eq!(mine.len(), 1, "now a hand-placed marker");
    assert!(!found(&app).expect("found").1.contains(&moved));
    assert!(!found(&app).expect("found").1.contains(&mine[0]));
    one_named_step(&mut app, &before, steps, "Move slice marker");
    let before = saved(&app);
    send(&mut app, M::MarkerRightPressed(removed));
    assert!(!found(&app).expect("found").1.contains(&removed));
    one_named_step(&mut app, &before, steps + 1, "Remove slice marker");
    let before = saved(&app);
    send(&mut app, M::ClearFoundHits);
    assert_eq!((found(&app), slice_markers(&app)), (None, mine.clone()));
    one_named_step(&mut app, &before, steps + 2, "Clear found hits");
    let before = saved(&app);
    send(&mut app, M::ClearMarkers);
    assert_eq!((found(&app), slice_markers(&app)), (None, Vec::new()));
    one_named_step(&mut app, &before, steps + 3, "Clear slice markers");
}

// No hits: no markers, the sensitivity kept so the slider shows, and the row says what to try.
#[test]
fn p42_find_hits_on_silence_says_what_to_try() {
    let (mut app, _player, _editor) = on_hits("p42_sound/silence.wav");
    send(&mut app, M::FindHits);
    assert_eq!(found(&app), Some((50, Vec::new())));
    assert_eq!(
        marker_notice(&app).as_deref(),
        Some("No hits found at 50: raise the sensitivity for softer ones, or place slice markers by hand")
    );
}

// While the sound's block energies are made on the worker, Find hits waits (the row says so, and
// its press does nothing); once they land it runs.
#[test]
fn p42_find_hits_waits_for_the_sounds_energies() {
    use crate::app::MediaMessage;
    use std::time::{Duration, Instant};
    let path = fixtures().join("p42_clicks_audio.json");
    let project = project_file::open(&path).expect("opens").project;
    let (mut app, _player, _main) = app_of(project, &path, Host::offline());
    app.host.background = true;
    let _ = open(&mut app, 1);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !app.editor_ready() {
        assert!(Instant::now() < deadline, "the sound never came");
        std::thread::sleep(Duration::from_millis(5));
        let _ = app.update(Message::Media(MediaMessage::Tick));
        send(&mut app, M::Tick);
    }
    if app.editor_energies().is_none() {
        assert_eq!(
            crate::ui::sample_editor::find_words(true),
            "Reading the sound\u{2026}"
        );
        let before = saved(&app);
        send(&mut app, M::FindHits);
        assert_eq!(saved(&app), before, "nothing yet");
    }
    while app.editor_energies().is_none() {
        assert!(Instant::now() < deadline, "the energies never came");
        std::thread::sleep(Duration::from_millis(5));
        send(&mut app, M::Tick);
    }
    send(&mut app, M::FindHits);
    assert!(found(&app).is_some_and(|(_, frames)| !frames.is_empty()));
}

// Find hits on gen_p39's clicks on an audio clip, then Split at markers on the playlist: the
// pieces start at the ticks gen_p42 states (at or just before each click).
#[test]
fn p42_find_hits_then_split_at_markers_cuts_at_each_click() {
    let want = &p42()["split"];
    let (mut app, _player, _editor) = on_hits("p39_sound/clicks.wav");
    send(&mut app, M::FindHits);
    assert_eq!(
        found(&app).map(|(_, frames)| frames),
        Some(frames_of(&want["slice_markers"]))
    );
    app.panels.playlist = true;
    app.arranger.selection = [ClipId(1)].into_iter().collect();
    let _ = app.update(Message::SplitAtMarkers);
    let mut starts: Vec<i64> = app
        .session
        .project()
        .playlist
        .clips
        .values()
        .map(|clip| clip.start.0)
        .collect();
    starts.sort_unstable();
    let mut cuts: Vec<i64> = want["cuts"][0][1]
        .as_array()
        .expect("cuts")
        .iter()
        .map(|tick| tick.as_i64().expect("a tick"))
        .collect();
    cuts.insert(0, 0);
    assert_eq!(starts, cuts, "{:?}", app.notice);
}

/// gen_p43's Slice to keys case `name`: its document before, the editor on its channel (from its
/// clip when it has one), and its case.
fn on_slices(name: &str) -> (App, Player, Value) {
    let text = fs::read_to_string(fixtures().join("p43_expected.json")).expect("the answers");
    let answers: Value = serde_json::from_str(&text).expect("parses");
    let case = answers["slice_to_keys"][name].clone();
    let (mut app, player, _main) = app_on(case["before"].as_str().expect("before"));
    match case["clip"].as_u64() {
        Some(clip) => app.open_sample_editor_on_clip(ClipId(clip as u32)),
        None => app.open_sample_editor(ChannelId(1)),
    }
    assert!(app.editor_ready(), "the sound is made");
    (app, player, case)
}

// Known answer 7 through the window: Slice to keys on the sampler, and on the audio clip the
// editor was opened from (the pattern's clip on the first track below with room, a track added
// when there is none), gives gen_p43's document by hand, one step "Slice to keys" that one undo
// takes back byte for byte; the new channel and its pattern are selected, so the keys and
// pattern mode play them. 65 slices and none are refused on the marker row, no step taken.
#[test]
fn p43_slice_to_keys_through_the_window_gives_the_generators_documents() {
    for name in ["sampler", "clip", "full"] {
        let (mut app, _player, case) = on_slices(name);
        let before = saved(&app);
        send(&mut app, M::SliceToKeys);
        let after = fs::read_to_string(fixtures().join(case["after"].as_str().expect("after")))
            .expect("the document");
        assert_eq!(saved(&app) + "\n", after, "{name}");
        assert_eq!(app.selected_channel, Some(ChannelId(2)), "{name}");
        assert_eq!(
            app.pattern,
            Some(dawsome_engine::project::PatternId(2)),
            "{name}"
        );
        one_named_step(&mut app, &before, 0, "Slice to keys");
    }
    for name in ["too_many", "none"] {
        let (mut app, _player, case) = on_slices(name);
        let before = saved(&app);
        send(&mut app, M::SliceToKeys);
        assert_eq!(saved(&app), before, "{name}");
        assert_eq!(app.session.history().undo_len(), 0, "{name}");
        assert_eq!(
            marker_notice(&app).as_deref(),
            case["refused"].as_str(),
            "{name}"
        );
    }
}

// Recheck risk 1 through the app's own commit path: an edit that changes nothing of the slices
// (a track added) recompiles without making the zones again; a slice marker dragged in the
// editor (one "Move slice marker" step) makes them anew, and so does its undo.
#[test]
fn p43_a_marker_moved_in_the_editor_makes_the_zones_anew_and_an_unrelated_edit_does_not() {
    let (mut app, _player, _editor) = on_marked("p43_marked.json");
    let made = app.session.slices_made();
    assert!(made >= 1, "the keyed slices were made");
    let plans = app.session.plans_sent();
    let track = app.session.project().playlist.next_track_id;
    app.commit(Edit::AddTrack {
        id: track,
        name: format!("Track {}", track.0),
    });
    assert!(app.session.plans_sent() > plans, "a plan was sent");
    assert_eq!(app.session.slices_made(), made, "the same zones");
    let _ = app.update(Message::ModifiersChanged(Modifiers::ALT));
    send(&mut app, M::MarkerPressed(9600));
    send(&mut app, M::Dragged(200.0));
    send(&mut app, M::Dragged(300.0));
    send(&mut app, M::Released(300.0));
    let _ = app.update(Message::ModifiersChanged(Modifiers::empty()));
    assert_eq!(app.session.history().undo_name(), Some("Move slice marker"));
    assert_ne!(slice_markers(&app), [4800, 9600, 14400]);
    assert_eq!(app.session.slices_made(), made + 1, "made anew");
    let _ = app.update(Message::Undo);
    assert_eq!(slice_markers(&app), [4800, 9600, 14400]);
    assert_eq!(
        app.session.slices_made(),
        made + 2,
        "and again for the undo"
    );
}

// Play to end, shown on a sampler playing its slices: lit sets "to_end" and turns the cut off,
// one step "Play to end"; off again gives "keys" with the cut back. On another sampler the row
// shows none, and the message changes nothing.
#[test]
fn p43_play_to_end_switches_the_mode_and_the_cut_in_one_step() {
    let (mut app, _player, _editor) = on_marked("p43_keys.json");
    let sound = |app: &App| app.session.project().channels[&ChannelId(1)].sound;
    let before = saved(&app);
    send(&mut app, M::PlayToEnd(true));
    assert_eq!(
        sound(&app).slices,
        dawsome_engine::project::SliceMode::ToEnd
    );
    assert!(!sound(&app).cut_itself);
    one_named_step(&mut app, &before, 0, "Play to end");
    send(&mut app, M::PlayToEnd(false));
    assert_eq!(sound(&app).slices, dawsome_engine::project::SliceMode::Keys);
    assert!(sound(&app).cut_itself);
    assert_eq!(saved(&app), before);
    let (mut plain, _player, _editor) = on_marked("p30_undo.json");
    let before = saved(&plain);
    send(&mut plain, M::PlayToEnd(true));
    assert_eq!(saved(&plain), before, "not a keyed-slice sampler");
}

// Known answer "new_file" through the Library's door: a Library sound let go of on a keyed-slice
// sampler's header gives gen_p43's document (its markers gone with the old file, the slices off
// with them, the cut kept, version 5), one step "Replace sound" that one undo takes back.
#[test]
fn p43_a_library_sound_on_a_keyed_sampler_turns_its_slices_off_in_the_same_step() {
    let text = fs::read_to_string(fixtures().join("p43_expected.json")).expect("the answers");
    let answers: Value = serde_json::from_str(&text).expect("parses");
    let case = &answers["new_file"];
    let (mut app, _player, _main) = app_on(case["before"].as_str().expect("before"));
    let before = saved(&app);
    let path = case["sample"].as_str().expect("sample");
    app.replace_sound(
        ChannelId(1),
        dawsome_engine::project::SoundSource::sampler(path),
        "short",
    );
    assert_eq!(saved(&app), case["after"].as_str().expect("after"));
    one_named_step(&mut app, &before, 0, "Replace sound");
}

// Slices on keys, lit on a keyed-slice sampler: off gives the whole sound on every key again
// (slices off, the cut as the user has it, the markers kept), one step "Slices on keys", and
// Play to end leaves the row while Slices on keys stays, unlit; on again gives "keys". Off from
// Play to end keeps its cut off. A sampler with no slice marker shows no Slices on keys.
#[test]
fn p43_slices_on_keys_turns_the_mode_off_and_on_in_one_step() {
    use dawsome_engine::project::SliceMode;
    let (mut app, _player, _editor) = on_marked("p43_keys.json");
    let row = |app: &App| {
        let row = app.slices_row().expect("a row");
        (row.on_keys, row.to_end)
    };
    let sound = |app: &App| app.session.project().channels[&ChannelId(1)].sound;
    assert_eq!(row(&app), (Some(true), Some(false)));
    let before = saved(&app);
    send(&mut app, M::SlicesOnKeys(false));
    assert_eq!(sound(&app).slices, SliceMode::Off);
    assert!(sound(&app).cut_itself, "the cut as it was");
    assert_eq!(slice_markers(&app), [4800, 9600, 14400]);
    assert_eq!(row(&app), (Some(false), None));
    one_named_step(&mut app, &before, 0, "Slices on keys");
    send(&mut app, M::SlicesOnKeys(true));
    assert_eq!(sound(&app).slices, SliceMode::Keys);
    assert_eq!(saved(&app), before);
    send(&mut app, M::PlayToEnd(true));
    send(&mut app, M::SlicesOnKeys(false));
    assert_eq!(sound(&app).slices, SliceMode::Off);
    assert!(!sound(&app).cut_itself, "Play to end's cut kept off");
    let (plain, _player, _editor) = on_marked("p30_undo.json");
    assert!(slice_markers(&plain).is_empty());
    assert_eq!(plain.slices_row().expect("a row").on_keys, None);
}

// A marker at or past the end: the marker row counts the slices as Slice to keys makes them
// (the engine's `slice_starts`): a marker at or past the sound's end (its file shortened on disk)
// is no slice, so markers 4800, 9600, 14400 and 30000 on the stairs' 19200 frames show 4 (not
// 1 + 4), and Slice to keys makes 4 notes.
#[test]
fn p43_the_row_counts_the_slices_slice_to_keys_makes() {
    let (mut app, _player, _main) = app_on("p43_marked.json");
    let mut edits = app.session.project().channels[&ChannelId(1)].edits.clone();
    edits.markers.push(30000);
    app.commit(Edit::SetChannelEdits {
        channel: ChannelId(1),
        edits,
    });
    assert!(app.error.is_none(), "{:?}", app.error);
    open(&mut app, 1);
    assert!(app.editor_ready(), "the sound is made");
    assert_eq!(app.slices_row().expect("a row").slices, 4);
    send(&mut app, M::SliceToKeys);
    let pattern = &app.session.project().patterns[&dawsome_engine::project::PatternId(2)];
    assert_eq!(pattern.notes.len(), 4);
}

// The button rows at the first size, at 700 x 400 and at the least size, on the keyed stairs
// with found markers (p43_found: the sensitivity slider, both Clears, Slices on keys and Play to
// end), the drums with found hits (p42_drums_90) and a sound with no marker (p30_fades_stereo):
// each group on one line (its words on one y), the lines each row takes, the captions shown only
// where they cost no line, no words past the window less its padding, and the marker count at
// the foot line's right. The lines are worked out from the bundled font's advances (gen_u1's
// reader), not from the app: at 560 (536 across) the first row's 571 px in the compact spacing
// do not fit, so Save as new file… and Close take a line of their own; the edit row's 518 fit,
// compact and without the caption column (42); p43's slices row (661) breaks before Slice to
// keys. At 700 (676 across) p43's slices row fits only compact and without the captions: 3
// lines, not the normal spacing's 4. p42's and p30's rows fit at 700 as they are, captions too.
#[test]
fn the_rows_break_only_between_groups_at_each_size() {
    use crate::ui::instrument_window::{HINT_HEIGHT, PADDING};
    let groups: [&[&str]; 10] = [
        &["Play", "Stop"],
        &["Fit", "Zoom to selection"],
        &["Undo", "Redo"],
        &["Save as new file\u{2026}", "Close"],
        &["Crop", "Delete", "Silence"],
        &["Fade in", "Fade out"],
        &["Gain", "0.0 dB", "Normalize"],
        &["Find hits", "Sensitivity"],
        &["Clear found", "Clear all"],
        &["Slice to keys", "Slices on keys", "Play to end"],
    ];
    let rows: [&[&str]; 3] = [
        &[
            "Play",
            "Stop",
            "Fit",
            "Zoom to selection",
            "Snap to zero",
            "Undo",
            "Redo",
            "Save as new file\u{2026}",
            "Close",
        ],
        &[
            "Crop",
            "Delete",
            "Silence",
            "Fade in",
            "Fade out",
            "Gain",
            "Normalize",
            "Reverse",
        ],
        &[
            "Find hits",
            "Clear found",
            "Clear all",
            "Slice to keys",
            "Slices on keys",
            "Play to end",
        ],
    ];
    let cases = [
        (
            "p43_found.json",
            "3 slice markers \u{b7} 3 found",
            [
                ([900.0, 440.0], [1, 1, 1], true),
                ([700.0, 400.0], [1, 1, 1], false),
                ([560.0, 320.0], [2, 1, 2], false),
            ],
        ),
        (
            "p42_drums_90.json",
            "11 slice markers \u{b7} 9 found",
            [
                ([900.0, 440.0], [1, 1, 1], true),
                ([700.0, 400.0], [1, 1, 1], true),
                ([560.0, 320.0], [2, 1, 1], false),
            ],
        ),
        (
            "p30_fades_stereo.json",
            "No slice markers",
            [
                ([900.0, 440.0], [1, 1, 1], true),
                ([700.0, 400.0], [1, 1, 1], true),
                ([560.0, 320.0], [2, 1, 1], false),
            ],
        ),
    ];
    for (fixture, count, sizes) in cases {
        for ([width, height], lines, captions) in sizes {
            let (mut app, _player, editor) = on_marked(fixture);
            let size = Size::new(width, height);
            let _ = app.update(Message::Windowed(editor, WindowChange::Resized(size)));
            let dump = super::super::layout_dump::dump(
                app.view_window(editor),
                size,
                crate::zoom::Zoom::DEFAULT,
                1.0,
            );
            let texts = dump["texts"].as_array().expect("texts");
            let number = |text: &Value, key: &str| text[key].as_f64().expect("a number") as f32;
            let at = |words: &str| {
                texts
                    .iter()
                    .find(|text| text["text"] == words)
                    .map(|text| number(text, "y"))
            };
            let case = format!("{fixture} at {width} x {height}");
            for group in groups {
                let ys: Vec<f32> = group.iter().filter_map(|words| at(words)).collect();
                assert!(
                    ys.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.5),
                    "{case}: {group:?} on one line: {ys:?}"
                );
            }
            let mut bottom = f32::MIN;
            for (row, words) in rows.iter().enumerate() {
                let mut ys: Vec<f32> = words.iter().filter_map(|words| at(words)).collect();
                ys.sort_by(f32::total_cmp);
                ys.dedup_by(|a, b| (*a - *b).abs() < 0.5);
                assert_eq!(
                    ys.len(),
                    lines[row],
                    "{case}: row {}'s lines {ys:?}",
                    row + 1
                );
                assert!(
                    ys[0] > bottom,
                    "{case}: row {} under the one before",
                    row + 1
                );
                bottom = ys[ys.len() - 1];
            }
            assert_eq!(at("Edit").is_some(), captions, "{case}: the Edit caption");
            assert_eq!(
                at("Slices").is_some(),
                captions,
                "{case}: the Slices caption"
            );
            for text in texts {
                let right = number(text, "x") + number(text, "width");
                assert!(
                    right <= width - PADDING + 0.01,
                    "{case}: {} ends at {right}",
                    text["text"]
                );
            }
            let foot = at(count).expect("the marker count");
            assert!(
                foot >= height - HINT_HEIGHT,
                "{case}: the count on the foot line"
            );
        }
    }
}
