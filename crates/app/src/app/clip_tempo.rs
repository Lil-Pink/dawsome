//! The properties strip's tempo: the tempo of the sound an audio clip plays, read on the look
//! worker from its transient marks ([`dawsome_media::tempo`]), and the two actions that use it.
//! The UI thread only reads the part the clip plays (the length check) and makes the edits.
//!
//! - ÷2, ×2 and the typed tempo set the sound's tempo for this clip, in place of the reading,
//!   for the session alone: no file format holds it (why: a format change for a correction
//!   that one press makes again was not worth a version).
//! - Fit to song: the clip's end moved to its start plus the beats its part holds at the
//!   sound's tempo, through the Alt edge drag's stretch rule (`clip_gesture::stretched`: its
//!   refusals, its quarter to four times, its scaling of warp markers, the clip's own mode or
//!   Stretch). One undo step.
//! - Use as song tempo: the song's tempo set to the tempo the clip plays at, and the clip
//!   trimmed to hold the same part at it, in one transaction; other clips untouched, as when a
//!   tempo is typed. One undo step.

use dawsome_engine::edit::Edit;
use dawsome_engine::project::{ClipId, ClipItem, Project, TEMPO_RANGE};
use dawsome_engine::time::{self, MilliBpm, Ticks};
use dawsome_media::tempo::{Part, Source};

use super::App;
use crate::ui::arranger::TempoAction;
use crate::ui::clip_gesture;
use crate::ui::clips::{self, FileLook};
use crate::ui::playlist::ClipTempo;

/// The undo steps' names.
pub(super) const FIT_TO_SONG: &str = "Fit to song";
pub(super) const USE_AS_SONG_TEMPO: &str = "Use as song tempo";

/// What a clip plays of its sound: the part in the sound's frames, and the frames the clip
/// plays of its (stretched) file.
struct Played {
    part: Part,
    clip_frames: u64,
    /// The stretched file's frames over the sound's, when the clip is stretched.
    stretch: Option<(u64, u64)>,
}

fn half_up(value: u128, num: u128, den: u128) -> Option<u64> {
    let twice = value.checked_mul(num)?.checked_mul(2)?;
    u64::try_from((twice + den) / den.checked_mul(2)?).ok()
}

/// The part of its sound clip `id` plays, the sound being `source` frames long.
fn played(project: &Project, id: ClipId, source: u64) -> Option<Played> {
    let clip = project.playlist.clips.get(&id)?;
    let ClipItem::Audio {
        frame_offset,
        stretch,
        ..
    } = clip.item
    else {
        return None;
    };
    let sample = |tick: Ticks| {
        time::tick_to_sample(
            Ticks(tick.0.max(0)),
            project.sample_rate,
            project.tempo,
            project.ppq,
        )
    };
    let length = sample(clip.end())?.checked_sub(sample(clip.start)?)?;
    let from = stretch.map_or(source, |stretch| stretch.frames);
    let clip_frames = length.min(from.saturating_sub(frame_offset));
    // The stretched file's frames back in the sound's (floor), as the frame map reads them.
    let back = |frames: u64| {
        u64::try_from(u128::from(frames) * u128::from(source) / u128::from(from.max(1))).ok()
    };
    Some(Played {
        part: Part {
            start: back(frame_offset)?,
            frames: back(clip_frames)?,
        },
        clip_frames,
        stretch: stretch.map(|stretch| (stretch.frames, source)),
    })
}

impl App {
    /// The strip's tempo of the clip it is open on, once its sound's marks are found.
    pub(super) fn clip_tempo(&self) -> Option<ClipTempo> {
        let project = self.session.project();
        let id = self.arranger.properties?;
        let clip = project.playlist.clips.get(&id)?;
        let channel = project.channels.get(&clip.audio_channel()?)?;
        let Some(FileLook::Ready(peaks, Some(marks))) = clips::look_of(&self.looks.files, channel)
        else {
            return None;
        };
        let played = played(project, id, peaks.frames)?;
        let bar_ticks = project
            .meter_map()
            .signature_at(clip.start)
            .bar_ticks(project.ppq)
            .0;
        let reading = marks.tempo.read(
            played.part,
            project.tempo.0,
            bar_ticks,
            u32::from(project.ppq),
        );
        let mine = self.looks.tempo.get(&id).copied();
        let mut tempo = ClipTempo {
            reading,
            mine,
            plays_at: None,
            bar_ticks,
            ppq: i64::from(project.ppq),
            typed: self.looks.tempo_typed.clone(),
        };
        // A stretched clip plays its sound's beats slower or faster by the stretch's ratio.
        if let (Some(sound), Some((frames, source))) = (tempo.tempo(), played.stretch) {
            tempo.plays_at = half_up(u128::from(sound.0), u128::from(source), u128::from(frames))
                .and_then(|mbpm| u32::try_from(mbpm).ok())
                .map(MilliBpm);
        }
        Some(tempo)
    }

    /// A tempo control of the strip open on `clip`.
    pub(super) fn tempo_action(&mut self, clip: ClipId, action: TempoAction) {
        let Some(tempo) = self.clip_tempo() else {
            self.notice = Some("The clip's sound is still being read: try again".to_owned());
            return;
        };
        match action {
            TempoAction::Halve | TempoAction::Double => {
                let Some(now) = tempo.tempo() else {
                    return;
                };
                let set = if action == TempoAction::Halve {
                    now.0.div_ceil(2)
                } else {
                    now.0.saturating_mul(2)
                };
                self.set_sound_tempo(clip, MilliBpm(set), &tempo);
            }
            TempoAction::Typed(typed) => self.looks.tempo_typed = Some(typed),
            TempoAction::Submit => {
                let typed = self.looks.tempo_typed.take().unwrap_or_default();
                match crate::ui::toolbar::parse_tempo(&typed) {
                    Ok(set) => self.set_sound_tempo(clip, set, &tempo),
                    Err(why) => self.notice = Some(why),
                }
            }
            TempoAction::Fit => self.fit_to_song(clip, &tempo),
            TempoAction::UseAsSongTempo => self.use_as_song_tempo(clip, &tempo),
        }
    }

    /// The sound's tempo for `clip` set to `set` for this session; the reading's own tempo
    /// again puts the reading back.
    fn set_sound_tempo(&mut self, clip: ClipId, set: MilliBpm, tempo: &ClipTempo) {
        if !TEMPO_RANGE.contains(&set.0) {
            self.notice = Some(format!(
                "A sound's tempo goes from {} to {} BPM",
                TEMPO_RANGE.start() / 1000,
                TEMPO_RANGE.end() / 1000
            ));
            return;
        }
        if tempo.reading.mbpm == Some(set.0) {
            self.looks.tempo.remove(&clip);
        } else {
            self.looks.tempo.insert(clip, set);
        }
        self.tracks_cache.clear();
    }

    /// Lets go of the strip's tempo of clips gone from the document, after every edit, undo
    /// and redo. Why: an undone placement gives its clip's id back, and the next clip given it
    /// showed (and Fit and Use acted on) a tempo nobody set for it.
    pub(super) fn keep_tempo_overrides(&mut self) {
        let clips = &self.session.project().playlist.clips;
        self.looks.tempo.retain(|id, _| clips.contains_key(id));
    }

    /// The ticks the part `played` holds at the sound's tempo: the reading's own when it came
    /// from the part's length (or the guess) and was not changed here, else
    /// round(frames · tempo · ppq / (60 000 · rate)).
    fn part_ticks(&self, frames: u64, sound: MilliBpm, tempo: &ClipTempo) -> Option<i64> {
        let exact = matches!(tempo.reading.source, Source::Length | Source::Guess);
        if tempo.mine.is_none() && exact {
            return tempo.reading.ticks;
        }
        let project = self.session.project();
        let ticks = half_up(
            u128::from(frames),
            u128::from(sound.0) * u128::from(project.ppq),
            60_000 * u128::from(project.sample_rate),
        )?;
        i64::try_from(ticks).ok().filter(|&ticks| ticks > 0)
    }

    /// Fit to song: the clip stretched so the beats of its part fill as many of the song's.
    fn fit_to_song(&mut self, clip: ClipId, tempo: &ClipTempo) {
        let Some(sound) = tempo.tempo() else {
            return;
        };
        let Some((frames, shortest)) = self.clip_file_frames(clip) else {
            return;
        };
        let project = self.session.project();
        let (Some(played), Some(start)) = (
            played(project, clip, frames),
            project.playlist.clips.get(&clip).map(|clip| clip.start),
        ) else {
            return;
        };
        let Some(ticks) = self.part_ticks(played.part.frames, sound, tempo) else {
            return;
        };
        let end = Ticks(start.0 + ticks);
        let fitted = clip_gesture::stretched(self.session.project(), clip, end, frames, shortest);
        match fitted {
            Ok(Some(edit)) => self.commit_as(edit, FIT_TO_SONG),
            Ok(None) => self.notice = Some("The clip fits the song already".to_owned()),
            refused => self.commit_stretch(refused),
        }
    }

    /// Use as song tempo: the song at the tempo the clip plays at, the clip trimmed to hold its
    /// part at it.
    fn use_as_song_tempo(&mut self, clip: ClipId, tempo: &ClipTempo) {
        let Some(sound) = tempo.tempo() else {
            return;
        };
        let Some((frames, _)) = self.clip_file_frames(clip) else {
            return;
        };
        let project = self.session.project();
        let Some(played) = played(project, clip, frames) else {
            return;
        };
        let song = tempo.plays_at.unwrap_or(sound);
        if !TEMPO_RANGE.contains(&song.0) {
            self.notice = Some(format!(
                "This clip plays at {} BPM; the song's tempo goes from {} to {} BPM",
                crate::ui::toolbar::format_tempo(song),
                TEMPO_RANGE.start() / 1000,
                TEMPO_RANGE.end() / 1000
            ));
            return;
        }
        let ticks = if played.stretch.is_some() {
            self.part_ticks(
                played.clip_frames,
                song,
                &ClipTempo {
                    mine: Some(song),
                    ..tempo.clone()
                },
            )
        } else {
            self.part_ticks(played.part.frames, sound, tempo)
        };
        let Some(ticks) = ticks else {
            return;
        };
        let Some(old) = project.playlist.clips.get(&clip) else {
            return;
        };
        let ClipItem::Audio { frame_offset, .. } = old.item else {
            return;
        };
        let mut edits = Vec::new();
        if song != project.tempo {
            edits.push(Edit::SetTempo { mbpm: song });
        }
        if Ticks(ticks) != old.length {
            edits.push(Edit::TrimAudioClip {
                clip,
                start: old.start,
                length: Ticks(ticks),
                frame_offset,
            });
        }
        if edits.is_empty() {
            self.notice = Some("The song is at this clip's tempo already".to_owned());
            return;
        }
        self.commit_as(Edit::Transaction(edits), USE_AS_SONG_TEMPO);
    }
}

#[cfg(test)]
mod tests {
    //! The strip's tempo on gen_p44_expected.py's projects: the readout from a loaded clip
    //! (the look worker included), ÷2 / ×2 / typed, and the two actions' documents, names and
    //! undo bytes, all as the generator states them.

    use std::path::Path;

    use dawsome_engine::project::ClipId;
    use dawsome_engine::time::{MilliBpm, Ticks};
    use dawsome_media::tempo::{Level, Reading, Source};
    use iced::mouse;

    use super::super::tests::{app_hosted, app_on};
    use super::super::{App, MediaMessage, Message, Panel};
    use crate::document::Host;
    use crate::project_file;
    use crate::ui::arranger::{PlaylistMessage, TempoAction};
    use crate::ui::clip_gesture;
    use crate::ui::playlist::tempo_words;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures");

    fn text(name: &str) -> String {
        std::fs::read_to_string(Path::new(FIXTURES).join(name)).expect("a p44 fixture")
    }

    fn document(app: &App) -> String {
        app.session.project().to_json().expect("serializes")
    }

    /// The generator's reading of a project's clip ("loop" or "long").
    fn expected(name: &str) -> Reading {
        let json: serde_json::Value =
            serde_json::from_str(&text("p44_expected.json")).expect("p44_expected.json parses");
        let r = &json["actions"][name];
        let level = match r[0].as_str() {
            Some("sure") => Level::Sure,
            Some("unsure") => Level::Unsure,
            other => panic!("a level the actions hold: {other:?}"),
        };
        let source = match r[1].as_str() {
            Some("length") => Source::Length,
            Some("beats") => Source::Beats,
            other => panic!("a source the actions hold: {other:?}"),
        };
        Reading {
            level,
            source,
            mbpm: r[2].as_u64().and_then(|m| u32::try_from(m).ok()),
            ticks: r[3].as_i64(),
        }
    }

    /// A double press on clip 1's body (tick 480 of the playlist alone), as a person opens the
    /// strip.
    fn open_strip(app: &mut App) {
        let _ = app.update(Message::Playlist(PlaylistMessage::TracksPressed {
            at: iced::Point::new(200.0, 24.0),
            button: mouse::Button::Left,
            double: true,
        }));
        assert_eq!(app.arranger.properties, Some(ClipId(1)));
    }

    fn opened(fixture: &str) -> App {
        let (mut app, _player) = app_on(&Path::new(FIXTURES).join(fixture));
        let _ = app.update(Message::TogglePanel(Panel::Playlist));
        open_strip(&mut app);
        app
    }

    fn tempo(app: &mut App, action: TempoAction) {
        let _ = app.update(Message::Playlist(PlaylistMessage::Tempo(action)));
    }

    // As the desktop runs it: the file loads on the look worker, which reads its marks; the
    // media timer brings them in, and the strip of the clip the double press opened reads the
    // loop's 128 BPM from its 2 bars (the generator's reading of p44_clip_loop), the song at
    // its starting 120 BPM.
    #[test]
    fn t1_a_loaded_loop_reads_its_tempo_through_the_worker() {
        let path = Path::new(FIXTURES).join("p44_clip_loop.json");
        let project = project_file::open(&path).expect("opens").project;
        let host = Host {
            background: true,
            ..Host::offline()
        };
        let (mut app, _player) = app_hosted(project, &path, host);
        let _ = app.update(Message::TogglePanel(Panel::Playlist));
        open_strip(&mut app);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while app.clip_tempo().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "the worker reads the loop"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
            let _ = app.update(Message::Media(MediaMessage::Tick));
        }
        let shown = app.clip_tempo().expect("read");
        assert_eq!(shown.reading, expected("loop"));
        assert_eq!(tempo_words(&shown), "128.0 BPM \u{b7} 2 bars");
        assert_eq!(app.session.project().tempo, MilliBpm(120_000));
    }

    // Fit to song: one step named so, the generator's document (the clip stretched to 192 000
    // frames, 2 bars at 120, its pitch kept); undo gives the first bytes back. Use as song
    // tempo: the song at 128 and the clip 768 ticks long, one step; undo the same.
    #[test]
    fn t2_fit_and_use_as_song_tempo_are_named_steps_with_exact_inverses() {
        for (name, fixture) in [("loop", "p44_clip_loop"), ("long", "p44_clip_long")] {
            let mut app = opened(&format!("{fixture}.json"));
            let before = document(&app);
            assert_eq!(
                before,
                text(&format!("{fixture}.json")),
                "{name}: opens as written"
            );
            assert_eq!(app.clip_tempo().map(|t| t.reading), Some(expected(name)));
            tempo(&mut app, TempoAction::Fit);
            assert_eq!(
                document(&app),
                text(&format!("{fixture}_fit.json")),
                "{name}: fit"
            );
            assert_eq!(app.session.history().undo_name(), Some(super::FIT_TO_SONG));
            assert_eq!(app.session.history().undo_len(), 1);
            // The loop's 2 bars fill 2 at 120 exactly; the long one's part fills 775 ticks
            // (775.47 rounded), so it plays at 128 000 · 181 800 / 193 803 = 120 071.6.
            let plays = if name == "loop" { 120_000 } else { 120_072 };
            let after_fit = app.clip_tempo().expect("still read");
            assert_eq!(
                after_fit.plays_at,
                Some(MilliBpm(plays)),
                "{name}: plays at"
            );
            let _ = app.update(Message::Undo);
            assert_eq!(document(&app), before, "{name}: fit undone");
            tempo(&mut app, TempoAction::UseAsSongTempo);
            assert_eq!(
                document(&app),
                text(&format!("{fixture}_use.json")),
                "{name}: use"
            );
            assert_eq!(
                app.session.history().undo_name(),
                Some(super::USE_AS_SONG_TEMPO)
            );
            let _ = app.update(Message::Undo);
            assert_eq!(document(&app), before, "{name}: use undone");
        }
    }

    // ÷2 and ×2 set the sound's tempo for the session (the document untouched, nothing to
    // undo); ×2 back to the reading's own tempo puts the reading back. A typed tempo too, and
    // one outside 10 to 522 BPM is refused with the reason.
    #[test]
    fn t3_halve_double_and_typed_override_the_reading_for_the_session() {
        let mut app = opened("p44_clip_loop.json");
        let before = document(&app);
        tempo(&mut app, TempoAction::Halve);
        let shown = app.clip_tempo().expect("read");
        assert_eq!(shown.mine, Some(MilliBpm(64_000)));
        assert_eq!(tempo_words(&shown), "64.0 BPM, as set here");
        tempo(&mut app, TempoAction::Double);
        assert_eq!(
            app.clip_tempo().and_then(|t| t.mine),
            None,
            "the reading again"
        );
        tempo(&mut app, TempoAction::Typed("87,5".to_owned()));
        tempo(&mut app, TempoAction::Submit);
        assert_eq!(
            app.clip_tempo().and_then(|t| t.mine),
            Some(MilliBpm(87_500))
        );
        tempo(&mut app, TempoAction::Typed("600".to_owned()));
        tempo(&mut app, TempoAction::Submit);
        assert_eq!(app.notice.as_deref(), Some("Tempo goes from 10 to 522 BPM"));
        assert_eq!(
            app.clip_tempo().and_then(|t| t.mine),
            Some(MilliBpm(87_500))
        );
        assert_eq!(document(&app), before);
        assert_eq!(app.session.history().undo_len(), 0, "no undo step");
        assert!(!app.session.history().is_dirty());
    }

    // Refusals leave the document and the history as they were: at a song of 10 BPM the loop
    // reads 64 (its half, the nearer 10) and would stretch 6.4 times to fit (past four); a clip playing at 1044 BPM (its sound
    // typed as 522 after a fit to half its length) cannot set the song's tempo.
    #[test]
    fn t4_a_stretch_past_four_times_or_a_tempo_past_the_range_is_refused() {
        let (mut app, _player) = app_on(&Path::new(FIXTURES).join("p44_clip_slow.json"));
        let _ = app.update(Message::TogglePanel(Panel::Playlist));
        assert!(
            app.open_clip_properties(ClipId(1)),
            "its clip is 60 ticks: opened by id"
        );
        let before = document(&app);
        tempo(&mut app, TempoAction::Fit);
        assert_eq!(document(&app), before);
        assert_eq!(
            app.notice.as_deref(),
            Some("A clip stretches from a quarter to four times its file")
        );
        assert_eq!(app.session.history().undo_len(), 0);
        let mut app = opened("p44_clip_loop.json");
        tempo(&mut app, TempoAction::Typed("60".to_owned()));
        tempo(&mut app, TempoAction::Submit);
        tempo(&mut app, TempoAction::Fit);
        assert_eq!(app.session.history().undo_len(), 1, "fitted to 360 ticks");
        tempo(&mut app, TempoAction::Typed("522".to_owned()));
        tempo(&mut app, TempoAction::Submit);
        let fitted = document(&app);
        tempo(&mut app, TempoAction::UseAsSongTempo);
        assert_eq!(document(&app), fitted);
        assert_eq!(app.session.history().undo_len(), 1);
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|n| n.contains("1044.0 BPM")),
            "{:?}",
            app.notice
        );
    }

    // A warped clip: Fit is the Alt edge drag's stretch to the same end (its markers scaled
    // by it), one step, and undo gives the markers back with the rest. p39_warp1's tone has no
    // beat, so its tempo is typed first (Fit stays dim until then).
    #[test]
    fn t5_a_warped_clip_fits_through_the_stretch_rule() {
        let (mut app, _player) = app_on(&Path::new(FIXTURES).join("p39_warp1.json"));
        let _ = app.update(Message::TogglePanel(Panel::Playlist));
        assert!(app.open_clip_properties(ClipId(1)));
        let before = document(&app);
        let shown = app.clip_tempo().expect("read");
        assert_eq!(shown.tempo(), None, "no tempo: Fit dim");
        tempo(&mut app, TempoAction::Fit);
        assert_eq!(document(&app), before);
        tempo(&mut app, TempoAction::Typed("90".to_owned()));
        tempo(&mut app, TempoAction::Submit);
        let (frames, shortest) = app.clip_file_frames(ClipId(1)).expect("loaded");
        let project = app.session.project().clone();
        let clip = &project.playlist.clips[&ClipId(1)];
        let played = super::played(&project, ClipId(1), frames).expect("an audio clip");
        let ticks = super::half_up(u128::from(played.part.frames), 90_000 * 96, 60_000 * 48_000)
            .expect("ticks");
        let end = Ticks(clip.start.0 + i64::try_from(ticks).expect("fits"));
        let edit = clip_gesture::stretched(&project, ClipId(1), end, frames, shortest);
        tempo(&mut app, TempoAction::Fit);
        let mut by_hand = project.clone();
        dawsome_engine::edit::apply(&mut by_hand, edit.expect("fits").expect("an edit"))
            .expect("applies");
        assert_eq!(app.session.project(), &by_hand);
        assert!(app
            .session
            .project()
            .playlist
            .warps
            .contains_key(&ClipId(1)));
        let _ = app.update(Message::Undo);
        assert_eq!(document(&app), before);
    }

    // The strip's tempo goes with its clip: ÷2 on a duplicate, the duplicate undone (its id
    // given back), then redone and placed again under that id: neither shows the ÷2, and the
    // strip reads the loop's own tempo again.
    #[test]
    fn t6_a_gone_clips_tempo_is_not_shown_on_the_next_clip_given_its_id() {
        let mut app = opened("p44_clip_loop.json");
        let duplicate = || dawsome_engine::edit::Edit::DuplicateClips {
            ids: vec![ClipId(1)],
            first: ClipId(2),
        };
        app.commit(duplicate());
        assert!(app.open_clip_properties(ClipId(2)));
        tempo(&mut app, TempoAction::Halve);
        assert_eq!(
            app.clip_tempo().and_then(|t| t.mine),
            Some(MilliBpm(64_000))
        );
        let _ = app.update(Message::Undo);
        assert!(
            !app.session
                .project()
                .playlist
                .clips
                .contains_key(&ClipId(2)),
            "the duplicate undone"
        );
        assert!(app.looks.tempo.is_empty(), "its tempo let go");
        let _ = app.update(Message::Redo);
        assert!(app.open_clip_properties(ClipId(2)));
        assert_eq!(app.clip_tempo().and_then(|t| t.mine), None, "redone");
        let _ = app.update(Message::Undo);
        app.commit(duplicate());
        assert!(app.open_clip_properties(ClipId(2)));
        let shown = app.clip_tempo().expect("read");
        assert_eq!(shown.mine, None, "placed again under the id");
        assert_eq!(shown.reading, expected("loop"));
    }
}
