//! The Meters window's life in the app: a window of its own beside the main one, as the Settings
//! window is. `App::panels.meters` says whether it is open (the digit 7 and the toolbar's Meters
//! button toggle it, its button lit while it is), and [`App::sync_meters_window`] opens and
//! closes its window to match after every message, so every path (its key, the button, Esc in
//! it, its X, the system closing it) needs no task of its own. Its size and place are kept in
//! the settings (`meters_window`) when it closes and when the app closes with it open, its
//! target (`loudness_target`) when it is chosen.
//!
//! What it shows is measured whether or not it is open: the player measures the master once
//! its stream starts (`Control::Meter`), and the app drains the records on the playhead's tick
//! and on the audio check (twice a second, which runs while nothing plays, so a note played
//! while stopped reaches the window and its moving meters start the tick). So the integrated
//! loudness and the range cover the whole song played since the window's Reset or the
//! document's opening, whenever the window was opened.
//!
//! The spectrum is the window's alone: made as it opens (`crate::spectrum`), the player told to
//! feed it the master's frames (`Control::Spectrum`) while it is open and stopped as it closes,
//! so the closed window costs the audio thread nothing. Its frames are read where the records
//! are; its Tilt is kept in the settings (`spectrum_tilt`) when switched.
//!
//! A scripted shot has no device to measure (`--show meters`): the window is then fed once from
//! an offline render of the song the export dialog plays first, as an export measures it, and
//! reads nothing live after, so its picture shows real readings however long the shot waits.

use std::time::{Duration, Instant};

use dawsome_engine::dsp::loudness::{Measurer, Programme, Record, Summary};
use dawsome_engine::project::InsertId;
use dawsome_engine::transport::Control;
use iced::{window, Element, Task};

use super::instrument::pop_out_level;
use super::{App, Message, WindowChange, LIVE_WAKE, PLAYHEAD_PERIOD};
use crate::desktop::{self, PopOut};
use crate::settings::WindowPlace;
use crate::spectrum::Spectrum;
use crate::ui::meters_layout::{invalid_samples_line, Target};
use crate::ui::meters_window::{self, MetersMessage, Shown};
use crate::ui::mixer_state::Meters;

/// How fast the peak meters fall from a peak: the usual digital meter's, a little slower than the
/// mixer's 24.
const FALL_DB_PER_SECOND: f32 = 20.0;

/// What the window measures and shows, open or not: the programme the records build, the peak
/// meters' ballistics, the clip marks, the target and whether the spectrum is tilted. Pure:
/// records and times in, what to show out.
pub(super) struct MetersState {
    programme: Programme,
    /// The programme's readings as of the last records taken: worked out once per take, not
    /// once per frame drawn (the integrated loudness gates every block of the song).
    summary: Summary,
    peaks: Meters,
    /// Each side went past 0 dBFS since the reset.
    clipped: [bool; 2],
    pub target: Target,
    pub tilt: bool,
}

impl MetersState {
    /// Nothing measured yet, at a project rate of `rate`, against `target`, the spectrum tilted
    /// when `tilt`.
    pub fn new(rate: u32, target: Target, tilt: bool) -> Self {
        let programme = Programme::new(rate);
        Self {
            summary: programme.summary(),
            programme,
            peaks: Meters::falling(FALL_DB_PER_SECOND),
            clipped: [false; 2],
            target,
            tilt,
        }
    }

    /// Takes in the records drained `now`: the programme absorbs each, and each side's peak
    /// meter takes the loudest sample among them (none: it falls).
    pub fn take(&mut self, records: &[Record], now: Instant) {
        let mut loudest = [0.0f32; 2];
        for record in records {
            self.programme.absorb(*record);
            for (most, peak) in loudest.iter_mut().zip(record.sample_peak) {
                *most = most.max(peak);
            }
        }
        for (clipped, most) in self.clipped.iter_mut().zip(loudest) {
            *clipped |= most > 1.0;
        }
        self.peaks.update(&[loudest], now);
        if !records.is_empty() {
            self.summary = self.programme.summary();
        }
    }

    /// The window's Reset: the integrated loudness, the range, the peaks' maxes and the clip
    /// marks are forgotten; the meters fall on as they were.
    pub fn reset(&mut self) {
        self.programme.reset();
        self.summary = self.programme.summary();
        self.clipped = [false; 2];
    }

    /// Another document opened at `rate`: another programme, measured from nothing.
    pub fn restart(&mut self, rate: u32) {
        *self = Self::new(rate, self.target, self.tilt);
    }

    /// Whether a meter or a hold mark still shows, so the window needs more updates.
    pub fn moving(&self) -> bool {
        self.peaks.moving()
    }

    pub fn shown(&self) -> Shown {
        let summary = &self.summary;
        Shown {
            levels: self.peaks.level(InsertId::MASTER),
            marks: self.peaks.peak_mark(InsertId::MASTER),
            clipped: self.clipped,
            readouts: [
                self.programme.momentary(),
                self.programme.short_term(),
                summary.integrated_lufs,
                summary.loudness_range_lu,
                summary.true_peak_dbtp,
                summary.sample_peak_dbfs,
            ],
            target: self.target,
            tilt: self.tilt,
        }
    }

    /// Samples measured as silence since the reset because they were not numbers.
    pub fn invalid_samples(&self) -> u64 {
        self.summary.non_finite_samples
    }

    /// The frames measured since the reset, as the programme counts them.
    #[cfg(test)]
    pub fn frames(&self) -> u64 {
        self.summary.frames
    }
}

/// The Meters window: its own window while it is open or opening, its place, and what it
/// measures.
pub(super) struct MetersWindow {
    pub window: Option<window::Id>,
    /// Where it opens: its size and position as it last was.
    pub place: WindowPlace,
    /// Whether its window was last asked to stay above every window.
    above: bool,
    pub state: MetersState,
    /// The records drained last, kept so draining reuses its room.
    drained: Vec<Record>,
    /// The spectrum while the window is open, and whether the player was last told to feed it.
    spectrum: Option<Spectrum>,
    spectrum_fed: bool,
    /// Fed once from an offline render for a scripted shot (`--show meters`): nothing played
    /// live is read into it.
    held: bool,
}

impl MetersWindow {
    /// Closed, opening at `place`, measuring a project at `rate` against `target`, the spectrum
    /// tilted when `tilt`.
    pub fn new(place: Option<WindowPlace>, rate: u32, target: Target, tilt: bool) -> Self {
        Self {
            window: None,
            place: place.unwrap_or_else(|| WindowPlace::first(PopOut::Meters)),
            above: false,
            state: MetersState::new(rate, target, tilt),
            drained: Vec::new(),
            spectrum: None,
            spectrum_fed: false,
            held: false,
        }
    }

    /// Another document opened at `rate`, on a new player: measured from nothing, its spectrum
    /// made again and the new player told to feed it while the window is open.
    pub fn restart(&mut self, rate: u32) {
        self.state.restart(rate);
        self.spectrum = None;
        self.spectrum_fed = false;
    }
}

impl App {
    /// Opens the Meters window's own window while Meters is open and closes it once it is not,
    /// keeping its place for the next opening; asks it to the app's level again when the
    /// app's windows were last asked to another.
    pub(super) fn sync_meters_window(&mut self) -> Task<Message> {
        let level = pop_out_level(self.windows_above);
        let restack = self.meters.above != self.windows_above;
        self.meters.above = self.windows_above;
        self.sync_spectrum();
        match (self.panels.meters, self.meters.window) {
            (true, None) => {
                let settings = desktop::pop_out_settings(
                    PopOut::Meters,
                    self.meters.place.size(PopOut::Meters),
                    self.meters.place.position(),
                    level,
                    self.zoom(),
                );
                let (id, opened) = window::open(settings);
                self.meters.window = Some(id);
                opened.discard()
            }
            (false, Some(id)) => {
                self.meters.window = None;
                self.remember_meters_place();
                window::close(id)
            }
            (true, Some(id)) if restack => window::set_level(id, level),
            _ => Task::none(),
        }
    }

    /// The Meters window's own events: its X, its closing and Esc in it close it; its size and
    /// place are kept.
    pub(super) fn meters_window_message(&mut self, message: &Message) {
        let place = &mut self.meters.place;
        match *message {
            Message::Windowed(_, WindowChange::Opened { size, position }) => {
                *place = WindowPlace::of(size, position.or(place.position()));
            }
            Message::Windowed(_, WindowChange::Resized(size)) => {
                *place = WindowPlace::of(size, place.position());
            }
            Message::Windowed(_, WindowChange::Moved(at)) => {
                *place = WindowPlace::of(place.size(PopOut::Meters), Some(at));
            }
            Message::WindowCloseRequested(_) | Message::Escape(_) => self.panels.meters = false,
            Message::WindowClosed(_) => {
                // Gone already: Meters is closed and its place kept.
                self.meters.window = None;
                self.panels.meters = false;
                self.remember_meters_place();
            }
            _ => {}
        }
    }

    /// Makes the spectrum and has the player feed it while the window is open; drops it and
    /// stops the feed once it is not.
    fn sync_spectrum(&mut self) {
        let open = self.panels.meters;
        if open == self.meters.spectrum_fed {
            return;
        }
        self.meters.spectrum_fed = open;
        self.meters.spectrum = open.then(|| {
            // Frames left on the ring from an earlier opening are sound long gone.
            self.session.read_spectrum(|_| {});
            Spectrum::new(self.session.project().sample_rate)
        });
        let result = self.session.send(Control::Spectrum(open));
        self.report(result);
    }

    /// Has the player measure the master from now on (its stream starting, at the app's start
    /// and with each new player), for the Meters window, open or not.
    pub(super) fn measure_master(&mut self) {
        let result = self.session.send(Control::Meter(true));
        self.report(result);
    }

    /// Keeps the Meters window's place in the settings for its next opening.
    pub(super) fn remember_meters_place(&mut self) {
        let place = Some(self.meters.place.system(self.zoom()));
        if self.settings.meters_window != place {
            self.settings.meters_window = place;
            self.save_settings();
        }
    }

    /// Something the Meters window asked: Reset, or another target (kept in the settings).
    pub(super) fn meters_message(&mut self, message: MetersMessage) {
        match message {
            MetersMessage::Reset => self.meters.state.reset(),
            MetersMessage::Target(target) => {
                self.meters.state.target = target;
                if self.settings.loudness_target() != target {
                    self.settings.set_loudness_target(target);
                    self.save_settings();
                }
            }
            MetersMessage::Tilt(on) => {
                self.meters.state.tilt = on;
                if self.settings.spectrum_tilt() != on {
                    self.settings.set_spectrum_tilt(on);
                    self.save_settings();
                }
            }
        }
    }

    /// `--show meters`: the window open and fed what an offline render of the song the export
    /// dialog plays first measures ([`App::render_for_shot`]), as if it had been open while the
    /// song played: at each playhead tick of the song's own time the records made by then go to
    /// the programme and the peak meters, the frames to the spectrum. Nothing played live is read
    /// after, so a shot shows the song's end however long it waits.
    pub(super) fn show_meters_at_start(&mut self) -> Result<(), String> {
        self.panels.meters = true;
        self.sync_spectrum();
        let rate = f64::from(self.session.project().sample_rate);
        let mut measurer = Measurer::new(self.session.project().sample_rate);
        let mut records = Vec::new();
        // Each tick: the records made by then, and when it falls.
        let mut ticks = Vec::new();
        let mut spectrum = self.meters.spectrum.take();
        let start = Instant::now();
        let (mut played, mut next_tick) = (0u64, PLAYHEAD_PERIOD);
        self.render_for_shot(&mut |frames| {
            measurer.process(frames, true, &mut |record| records.push(record));
            played += frames.len() as u64;
            let at = Duration::from_secs_f64(played as f64 / rate);
            if let Some(spectrum) = &mut spectrum {
                frames.iter().for_each(|&frame| spectrum.push(frame));
                if at >= next_tick {
                    spectrum.update(start + at);
                }
            }
            if at >= next_tick {
                ticks.push((records.len(), start + at));
                next_tick = at + PLAYHEAD_PERIOD;
            }
        })?;
        measurer.finish(&mut |record| records.push(record));
        let end = start + Duration::from_secs_f64(played as f64 / rate);
        ticks.push((records.len(), end));
        let mut from = 0;
        for (to, now) in ticks {
            self.meters.state.take(&records[from..to], now);
            from = to;
        }
        self.meters.spectrum = spectrum;
        self.meters.held = true;
        Ok(())
    }

    /// Drains the meter's records the player made since the last drain into what the window
    /// shows, open or not, and the spectrum's frames into the spectrum while it is open: on the
    /// playhead's tick and on the audio check. A window fed for a shot reads none.
    pub(super) fn read_meter_records(&mut self) {
        if self.meters.held {
            return;
        }
        let now = Instant::now();
        let mut drained = std::mem::take(&mut self.meters.drained);
        drained.clear();
        self.session.read_meter_records(&mut drained);
        self.meters.state.take(&drained, now);
        self.meters.drained = drained;
        if let Some(spectrum) = &mut self.meters.spectrum {
            self.session.read_spectrum(|frame| spectrum.push(frame));
            spectrum.update(now);
        }
    }

    /// Whether the playhead's tick runs for the Meters window: while it is open and a meter or
    /// a curve of the spectrum still shows, or a key or port played a note in the last
    /// [`LIVE_WAKE`] (the meters then answer it at once, not at the next audio check).
    pub(super) fn meters_moving(&self) -> bool {
        let played = self
            .live_wake
            .is_some_and(|when| when.elapsed() < LIVE_WAKE);
        let state = &self.meters.state;
        let curves = self
            .meters
            .spectrum
            .as_ref()
            .is_some_and(|spectrum| spectrum.moving(state.tilt));
        self.panels.meters && (state.moving() || curves || played)
    }

    /// What the Meters window shows.
    pub(super) fn meters_window_view(&self) -> Element<'_, Message> {
        let state = &self.meters.state;
        meters_window::view(
            state.shown(),
            self.meters.spectrum.as_ref(),
            invalid_samples_line(state.invalid_samples()),
        )
    }

    /// The Meters window's title, the main window's way: "Meters - Dawsome".
    pub(super) fn meters_title(&self) -> String {
        "Meters - Dawsome".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dawsome_engine::dsp::loudness::{Measurer, Record};

    use super::*;

    /// The records of `seconds` of a 1 kHz sine at `amplitude` on both sides at 48 kHz,
    /// `playing` or not.
    fn tone(seconds: u32, amplitude: f32, playing: bool) -> Vec<Record> {
        let frames: Vec<[f32; 2]> = (0..seconds * 48_000)
            .map(|n| {
                let x = (2.0 * std::f64::consts::PI * 1000.0 * f64::from(n) / 48_000.0).sin();
                [(f64::from(amplitude) * x) as f32; 2]
            })
            .collect();
        let mut records = Vec::new();
        Measurer::new(48_000).process(&frames, playing, &mut |record| records.push(record));
        records
    }

    // A −20 dBFS sine (amplitude 0.1) played for 5 s: the readouts all read; a peak meter
    // shows it at once; the readouts are its loudness and peaks.
    #[test]
    fn records_taken_fill_the_readouts_and_the_meters() {
        let mut state = MetersState::new(48_000, Target::Streaming, false);
        let shown = state.shown();
        assert_eq!(
            shown.readouts, [None; 6],
            "nothing measured: every readout reads —"
        );
        let now = Instant::now();
        state.take(&tone(5, 0.1, true), now);
        let shown = state.shown();
        assert!(
            shown.readouts.iter().all(Option::is_some),
            "{:?}",
            shown.readouts
        );
        // EBU Tech 3341's −23 dBFS stereo 1 kHz sine reads −23.0 (−22.9933 by BS.1770's own
        // filter, spec §2); 3 dB louder, −19.9933.
        let integrated = shown.readouts[2].expect("integrated");
        assert!((integrated - -19.9933).abs() < 0.01, "{integrated}");
        assert!(
            (shown.levels[0] - 0.1).abs() < 1e-4,
            "the meter rose at once: {:?}",
            shown
        );
        assert!(state.moving());
        assert_eq!(shown.clipped, [false; 2]);
    }

    // The peak meters fall 20 dB/s after the hold: 1 s of silence after a 0.1 peak shows
    // 0.1 · 10^(−20/20) = 0.01; the hold mark stays 1.5 s then drops to the level.
    #[test]
    fn the_peak_meters_fall_20_db_a_second() {
        let mut state = MetersState::new(48_000, Target::Streaming, false);
        let start = Instant::now();
        state.take(&tone(1, 0.1, true), start);
        state.take(&[], start + Duration::from_secs(1));
        let shown = state.shown();
        assert!((shown.levels[0] - 0.01).abs() < 1e-5, "{:?}", shown.levels);
        assert!((shown.marks[0] - 0.1).abs() < 1e-4, "held within 1.5 s");
        state.take(&[], start + Duration::from_millis(1600));
        let shown = state.shown();
        assert!(
            shown.marks[0] < 0.01,
            "the hold mark let go: {:?}",
            shown.marks
        );
        // 3 s more: 0.01 → 0.00001, under the −60 dB floor; nothing moves.
        state.take(&[], start + Duration::from_millis(4600));
        assert!(!state.moving());
    }

    // A sample past full scale on the left lights its clip mark alone, until the Reset.
    #[test]
    fn a_clip_mark_stays_lit_until_the_reset() {
        let mut state = MetersState::new(48_000, Target::Streaming, false);
        let mut records = tone(1, 0.5, true);
        records[10].sample_peak = [1.2, 0.5];
        let now = Instant::now();
        state.take(&records, now);
        assert_eq!(state.shown().clipped, [true, false]);
        state.take(&tone(1, 0.1, true), now + Duration::from_secs(5));
        assert_eq!(state.shown().clipped, [true, false], "still lit");
        state.reset();
        assert_eq!(state.shown().clipped, [false, false]);
    }

    // Reset forgets the programme, its readings and the maxes; Play does not (the records of
    // a new run only restart the momentary and short-term windows).
    #[test]
    fn reset_forgets_the_programme_and_a_new_run_does_not() {
        let mut state = MetersState::new(48_000, Target::Streaming, false);
        let now = Instant::now();
        state.take(&tone(5, 0.1, true), now);
        let before = state.shown().readouts;
        // A second run, as after Stop and Play: its first record starts it.
        state.take(&tone(1, 0.1, true), now);
        let after = state.shown().readouts;
        assert!(
            after[2].is_some() && after[4].is_some(),
            "the second run kept I and TP"
        );
        assert_eq!(after[4], before[4], "the same true peak max");
        state.reset();
        assert_eq!(state.shown().readouts, [None; 6], "everything forgotten");
    }

    // Records made while stopped move the meters and the momentary loudness, not the
    // integrated loudness (a note played between takes stays out of the song's reading).
    #[test]
    fn records_made_while_stopped_stay_out_of_the_integrated_loudness() {
        let mut state = MetersState::new(48_000, Target::Streaming, false);
        state.take(&tone(5, 0.1, false), Instant::now());
        let shown = state.shown();
        assert!(shown.readouts[0].is_some() && shown.levels[0] > 0.0);
        assert_eq!(shown.readouts[2], None);
        assert!(
            shown.readouts[5].is_some(),
            "the sample peak max counts every record"
        );
    }

    // A new document measures from nothing, its target kept.
    #[test]
    fn a_new_document_restarts_the_programme() {
        let mut state = MetersState::new(48_000, Target::Broadcast, false);
        let mut records = tone(5, 0.1, true);
        records[3].non_finite = 7;
        state.take(&records, Instant::now());
        assert_eq!(state.invalid_samples(), 7);
        state.restart(44_100);
        assert_eq!(state.shown().readouts, [None; 6]);
        assert_eq!(state.invalid_samples(), 0);
        assert_eq!(state.target, Target::Broadcast);
    }
}

#[cfg(test)]
mod app_tests {
    use std::path::Path;
    use std::time::Duration;

    use dawsome_engine::transport::Control;
    use iced::{window, Point, Size};

    use super::super::tests::{app_hosted, app_on};
    use super::super::FileMessage;
    use super::*;
    use crate::document::Host;
    use crate::settings::Settings;
    use crate::ui::panels::Panel;

    const F1: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/f1_four_on_floor.json"
    );

    // The app has the player measure from its start, and the records reach the window's
    // programme on the playhead's tick and on the audio check, which runs while nothing plays:
    // F1 at 44.1 kHz, 1 s stopped, drained by the check; 0.5 s more, by a tick.
    #[test]
    fn the_master_is_measured_from_the_start_and_drained_by_tick_and_check() {
        let (mut app, mut player) = app_on(Path::new(F1));
        assert!(app.session.controls_sent().contains(&Control::Meter(true)));
        let mut out = vec![[0.0f32; 2]; 441];
        for _ in 0..100 {
            player.process(&mut out);
        }
        let _ = app.update(Message::AudioCheck);
        assert_eq!(app.meters.state.frames(), 44_100, "1 s of records drained");
        for _ in 0..50 {
            player.process(&mut out);
        }
        let _ = app.update(Message::Tick);
        assert_eq!(app.meters.state.frames(), 66_150);
    }

    // The tick runs for the window while it is open and a meter shows (or a key was just
    // played), and rests once the meters fell: the idle window costs only the audio check.
    #[test]
    fn the_window_ticks_while_its_meters_move_and_rests_when_they_fell() {
        let (mut app, _player) = app_on(Path::new(F1));
        let now = Instant::now();
        let loud = Record {
            power: 0.0,
            frames: 441,
            sample_peak: [0.5; 2],
            true_peak: [0.5; 2],
            non_finite: 0,
            start: true,
            last: false,
            playing: false,
        };
        app.meters.state.take(&[loud], now);
        assert!(!app.meters_moving(), "closed, the window asks for no tick");
        app.panels.meters = true;
        assert!(app.meters_moving(), "open and lit");
        // 0.5 → under −60 dB takes 54 dB, 2.7 s at 20 dB/s, after the 1.5 s hold.
        app.meters
            .state
            .take(&[], now + Duration::from_millis(1600));
        app.meters.state.take(&[], now + Duration::from_secs(5));
        assert!(!app.meters_moving(), "fallen: no tick");
        app.live_wake = Some(Instant::now());
        assert!(
            app.meters_moving(),
            "a key just played: ticks, to show it at once"
        );
    }

    // 7 (the key's message) and the Edit menu's row open it; its place and its target are
    // kept in the settings, the target written only when not −14, and a later start opens it
    // there against that target.
    #[test]
    fn its_place_and_target_are_kept_in_the_settings() {
        let dir = std::env::temp_dir().join(format!("dawsome-meters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("dawsome/settings.json");
        let mut host = Host::offline();
        host.settings_file = Some(file.clone());
        host.saves_settings = true;
        let project = || {
            crate::project_file::open(Path::new(F1))
                .expect("opens")
                .project
        };
        let (mut app, _player) = app_hosted(project(), Path::new(F1), host.clone());
        app.set_main_window(window::Id::unique());
        assert_eq!(
            app.meters.place.size(PopOut::Meters),
            crate::ui::meters_layout::WINDOW_SIZE
        );
        let _ = app.update(Message::TogglePanel(Panel::Meters));
        let id = app.meters.window.expect("open");
        assert_eq!(app.window_title(id), "Meters - Dawsome");
        let _ = app.update(Message::Windowed(
            id,
            WindowChange::Resized(Size::new(800.0, 520.0)),
        ));
        let _ = app.update(Message::Windowed(
            id,
            WindowChange::Moved(Point::new(30.0, 40.0)),
        ));
        let _ = app.update(Message::Meters(MetersMessage::Target(Target::Broadcast)));
        let _ = app.update(Message::Meters(MetersMessage::Tilt(true)));
        let _ = app.update(Message::Escape(id));
        assert!(!app.panels.meters && app.meters.window.is_none());
        let kept = Settings::load(Some(&file));
        let place = WindowPlace::of(Size::new(800.0, 520.0), Some(Point::new(30.0, 40.0)));
        assert_eq!(kept.meters_window, Some(place));
        assert_eq!(kept.loudness_target(), Target::Broadcast);
        let written = |file: &std::path::Path| -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(file).expect("written")).expect("JSON")
        };
        assert_eq!(written(&file)["loudness_target"], -23);
        assert_eq!(written(&file)["spectrum_tilt"], true);
        let (mut later, _player) = app_hosted(project(), Path::new(F1), host);
        assert_eq!(later.meters.place, place);
        assert_eq!(later.meters.state.target, Target::Broadcast);
        assert!(later.meters.state.tilt && later.meters.state.shown().tilt);
        let _ = later.update(Message::Meters(MetersMessage::Target(Target::Streaming)));
        let _ = later.update(Message::Meters(MetersMessage::Tilt(false)));
        assert!(
            written(&file).get("loudness_target").is_none()
                && written(&file).get("spectrum_tilt").is_none(),
            "the defaults are written as nothing"
        );
        std::fs::remove_dir_all(&dir).expect("removed");
    }

    // Reset forgets the programme; a new document does too, and the window's target stays.
    #[test]
    fn reset_and_a_new_document_forget_the_programme() {
        let (mut app, mut player) = app_on(Path::new(F1));
        let mut out = vec![[0.0f32; 2]; 441];
        let mut fill = |app: &mut App, player: &mut dawsome_engine::realtime::Player| {
            for _ in 0..10 {
                player.process(&mut out);
            }
            let _ = app.update(Message::Tick);
        };
        fill(&mut app, &mut player);
        assert!(app.meters.state.frames() > 0);
        let _ = app.update(Message::Meters(MetersMessage::Reset));
        assert_eq!(app.meters.state.frames(), 0, "Reset");
        fill(&mut app, &mut player);
        let _ = app.update(Message::Meters(MetersMessage::Target(Target::Quieter)));
        assert!(app.meters.state.frames() > 0);
        let _ = app.update(Message::File(FileMessage::New));
        assert_eq!(app.meters.state.frames(), 0, "a new document");
        assert_eq!(app.meters.state.target, Target::Quieter);
    }

    // The spectrum is the open window's alone: the player is told to feed it as the window
    // opens (a note played while stopped then shows, and the window ticks while it does) and to
    // stop as it closes, the spectrum gone with it; a new document's player is told afresh.
    #[test]
    fn the_spectrum_is_fed_only_while_the_window_is_open() {
        let (mut app, mut player) = app_on(Path::new(F1));
        app.set_main_window(window::Id::unique());
        let fed =
            |app: &App, on: bool| app.session.controls_sent().contains(&Control::Spectrum(on));
        assert!(
            !fed(&app, true) && app.meters.spectrum.is_none(),
            "closed: no feed"
        );
        let _ = app.update(Message::TogglePanel(Panel::Meters));
        assert!(fed(&app, true) && app.meters.spectrum.is_some());
        let note = Control::LiveNoteOn {
            key: 60,
            velocity: 1.0,
        };
        app.session.send(note).expect("room");
        let mut out = vec![[0.0f32; 2]; 441];
        // The test's sounds are one-sample impulses: 0.05 s keeps it inside the spectrum's
        // newest 4096 frames, where it reads about −60 dB in every bin.
        for _ in 0..5 {
            player.process(&mut out);
        }
        let _ = app.update(Message::Tick);
        let spectrum = app.meters.spectrum.as_ref().expect("open");
        assert!(
            spectrum
                .shown_bins()
                .any(|bin| spectrum.shown(bin, false) > crate::spectrum::SHOWN_FLOOR_DB),
            "the note shows on the curve"
        );
        assert!(app.meters_moving());
        let id = app.meters.window.expect("open");
        let _ = app.update(Message::Escape(id));
        assert!(
            fed(&app, false) && app.meters.spectrum.is_none(),
            "closed: fed no more"
        );
        let _ = app.update(Message::TogglePanel(Panel::Meters));
        let _ = app.update(Message::File(FileMessage::New));
        assert!(fed(&app, true), "the new player feeds the open window");
        assert!(app.meters.spectrum.is_some());
    }
}
