//! The piano roll's key edits: the arrows move the selected notes a semitone, an
//! octave (Shift) or the snap along time; Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste them.
//! Each edit is one undo step. The clipboard holds the notes last copied or cut, whatever
//! pattern and channel they came from, and a paste puts them on the channel the roll shows:
//! at the playhead while the song plays, else where the grid was last clicked (moved on past
//! each paste, so pasting again lays the copies end to end).

use dawsome_engine::time::{Ticks, SWING_RANGE};

use super::App;
use crate::ui::note_gesture::{snap_down, Target};
use crate::ui::roll::{
    left_and_merged, ArpLine, ArpMessage, ChordLine, ChordMessage, HelperForm, NoteEdit,
    QuantizeMerges, QuantizeMessage, Roll, StrumLine, StrumMessage,
};

impl App {
    /// Carries out `edit` on the piano roll's notes, while it is open.
    pub(super) fn note_edit(&mut self, edit: NoteEdit) {
        if !self.panels.piano_roll {
            return;
        }
        self.roll.cancel_gesture();
        let Some(target) = Target::of(self.session.project(), self.pattern, self.selected_channel)
        else {
            return;
        };
        let commit = match edit {
            NoteEdit::Transpose(keys) => self.roll.transpose_selected(&target, keys),
            NoteEdit::Nudge(units) => self.roll.nudge_selected(&target, units),
            NoteEdit::Copy => {
                if let Some(clip) = self.roll.copy_selected(&target) {
                    self.clipboard = Some(clip);
                }
                None
            }
            NoteEdit::Cut => match self.roll.copy_selected(&target) {
                Some(clip) => {
                    self.clipboard = Some(clip);
                    self.roll.delete_selected(&target)
                }
                None => None,
            },
            NoteEdit::Paste => {
                let at = self.paste_tick(&target);
                match &self.clipboard {
                    Some(clip) => self.roll.paste(&target, clip, at),
                    None => None,
                }
            }
            NoteEdit::Delete => Roll::delete_selected(&self.roll, &target),
            NoteEdit::Duplicate => Roll::duplicate_selected(&self.roll, &target),
            NoteEdit::Chop
            | NoteEdit::Glue
            | NoteEdit::Legato
            | NoteEdit::Reverse
            | NoteEdit::Invert
            | NoteEdit::Humanize => self.roll.operate(&target, edit),
            NoteEdit::ScaleStep(up) => {
                let scale = self.roll.chord_scale(self.session.project().key);
                let name = if up {
                    "Scale step up"
                } else {
                    "Scale step down"
                };
                match scale.map(|scale| self.roll.scale_step_commit(&target, scale, up)) {
                    Some(Ok(stepped)) => {
                        if let Some(commit) = stepped.commit {
                            self.commit_notes_named(commit, Some(name));
                        }
                        // The notes it did not move, as Strum's line says them; the toolbar cuts
                        // the notice short when the window is narrow.
                        if let Some(counts) = left_and_merged(stepped.left, stepped.merged) {
                            self.notice = Some(format!("{name}: {counts}"));
                        }
                    }
                    Some(Err(_)) => {
                        let edge = if up { "above key 127" } else { "below key 0" };
                        self.notice = Some(format!("No note moved: one would go {edge}."));
                    }
                    // No Scale on the roll and no key (the rows are greyed).
                    None => {}
                }
                return;
            }
        };
        if let Some(commit) = commit {
            self.commit_notes(commit);
        }
    }

    /// The Quantize dialog: opened with the last choice, changed, applied as one edit (and kept
    /// for the next opening), or put away. While it is open the piano roll previews its choice
    /// on the notes as they were when it opened, and the document stays as it is.
    pub(super) fn quantize_message(&mut self, message: QuantizeMessage) {
        let form = &mut self.quantize_form;
        match message {
            QuantizeMessage::Open => {
                self.roll.menu = None;
                // One helper window at a time: the Chord or Arpeggiate window goes unapplied.
                self.helper = None;
                *form = Some(self.roll.quantize);
                let target =
                    Target::of(self.session.project(), self.pattern, self.selected_channel);
                self.roll.hold_originals(target.as_ref(), false);
            }
            QuantizeMessage::Grid(grid) => form.iter_mut().for_each(|form| form.grid = grid),
            QuantizeMessage::Strength(value) => {
                form.iter_mut()
                    .for_each(|form| form.strength = value.min(100));
            }
            QuantizeMessage::Swing(tenths) => {
                let tenths = tenths.clamp(*SWING_RANGE.start(), *SWING_RANGE.end());
                form.iter_mut().for_each(|form| form.swing_tenths = tenths);
            }
            QuantizeMessage::Ends(ends) => form.iter_mut().for_each(|form| form.ends = ends),
            QuantizeMessage::Cancel => {
                self.close_quantize();
            }
            QuantizeMessage::Apply => {
                let Some(chosen) = form.take() else {
                    return;
                };
                self.roll.quantize = chosen;
                self.note_command(|roll, target| roll.quantize_commit(target, chosen));
                self.roll.drop_originals();
            }
        }
    }

    /// Puts the Quantize dialog away unapplied, with the notes it held: whether it was open.
    pub(super) fn close_quantize(&mut self) -> bool {
        self.roll.drop_originals();
        self.quantize_form.take().is_some()
    }

    /// The Chord window: opened with the last choice applied, changed (the roll previewing it
    /// on the notes as they were when it opened), applied as one undo step named "Chord" (the
    /// choice kept for the next opening), or put away. Applying while the cap refuses the
    /// preview does nothing: the window stays, its line saying why.
    pub(super) fn chord_message(&mut self, message: ChordMessage) {
        let form = match self.helper.as_mut() {
            Some(HelperForm::Chord(form)) => Some(form),
            _ => None,
        };
        match message {
            ChordMessage::Open => self.open_helper(HelperForm::Chord(self.roll.chord)),
            ChordMessage::InKey(on) => form.into_iter().for_each(|form| form.in_key = on),
            ChordMessage::Stack(stack) => form.into_iter().for_each(|form| form.stack = stack),
            ChordMessage::Shape(shape) => form.into_iter().for_each(|form| form.shape = shape),
            ChordMessage::Inversion(n) => form.into_iter().for_each(|form| form.inversion = n),
            ChordMessage::Voicing(open) => form.into_iter().for_each(|form| form.open = open),
            ChordMessage::Close => {
                self.close_helper();
            }
            ChordMessage::Apply => {
                let Some(&mut form) = form else {
                    return;
                };
                if self.chord_line().is_some_and(|line| line.refused.is_some()) {
                    return;
                }
                self.helper = None;
                self.roll.chord = form;
                let key = self.session.project().key;
                self.note_command_named(Some("Chord"), |roll, target| {
                    roll.chord_commit(target, form, key)
                });
                self.roll.drop_originals();
            }
        }
    }

    /// Opens the Chord window at start, for a scripted run's shot (`--chord-window`).
    pub fn show_chord_at_start(&mut self) {
        self.chord_message(ChordMessage::Open);
    }

    /// Opens the Arpeggiate window at start, for a scripted run's shot
    /// (`--arpeggiate-window`).
    pub fn show_arpeggiate_at_start(&mut self) {
        self.arpeggiate_message(ArpMessage::Open);
    }

    /// Opens the Strum window at start, for a scripted run's shot (`--strum-window`).
    pub fn show_strum_at_start(&mut self) {
        self.strum_message(StrumMessage::Open);
    }

    /// The Strum window: opened with the last choice applied, changed (the roll previewing it
    /// on the notes as they were when it opened), applied as one undo step named "Strum" (the
    /// choice kept for the next opening), or put away. Applying while the cap refuses the
    /// preview does nothing: the window stays, its line saying why.
    pub(super) fn strum_message(&mut self, message: StrumMessage) {
        use dawsome_engine::notes::{CURVE_RANGE, DELAY_RANGE};
        let form = match self.helper.as_mut() {
            Some(HelperForm::Strum(form)) => Some(form),
            _ => None,
        };
        match message {
            StrumMessage::Open => self.open_helper(HelperForm::Strum(self.roll.strum)),
            StrumMessage::Direction(direction) => {
                form.into_iter().for_each(|f| f.direction = direction);
            }
            StrumMessage::Delay(delay) => form
                .into_iter()
                .for_each(|f| f.delay = delay.clamp(*DELAY_RANGE.start(), *DELAY_RANGE.end())),
            StrumMessage::Curve(curve) => form
                .into_iter()
                .for_each(|f| f.curve = curve.clamp(*CURVE_RANGE.start(), *CURVE_RANGE.end())),
            StrumMessage::KeepEnds(on) => form.into_iter().for_each(|f| f.keep_ends = on),
            StrumMessage::Close => {
                self.close_helper();
            }
            StrumMessage::Apply => {
                let Some(&mut form) = form else {
                    return;
                };
                if self.strum_line().is_some_and(|line| line.refused.is_some()) {
                    return;
                }
                self.helper = None;
                self.roll.strum = form;
                self.note_command_named(Some("Strum"), |roll, target| {
                    roll.strum_commit(target, form)
                });
                self.roll.drop_originals();
            }
        }
    }

    /// The open Strum window's line under its controls; none while it is closed or the roll
    /// shows another pattern or channel than the one it opened on.
    pub(super) fn strum_line(&self) -> Option<StrumLine> {
        let Some(HelperForm::Strum(form)) = self.helper else {
            return None;
        };
        let target = Target::of(self.session.project(), self.pattern, self.selected_channel)?;
        let previewed = self.roll.strum_preview(&target, form)?;
        Some(StrumLine {
            chords: previewed.chords,
            left: previewed.left,
            merged: previewed.merged,
            refused: previewed.refused,
        })
    }

    /// Opens the helper window `form` (Chord, Arpeggiate, Strum) on the roll's pattern and
    /// channel: the notes menu goes, Quantize and any other helper window go unapplied, and the
    /// notes it acts on are held (with nothing selected, those starting inside the pattern).
    fn open_helper(&mut self, form: HelperForm) {
        self.roll.menu = None;
        self.close_quantize();
        self.helper = Some(form);
        let target = Target::of(self.session.project(), self.pattern, self.selected_channel);
        self.roll.hold_originals(target.as_ref(), true);
    }

    /// The Arpeggiate window: opened with the last choice applied, changed (the roll previewing
    /// it on the notes as they were when it opened), applied as one undo step named "Arpeggiate"
    /// (the choice, Random's seed with it, kept for the next opening), or put away. Applying
    /// while the cap refuses the preview does nothing: the window stays, its line saying why.
    pub(super) fn arpeggiate_message(&mut self, message: ArpMessage) {
        use dawsome_engine::notes::{GATE_RANGE, OCTAVE_RANGE};
        let form = match self.helper.as_mut() {
            Some(HelperForm::Arpeggiate(form)) => Some(form),
            _ => None,
        };
        match message {
            ArpMessage::Open => self.open_helper(HelperForm::Arpeggiate(self.roll.arpeggio)),
            ArpMessage::Pattern(pattern) => form.into_iter().for_each(|f| f.pattern = pattern),
            ArpMessage::Rate(rate) => form.into_iter().for_each(|f| f.rate = rate),
            ArpMessage::Gate(gate) => form
                .into_iter()
                .for_each(|f| f.gate = gate.clamp(*GATE_RANGE.start(), *GATE_RANGE.end())),
            ArpMessage::Octaves(octaves) => form.into_iter().for_each(|f| {
                f.octaves = octaves.clamp(*OCTAVE_RANGE.start(), *OCTAVE_RANGE.end());
            }),
            ArpMessage::Reroll => form
                .into_iter()
                .for_each(|f| f.seed = f.seed.wrapping_add(1)),
            ArpMessage::Close => {
                self.close_helper();
            }
            ArpMessage::Apply => {
                let Some(&mut form) = form else {
                    return;
                };
                if self
                    .arpeggio_line()
                    .is_some_and(|line| line.refused.is_some())
                {
                    return;
                }
                self.helper = None;
                self.roll.arpeggio = form;
                self.note_command_named(Some("Arpeggiate"), |roll, target| {
                    roll.arpeggio_commit(target, form)
                });
                self.roll.drop_originals();
            }
        }
    }

    /// The open Arpeggiate window's line under its controls; none while it is closed or the
    /// roll shows another pattern or channel than the one it opened on.
    pub(super) fn arpeggio_line(&self) -> Option<ArpLine> {
        let Some(HelperForm::Arpeggiate(form)) = self.helper else {
            return None;
        };
        let target = Target::of(self.session.project(), self.pattern, self.selected_channel)?;
        let previewed = self.roll.arpeggio_preview(&target, form)?;
        Some(ArpLine {
            chords: previewed.chords,
            left: previewed.left,
            short: previewed.short,
            refused: previewed.refused,
        })
    }

    /// Puts the open helper window (Chord, Arpeggiate) away unapplied, with the notes it held:
    /// whether one was open.
    pub(super) fn close_helper(&mut self) -> bool {
        if self.helper.take().is_none() {
            return false;
        }
        self.roll.drop_originals();
        true
    }

    /// The open Chord window's line under its controls; none while it is closed or the roll
    /// shows another pattern or channel than the one it opened on.
    pub(super) fn chord_line(&self) -> Option<ChordLine> {
        let Some(HelperForm::Chord(form)) = self.helper else {
            return None;
        };
        let project = self.session.project();
        let target = Target::of(project, self.pattern, self.selected_channel)?;
        let previewed = self.roll.chord_preview(&target, form, project.key)?;
        Some(ChordLine {
            chords: previewed.chords,
            left: previewed.left,
            blocked: previewed.blocked,
            refused: previewed.refused,
        })
    }

    /// Whether the Chord window can stack in a key: the strip's Scale or the project's key is
    /// set.
    pub(super) fn chord_keyed(&self) -> bool {
        self.roll.chord_scale(self.session.project().key).is_some()
    }

    /// How many notes the open Quantize dialog's preview merges, for its line under the
    /// controls.
    pub(super) fn quantize_merges(&self) -> Option<QuantizeMerges> {
        let form = self.quantize_form?;
        let target = Target::of(self.session.project(), self.pattern, self.selected_channel)?;
        self.roll.quantize_merges(&target, form)
    }

    /// Where a paste lands in `target`'s pattern: the playhead while the song plays (where it
    /// falls in the pattern, moved down to the snap), else the tick last clicked in the grid.
    fn paste_tick(&self, target: &Target) -> Ticks {
        match self.playhead {
            Some(tick) => {
                let within = Ticks(tick.0.rem_euclid(target.end().0.max(1)));
                snap_down(within, self.roll.snap.unit(&self.roll.view))
            }
            None => self.roll.paste_at(target.pattern),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use dawsome_engine::project::{ChannelId, PatternId};
    use dawsome_engine::realtime::Player;
    use dawsome_engine::time::Ticks;
    use iced::keyboard::key::{Code, Named};
    use iced::keyboard::{Key, Modifiers};
    use iced::{mouse, window, Point, Size};

    use super::super::key_input::KeyInput;
    use super::super::tests::app_on;
    use super::super::widget_events::Window;
    use super::super::{App, Message, Panel, PatternMessage};
    use crate::keys::NoteLayout;
    use crate::ui::hint::{Hover, HoverMessage, RollPart};
    use crate::ui::layout::TOOLBAR_HEIGHT;
    use crate::ui::note_gesture::Target;
    use crate::ui::piano_layout::GRID_TOP;
    use crate::ui::roll::{
        ArpMessage, ChordMessage, HelperForm, NoteEdit, QuantizeGrid, QuantizeMessage, RollMessage,
        StrumMessage,
    };

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures");

    /// A key as the window hears it: what it types, where it lies, the modifiers held.
    #[derive(Clone)]
    struct Press(Key, Code, Modifiers);

    fn named(named: Named, code: Code, modifiers: Modifiers) -> Press {
        Press(Key::Named(named), code, modifiers)
    }

    fn up() -> Press {
        named(Named::ArrowUp, Code::ArrowUp, Modifiers::empty())
    }
    fn down() -> Press {
        named(Named::ArrowDown, Code::ArrowDown, Modifiers::empty())
    }
    fn shift_up() -> Press {
        named(Named::ArrowUp, Code::ArrowUp, Modifiers::SHIFT)
    }
    fn shift_down() -> Press {
        named(Named::ArrowDown, Code::ArrowDown, Modifiers::SHIFT)
    }
    fn left() -> Press {
        named(Named::ArrowLeft, Code::ArrowLeft, Modifiers::empty())
    }
    fn right() -> Press {
        named(Named::ArrowRight, Code::ArrowRight, Modifiers::empty())
    }
    fn del() -> Press {
        named(Named::Delete, Code::Delete, Modifiers::empty())
    }
    fn ctrl(letter: &str, code: Code) -> Press {
        Press(Key::Character(letter.into()), code, Modifiers::CTRL)
    }

    /// The key pressed and let go of, through the window's own path.
    fn tap(app: &mut App, press: &Press) {
        let Press(key, code, modifiers) = press.clone();
        for pressed in [true, false] {
            let _ = app.update(Message::Key(KeyInput {
                window: window::Id::unique(),
                key: key.clone(),
                code: Some(code),
                modifiers,
                pressed,
                repeat: false,
            }));
        }
    }

    /// What the key's press asks for, without carrying it out.
    fn asked(app: &mut App, press: &Press) -> Option<Message> {
        let Press(key, code, modifiers) = press.clone();
        app.key_message(KeyInput {
            window: window::Id::unique(),
            key,
            code: Some(code),
            modifiers,
            pressed: true,
            repeat: false,
        })
    }

    /// p3_roll with the piano roll opened by its key: the rack and the roll, channel 1
    /// ("lead": A 0..48 on key 60, B 96..192 on 64; the kicks on channel 2), the roll with the
    /// keys, the computer keyboard playing the piano row.
    fn p3() -> (App, Player) {
        let (mut app, player) = app_on(&Path::new(FIXTURES).join("p3_roll.json"));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        assert!(app.roll_has_keys() && app.typing.on);
        (app, player)
    }

    fn document(app: &App) -> String {
        app.session.project().to_json().expect("serializes")
    }

    fn fixture(name: &str) -> String {
        let text = std::fs::read_to_string(Path::new(FIXTURES).join(name)).expect("reads");
        text.trim_end().to_owned()
    }

    /// `channel`'s notes in `pattern`, as (start, length, key).
    fn notes_of(app: &App, pattern: u32, channel: u32) -> Vec<(i64, i64, u8)> {
        app.session.project().patterns[&PatternId(pattern)]
            .notes
            .iter()
            .filter(|note| note.channel == ChannelId(channel))
            .map(|note| (note.start.0, note.length.0, note.key))
            .collect()
    }

    fn lead(app: &App) -> Vec<(i64, i64, u8)> {
        notes_of(app, 1, 1)
    }

    /// The lead notes starting at `starts` selected.
    fn select(app: &mut App, starts: &[i64]) {
        let key = |start: i64| if start == 0 { 60 } else { 64 };
        app.roll.selection = starts
            .iter()
            .map(|&start| (ChannelId(1), Ticks(start), key(start)))
            .collect();
    }

    /// Each step undone gives the bytes from before back; each redone, the bytes after.
    fn undo_redo_round_trip(app: &mut App, before: &str) {
        let after = document(app);
        let steps = app.session.history().undo_len();
        for _ in 0..steps {
            let _ = app.update(Message::Undo);
        }
        assert_eq!(document(app), before, "undone");
        for _ in 0..steps {
            let _ = app.update(Message::Redo);
        }
        assert_eq!(document(app), after, "redone");
    }

    /// p3_roll with the lead notes starting at `selected` selected, after `keys`: the lead
    /// notes and the undo steps taken; each step undoes and redoes byte for byte.
    fn after_keys(selected: &[i64], keys: &[Press]) -> (Vec<(i64, i64, u8)>, usize) {
        let (mut app, _player) = p3();
        let before = document(&app);
        select(&mut app, selected);
        for press in keys {
            tap(&mut app, press);
        }
        let steps = app.session.history().undo_len();
        let notes = lead(&app);
        undo_redo_round_trip(&mut app, &before);
        (notes, steps)
    }

    const A: (i64, i64, u8) = (0, 48, 60);
    const B: (i64, i64, u8) = (96, 96, 64);

    // Up a semitone; twice for both; nothing selected, nothing moves. Saturated: B lifted to
    // 124 by five octaves, then three semitones to 127, and a fourth goes no higher.
    #[test]
    fn up_moves_the_selected_notes_a_semitone() {
        assert_eq!(after_keys(&[0], &[up()]), (vec![(0, 48, 61), B], 1));
        assert_eq!(
            after_keys(&[0, 96], &[up(), up()]),
            (vec![(0, 48, 62), (96, 96, 66)], 2)
        );
        assert_eq!(after_keys(&[], &[up()]), (vec![A, B], 0));
        let mut keys = vec![shift_up(); 5];
        keys.extend(vec![up(); 4]);
        assert_eq!(after_keys(&[96], &keys), (vec![A, (96, 96, 127)], 8));
    }

    // Down a semitone, for one and for both; saturated: A taken down to key 0 by five octaves
    // goes no lower; nothing selected, nothing moves.
    #[test]
    fn down_moves_the_selected_notes_a_semitone() {
        assert_eq!(after_keys(&[0], &[down()]), (vec![(0, 48, 59), B], 1));
        assert_eq!(
            after_keys(&[0, 96], &[down()]),
            (vec![(0, 48, 59), (96, 96, 63)], 1)
        );
        let mut keys = vec![shift_down(); 5];
        keys.push(down());
        assert_eq!(after_keys(&[0], &keys), (vec![(0, 48, 0), B], 5));
        assert_eq!(after_keys(&[], &[down()]), (vec![A, B], 0));
    }

    // Shift+Up an octave; both; saturated: a sixth octave from 124 stops at 127 (the group goes
    // as far as its highest note can).
    #[test]
    fn shift_up_moves_the_selected_notes_an_octave() {
        assert_eq!(after_keys(&[0], &[shift_up()]), (vec![(0, 48, 72), B], 1));
        assert_eq!(
            after_keys(&[0, 96], &[shift_up()]),
            (vec![(0, 48, 72), (96, 96, 76)], 1)
        );
        assert_eq!(
            after_keys(&[96], &vec![shift_up(); 6]),
            (vec![A, (96, 96, 127)], 6)
        );
        assert_eq!(after_keys(&[], &[shift_up()]), (vec![A, B], 0));
    }

    // Shift+Down an octave; both; saturated: a sixth octave from key 0 does nothing.
    #[test]
    fn shift_down_moves_the_selected_notes_an_octave() {
        assert_eq!(after_keys(&[0], &[shift_down()]), (vec![(0, 48, 48), B], 1));
        assert_eq!(
            after_keys(&[0, 96], &[shift_down()]),
            (vec![(0, 48, 48), (96, 96, 52)], 1)
        );
        assert_eq!(
            after_keys(&[0], &vec![shift_down(); 6]),
            (vec![(0, 48, 0), B], 5)
        );
    }

    // Left by the snap (a step, 24 ticks): B to 72, twice to 48; saturated: with A at tick 0
    // in the selection nothing moves; nothing selected, nothing moves.
    #[test]
    fn left_moves_the_selected_notes_earlier_by_the_snap() {
        assert_eq!(after_keys(&[96], &[left()]), (vec![A, (72, 96, 64)], 1));
        assert_eq!(
            after_keys(&[96], &[left(), left()]),
            (vec![A, (48, 96, 64)], 2)
        );
        assert_eq!(after_keys(&[0, 96], &[left()]), (vec![A, B], 0));
        assert_eq!(after_keys(&[], &[left()]), (vec![A, B], 0));
    }

    // Right by the snap: A to 24; both 24 and 120; saturated: B pushed eight steps ends on the
    // pattern's end (288..384), a ninth past it grows the pattern to 2 bars in the same step.
    #[test]
    fn right_moves_the_selected_notes_later_by_the_snap() {
        assert_eq!(after_keys(&[0], &[right()]), (vec![(24, 48, 60), B], 1));
        assert_eq!(
            after_keys(&[0, 96], &[right()]),
            (vec![(24, 48, 60), (120, 96, 64)], 1)
        );
        let (mut app, _player) = p3();
        select(&mut app, &[96]);
        for _ in 0..8 {
            tap(&mut app, &right());
        }
        assert_eq!(app.session.project().patterns[&PatternId(1)].length_bars, 1);
        tap(&mut app, &right());
        assert_eq!(lead(&app), [A, (312, 96, 64)]);
        assert_eq!(app.session.project().patterns[&PatternId(1)].length_bars, 2);
        assert_eq!(app.session.history().undo_len(), 9);
    }

    // Delete: A; both; nothing selected deletes nothing.
    #[test]
    fn delete_takes_the_selected_notes_out() {
        assert_eq!(after_keys(&[0], &[del()]), (vec![B], 1));
        assert_eq!(after_keys(&[0, 96], &[del()]), (vec![], 1));
        assert_eq!(after_keys(&[], &[del()]), (vec![A, B], 0));
    }

    // Ctrl+D, duplicate: gen_p3_expected.py's known answers for the selection copied
    // one extent later (p3_d_duplicate.json), and again past the pattern's end, which grows
    // (p3_d2_duplicate_again.json); with nothing selected, the channel's notes (the same
    // file); A alone, 48 ticks long, lands at 48.
    #[test]
    fn ctrl_d_duplicates_the_selection_after_its_end() {
        let d = || ctrl("d", Code::KeyD);
        let (mut app, _player) = p3();
        let before = document(&app);
        select(&mut app, &[0, 96]);
        tap(&mut app, &d());
        assert_eq!(document(&app), fixture("p3_d_duplicate.json"));
        tap(&mut app, &d());
        assert_eq!(document(&app), fixture("p3_d2_duplicate_again.json"));
        undo_redo_round_trip(&mut app, &before);
        let (mut app, _player) = p3();
        tap(&mut app, &d());
        assert_eq!(document(&app), fixture("p3_d_duplicate.json"));
        assert_eq!(after_keys(&[0], &[d()]), (vec![A, (48, 48, 60), B], 1));
    }

    // Ctrl+C then Ctrl+V: A copied, a click on B (its tick 108 down to the step, 96) says where,
    // and A's copy lands at 96; again, after it at 144. The clipboard outlives a switch of
    // pattern and of channel: both copied, pasted into a new pattern at 0 and then onto the
    // kick channel after them, at 192. While playing, a paste lands at the playhead (200 down
    // to the step, 192). Saturated: an empty clipboard pastes nothing, a copy of nothing keeps
    // the clipboard empty, and a paste at the playhead's 336 runs past the end and grows the
    // pattern.
    #[test]
    fn ctrl_c_and_ctrl_v_copy_and_paste_notes() {
        let (c, v) = (ctrl("c", Code::KeyC), ctrl("v", Code::KeyV));
        let (mut app, _player) = p3();
        let before = document(&app);
        select(&mut app, &[0]);
        tap(&mut app, &c);
        let click_b = |app: &mut App| {
            let at = Point::new(120.0, 66.0);
            let _ = app.update(Message::Roll(RollMessage::GridPressed {
                at,
                button: mouse::Button::Left,
                double: false,
            }));
            let _ = app.update(Message::Roll(RollMessage::GridReleased(at)));
        };
        click_b(&mut app);
        tap(&mut app, &v);
        assert_eq!(lead(&app), [A, (96, 48, 60), B]);
        tap(&mut app, &v);
        assert_eq!(lead(&app), [A, (96, 48, 60), B, (144, 48, 60)]);
        let pasted = BTreeSet::from([(ChannelId(1), Ticks(144), 60)]);
        assert_eq!(app.roll.selection, pasted, "the pasted notes are selected");
        undo_redo_round_trip(&mut app, &before);

        let (mut app, _player) = p3();
        select(&mut app, &[0, 96]);
        tap(&mut app, &c);
        let _ = app.update(Message::Pattern(PatternMessage::Next));
        assert_eq!(app.pattern, Some(PatternId(2)));
        tap(&mut app, &v);
        assert_eq!(notes_of(&app, 2, 1), [A, B]);
        app.select_channel(ChannelId(2));
        tap(&mut app, &v);
        assert_eq!(notes_of(&app, 2, 2), [(192, 48, 60), (288, 96, 64)]);

        let (mut app, _player) = p3();
        select(&mut app, &[0]);
        tap(&mut app, &c);
        app.playhead = Some(Ticks(200));
        tap(&mut app, &v);
        assert_eq!(lead(&app), [A, B, (192, 48, 60)]);

        let (mut app, _player) = p3();
        tap(&mut app, &v);
        tap(&mut app, &c);
        assert_eq!((app.clipboard.is_none(), lead(&app)), (true, vec![A, B]));
        select(&mut app, &[0, 96]);
        tap(&mut app, &c);
        app.playhead = Some(Ticks(336));
        tap(&mut app, &v);
        assert_eq!(lead(&app), [A, B, (336, 48, 60), (432, 96, 64)]);
        assert_eq!(app.session.project().patterns[&PatternId(1)].length_bars, 2);
    }

    // Ctrl+X: A cut and pasted back where it was (nothing clicked: tick 0) gives p3_roll's own
    // bytes in two steps; both cut leave the channel empty; nothing selected cuts nothing.
    #[test]
    fn ctrl_x_cuts_the_selected_notes_to_the_clipboard() {
        let (x, v) = (ctrl("x", Code::KeyX), ctrl("v", Code::KeyV));
        let (mut app, _player) = p3();
        select(&mut app, &[0]);
        tap(&mut app, &x);
        assert_eq!(lead(&app), [B]);
        assert_eq!(app.clipboard.as_ref().map(|clip| clip.len()), Some(1));
        tap(&mut app, &v);
        assert_eq!(document(&app), fixture("p3_roll.json"));
        assert_eq!(app.session.history().undo_len(), 2);
        assert_eq!(after_keys(&[0, 96], std::slice::from_ref(&x)), (vec![], 1));
        assert_eq!(after_keys(&[], &[x]), (vec![A, B], 0));
    }

    // Ctrl+A: the channel's notes, never another's; the kick channel's own; an empty pattern
    // selects nothing.
    #[test]
    fn ctrl_a_selects_every_note_of_the_channel() {
        let a = ctrl("a", Code::KeyA);
        let (mut app, _player) = p3();
        tap(&mut app, &a);
        let lead_keys =
            BTreeSet::from([(ChannelId(1), Ticks(0), 60), (ChannelId(1), Ticks(96), 64)]);
        assert_eq!(app.roll.selection, lead_keys);
        app.select_channel(ChannelId(2));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        tap(&mut app, &a);
        let kicks = BTreeSet::from([
            (ChannelId(2), Ticks(192), 60),
            (ChannelId(2), Ticks(288), 60),
        ]);
        assert_eq!(app.roll.selection, kicks);
        let _ = app.update(Message::Pattern(PatternMessage::Next));
        tap(&mut app, &a);
        assert!(app.roll.selection.is_empty());
    }

    // With the computer keyboard on, the arrows, Delete and Ctrl+D, C, X,
    // V and A edit the roll only while it has the keys: the cursor over it with notes selected,
    // or the roll the last panel pressed in. Otherwise they do what they did: the piano row
    // leaves the arrows to the Library's walk and Delete to the panel with the keys (none here),
    // the two rows swallow them; Ctrl chords never play notes. The keys around them keep their
    // work while the roll has the keys: Enter, the digits and function keys, and the piano
    // row's Backspace, Tab, Z, X, C and V.
    #[test]
    fn the_rolls_keys_edit_it_only_while_it_has_the_keys() {
        let roll_keys = [
            up(),
            del(),
            ctrl("d", Code::KeyD),
            ctrl("c", Code::KeyC),
            ctrl("x", Code::KeyX),
            ctrl("v", Code::KeyV),
            ctrl("a", Code::KeyA),
        ];
        for layout in [NoteLayout::Piano, NoteLayout::TwoRows] {
            let (mut app, _player) = p3();
            app.typing.layout = layout;
            app.clipboard = None;
            select(&mut app, &[0]);
            app.focus = Panel::Rack;
            assert!(!app.roll_has_keys(), "{layout:?}");
            let before = document(&app);
            for press in &roll_keys {
                tap(&mut app, press);
            }
            assert_eq!(document(&app), before, "{layout:?}: nothing edited");
            assert!(app.clipboard.is_none(), "{layout:?}: nothing copied");
            let arrow = asked(&mut app, &up());
            match layout {
                NoteLayout::Piano => assert!(
                    matches!(arrow, Some(Message::Browser(_))),
                    "the Library's walk: {arrow:?}"
                ),
                NoteLayout::TwoRows => assert!(
                    matches!(
                        arrow,
                        Some(Message::TypingKey {
                            code: Code::ArrowUp,
                            ..
                        })
                    ),
                    "swallowed: {arrow:?}"
                ),
            }
            // The cursor over the roll with nothing selected: still not the roll's.
            app.roll.selection.clear();
            let over = Hover::Roll(RollPart::Empty { key: 60 });
            let _ = app.update(Message::Hover(HoverMessage::Over(over.clone())));
            assert!(!app.roll_has_keys(), "{layout:?}");
            // Over the roll with A selected: Up moves it, Delete takes it out.
            select(&mut app, &[0]);
            assert!(app.roll_has_keys(), "{layout:?}");
            let asked_up = asked(&mut app, &up());
            assert!(
                matches!(asked_up, Some(Message::RollKey(NoteEdit::Transpose(1)))),
                "{layout:?}: {asked_up:?}"
            );
            tap(&mut app, &up());
            assert_eq!(lead(&app), [(0, 48, 61), B], "{layout:?}");
            tap(&mut app, &del());
            assert_eq!(lead(&app), [B], "{layout:?}");
            // The cursor gone, the roll the last pressed in: its keys again.
            let _ = app.update(Message::Hover(HoverMessage::Left(over)));
            app.focus = Panel::PianoRoll;
            tap(&mut app, &ctrl("a", Code::KeyA));
            tap(&mut app, &ctrl("c", Code::KeyC));
            assert_eq!(app.clipboard.as_ref().map(|clip| clip.len()), Some(1));
        }
        // The piano row's own keys and the window's keep their work while the roll has them.
        let (mut app, _player) = p3();
        select(&mut app, &[0]);
        let typed = |code| Some(code);
        for (press, code) in [
            (
                Press(Key::Character("a".into()), Code::KeyA, Modifiers::empty()),
                Code::KeyA,
            ),
            (
                named(Named::Backspace, Code::Backspace, Modifiers::empty()),
                Code::Backspace,
            ),
            (named(Named::Tab, Code::Tab, Modifiers::empty()), Code::Tab),
            (
                Press(Key::Character("z".into()), Code::KeyZ, Modifiers::empty()),
                Code::KeyZ,
            ),
            (
                Press(Key::Character("x".into()), Code::KeyX, Modifiers::empty()),
                Code::KeyX,
            ),
            (
                Press(Key::Character("c".into()), Code::KeyC, Modifiers::empty()),
                Code::KeyC,
            ),
            (
                Press(Key::Character("v".into()), Code::KeyV, Modifiers::empty()),
                Code::KeyV,
            ),
        ] {
            let message = asked(&mut app, &press);
            assert!(
                matches!(message, Some(Message::TypingKey { code: played, .. }) if typed(played) == typed(code)),
                "{code:?}: {message:?}"
            );
        }
        assert!(matches!(
            asked(
                &mut app,
                &named(Named::Enter, Code::Enter, Modifiers::empty())
            ),
            Some(Message::OpenSelectedChannel)
        ));
        assert!(matches!(
            asked(
                &mut app,
                &Press(Key::Character("1".into()), Code::Digit1, Modifiers::empty())
            ),
            Some(Message::TogglePanel(Panel::Rack))
        ));
        assert!(matches!(
            asked(&mut app, &named(Named::F5, Code::F5, Modifiers::empty())),
            Some(Message::TogglePanel(Panel::Playlist))
        ));
    }

    // ---------------------------------------------------------------------------------------
    // Gestures through the real widgets (app/widget_events.rs): the piano roll alone under the
    // toolbar of a 1000 x 560 window, the hint bar off, so grid point (x, y) is window point
    // (x, y + toolbar + strip). On p3_roll's roll (top key 69, 16 px a step): A spans x 48..80
    // on key 60's row (y 108..120), B x 112..176 on key 64's (y 60..72).
    // ---------------------------------------------------------------------------------------

    fn roll_alone() -> (App, Player) {
        let (mut app, player) = p3();
        let _ = app.update(Message::TogglePanel(Panel::Rack));
        let _ = app.update(Message::WindowResized(Size::new(1000.0, 560.0)));
        app.hints_flag = Some(false);
        assert!(app.panels.piano_roll && !app.panels.rack && !app.panels.browser);
        (app, player)
    }

    fn grid(x: f32, y: f32) -> Point {
        Point::new(x, y + TOOLBAR_HEIGHT + GRID_TOP)
    }

    fn keys_of(starts: &[i64]) -> BTreeSet<(ChannelId, Ticks, u8)> {
        starts
            .iter()
            .map(|&start| (ChannelId(1), Ticks(start), if start == 0 { 60 } else { 64 }))
            .collect()
    }

    // A drag from empty grid at (200, 50) to (60, 130) draws a box meeting A and B: both
    // selected, nothing drawn. A click on B (no drag) selects B alone. With Shift, a box over A
    // alone adds it to B.
    #[test]
    fn a_drag_from_empty_grid_selects_what_its_box_meets() {
        let (mut app, _player) = roll_alone();
        let before = document(&app);
        let mut window = Window::new(&app);
        window.drag(&mut app, grid(200.0, 50.0), grid(60.0, 130.0));
        assert_eq!(app.roll.selection, keys_of(&[0, 96]));
        assert_eq!(document(&app), before, "a box draws no note");
        window.click(&mut app, grid(120.0, 66.0));
        assert_eq!(app.roll.selection, keys_of(&[96]));
        window.hold(&mut app, Modifiers::SHIFT);
        window.drag(&mut app, grid(100.0, 100.0), grid(40.0, 125.0));
        window.hold(&mut app, Modifiers::empty());
        assert_eq!(app.roll.selection, keys_of(&[0, 96]), "Shift adds");
        assert_eq!(document(&app), before);
    }

    // A click selects A alone; Shift+click on B adds it, Shift+click on A takes it out.
    #[test]
    fn shift_click_adds_a_note_to_the_selection_or_takes_it_out() {
        let (mut app, _player) = roll_alone();
        let mut window = Window::new(&app);
        window.click(&mut app, grid(56.0, 114.0));
        assert_eq!(app.roll.selection, keys_of(&[0]));
        window.hold(&mut app, Modifiers::SHIFT);
        window.click(&mut app, grid(120.0, 66.0));
        assert_eq!(app.roll.selection, keys_of(&[0, 96]));
        window.click(&mut app, grid(56.0, 114.0));
        assert_eq!(app.roll.selection, keys_of(&[96]));
        window.hold(&mut app, Modifiers::empty());
        assert_eq!(
            app.session.history().undo_len(),
            0,
            "selecting edits nothing"
        );
    }

    // Both selected by a box, A dragged from x 56 (tick 12) to 80 (tick 48): 36 ticks, nearest
    // step 48, so A to 48 and B to 144 together, one undo step.
    #[test]
    fn a_drag_on_a_selected_note_moves_the_whole_selection() {
        let (mut app, _player) = roll_alone();
        let before = document(&app);
        let mut window = Window::new(&app);
        window.drag(&mut app, grid(200.0, 50.0), grid(60.0, 130.0));
        window.drag(&mut app, grid(56.0, 114.0), grid(80.0, 114.0));
        assert_eq!(lead(&app), [(48, 48, 60), (144, 96, 64)]);
        assert_eq!(app.session.history().undo_len(), 1);
        undo_redo_round_trip(&mut app, &before);
    }

    // Two quick clicks on A delete it, one step. Two quick clicks on empty grid at x 250 (tick
    // 303, down to 288) on key 60's row draw one note there, as long as A (the click on it
    // made its 48 ticks the draw length): the second click lands on the note the first drew
    // and leaves it.
    #[test]
    fn a_double_click_deletes_a_note_and_on_empty_grid_draws_one() {
        let (mut app, _player) = roll_alone();
        let before = document(&app);
        let mut window = Window::new(&app);
        window.click(&mut app, grid(56.0, 114.0));
        window.click(&mut app, grid(56.0, 114.0));
        assert_eq!(lead(&app), [B]);
        assert_eq!(app.session.history().undo_len(), 1);
        window.click(&mut app, grid(250.0, 114.0));
        window.click(&mut app, grid(250.0, 114.0));
        assert_eq!(lead(&app), [B, (288, 48, 60)]);
        assert_eq!(app.session.history().undo_len(), 2);
        undo_redo_round_trip(&mut app, &before);
    }

    // On a loaded machine the two clicks above came more than the double-press time apart by the
    // wall clock, and the second drew a note instead of deleting one. The test window holds the
    // canvases' clock, so even half a second between the clicks is a double-click.
    #[test]
    fn a_double_click_is_one_however_slowly_the_machine_sends_it() {
        let (mut app, _player) = roll_alone();
        let mut window = Window::new(&app);
        window.click(&mut app, grid(56.0, 114.0));
        std::thread::sleep(std::time::Duration::from_millis(500));
        window.click(&mut app, grid(56.0, 114.0));
        assert_eq!(lead(&app), [B], "deleted, not drawn beside");
        assert_eq!(app.session.history().undo_len(), 1);
    }

    // ---------------------------------------------------------------------------------------
    // The notes menu, the strip's Notes button and the Quantize dialog (A5). With nothing
    // selected an operation acts on every note of the channel; with a selection, on it.
    // ---------------------------------------------------------------------------------------

    fn menu(app: &mut App, edit: NoteEdit) {
        let _ = app.update(Message::NoteEdit(edit));
    }

    // Nothing selected: Reverse mirrors A and B in their span (B to 0..96, A to 144..192);
    // Invert swaps their keys; Legato makes A end where B starts (0..96). A selected alone:
    // Chop cuts it at the step (0..24, 24..48) and Glue joins it again, p3_roll's own bytes.
    #[test]
    fn the_menus_operations_act_on_the_selection_or_on_every_note() {
        let (mut app, _player) = p3();
        let before = document(&app);
        menu(&mut app, NoteEdit::Reverse);
        assert_eq!(lead(&app), [(0, 96, 64), (144, 48, 60)]);
        undo_redo_round_trip(&mut app, &before);
        let (mut app, _player) = p3();
        menu(&mut app, NoteEdit::Invert);
        assert_eq!(lead(&app), [(0, 48, 64), (96, 96, 60)]);
        undo_redo_round_trip(&mut app, &before);
        let (mut app, _player) = p3();
        menu(&mut app, NoteEdit::Legato);
        assert_eq!(lead(&app), [(0, 96, 60), B]);
        undo_redo_round_trip(&mut app, &before);
        let (mut app, _player) = p3();
        select(&mut app, &[0]);
        menu(&mut app, NoteEdit::Chop);
        assert_eq!(lead(&app), [(0, 24, 60), (24, 24, 60), B]);
        let pieces = BTreeSet::from([(ChannelId(1), Ticks(0), 60), (ChannelId(1), Ticks(24), 60)]);
        assert_eq!(app.roll.selection, pieces, "the pieces stay selected");
        menu(&mut app, NoteEdit::Glue);
        assert_eq!(document(&app), before, "glued back to p3_roll");
        assert_eq!(app.session.history().undo_len(), 2);
        undo_redo_round_trip(&mut app, &before);
    }

    // Humanize draws from its own count: the first run (seed 0) moves A −4 (stopped at 0) and
    // +2 velocity steps (100 → 102), B +1 (→ 97) and −4 (64 → 60), as the SplitMix64 oracle
    // in note_ops' tests gives; a second run (seed 1) differs.
    #[test]
    fn humanize_moves_notes_by_its_count() {
        let (mut app, _player) = p3();
        let before = document(&app);
        menu(&mut app, NoteEdit::Humanize);
        let velocities = |app: &App| -> Vec<(i64, f32)> {
            app.session.project().patterns[&PatternId(1)]
                .notes
                .iter()
                .filter(|note| note.channel == ChannelId(1))
                .map(|note| (note.start.0, note.velocity))
                .collect()
        };
        assert_eq!(velocities(&app), [(0, 102.0 / 128.0), (97, 60.0 / 128.0)]);
        let first = document(&app);
        menu(&mut app, NoteEdit::Humanize);
        assert_ne!(document(&app), first, "the next run draws other numbers");
        undo_redo_round_trip(&mut app, &before);
    }

    // The Quantize dialog: opened from the menu with the last choice (the snap, 100 %, starts),
    // set to 1/8 (48 ticks) at 50 %: a note of key 62 at 30 goes half way to 48, 39. Opened
    // again it remembers 1/8 and 50 %; at 1/4 and 100 % the note at 39 goes to 0. Cancel and
    // Esc close it unapplied.
    #[test]
    fn the_quantize_dialog_moves_notes_toward_the_grid_it_chooses() {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::project::Note;
        let (mut app, _player) = p3();
        app.commit(Edit::ReplaceNotes {
            pattern: PatternId(1),
            remove: vec![],
            add: vec![Note {
                channel: ChannelId(1),
                start: Ticks(30),
                length: Ticks(24),
                velocity: 0.5,
                key: 62,
            }],
        });
        select(&mut app, &[]);
        app.roll.selection = BTreeSet::from([(ChannelId(1), Ticks(30), 62)]);
        let send = |app: &mut App, message| {
            let _ = app.update(Message::Quantize(message));
        };
        send(&mut app, QuantizeMessage::Open);
        assert_eq!(app.quantize_form, Some(app.roll.quantize));
        send(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(8)));
        send(&mut app, QuantizeMessage::Strength(50));
        send(&mut app, QuantizeMessage::Apply);
        assert_eq!(app.quantize_form, None);
        assert_eq!(lead(&app), [A, (39, 24, 62), B]);
        send(&mut app, QuantizeMessage::Open);
        let form = app.quantize_form.expect("open");
        assert_eq!(
            (form.grid, form.strength, form.ends),
            (QuantizeGrid::Note(8), 50, false)
        );
        send(&mut app, QuantizeMessage::Cancel);
        assert_eq!(app.quantize_form, None);
        send(&mut app, QuantizeMessage::Open);
        let _ = app.update(Message::ClearSelection);
        assert_eq!(app.quantize_form, None, "Esc closes it");
        send(&mut app, QuantizeMessage::Open);
        send(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(4)));
        send(&mut app, QuantizeMessage::Strength(100));
        send(&mut app, QuantizeMessage::Apply);
        assert_eq!(lead(&app), [A, (0, 24, 62), B]);
    }

    // The Quantize dialog's swing: straight at first, kept inside 50 to 75 %
    // (499 → 500, 751 → 750), and remembered with the rest. On the 1/16 grid (24 ticks) at
    // 66.7 %, the Triplet button's value, each pair's late line is floor(48 · 667 / 1000) = 32:
    // the note of key 62 at 30 goes there (2 from it, 30 from 0). One undo puts it back.
    #[test]
    fn the_quantize_dialog_swings_its_grid() {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::project::Note;
        use dawsome_engine::time::TRIPLET_SWING;
        let (mut app, _player) = p3();
        app.commit(Edit::ReplaceNotes {
            pattern: PatternId(1),
            remove: vec![],
            add: vec![Note {
                channel: ChannelId(1),
                start: Ticks(30),
                length: Ticks(24),
                velocity: 0.5,
                key: 62,
            }],
        });
        select(&mut app, &[]);
        app.roll.selection = BTreeSet::from([(ChannelId(1), Ticks(30), 62)]);
        let send = |app: &mut App, message| {
            let _ = app.update(Message::Quantize(message));
        };
        let swing = |app: &App| app.quantize_form.map(|form| form.swing_tenths);
        send(&mut app, QuantizeMessage::Open);
        assert_eq!(swing(&app), Some(500), "straight at first");
        send(&mut app, QuantizeMessage::Swing(499));
        assert_eq!(swing(&app), Some(500));
        send(&mut app, QuantizeMessage::Swing(751));
        assert_eq!(swing(&app), Some(750));
        send(&mut app, QuantizeMessage::Swing(TRIPLET_SWING));
        assert_eq!(swing(&app), Some(667));
        send(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(16)));
        send(&mut app, QuantizeMessage::Apply);
        assert_eq!(lead(&app), [A, (32, 24, 62), B]);
        send(&mut app, QuantizeMessage::Open);
        assert_eq!(swing(&app), Some(667), "remembered");
        send(&mut app, QuantizeMessage::Cancel);
        let _ = app.update(Message::Undo);
        assert_eq!(lead(&app), [A, (30, 24, 62), B]);
    }

    /// A message to the Quantize dialog, through the app.
    fn send_quantize(app: &mut App, message: QuantizeMessage) {
        let _ = app.update(Message::Quantize(message));
    }

    /// The open Quantize dialog's merge line.
    fn merge_line(app: &App) -> Option<String> {
        app.quantize_merges().map(|merges| merges.to_string())
    }

    /// The lead with four more notes on key 62, 12 ticks past each of the first four 1/16
    /// steps, as the grid draws them (by start, then key).
    const ORIGINALS: [(i64, i64, u8); 6] =
        [A, (12, 12, 62), (36, 24, 62), (60, 12, 62), (84, 12, 62), B];
    /// ORIGINALS quantized to 1/2 (4 · 96 / 2 = 192 ticks, straight, 100 %, starts only): each
    /// start goes to the nearer of 0 and 192, half way to the later. A and the four 62s go to
    /// 0, B (at 96, half way) to 192; the four 62s land together and the longest, 36's
    /// 24 ticks, stays. Six notes become three: 3 of 6 merge.
    const HALVED: [(i64, i64, u8); 3] = [A, (0, 24, 62), (192, 96, 64)];

    /// p3_roll with ORIGINALS on the lead, nothing selected (the dialog acts on the whole
    /// channel), and the Quantize dialog open; with the document's bytes before it opened.
    fn quantize_open() -> (App, Player, String) {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::project::Note;
        let (mut app, player) = p3();
        let note = |start, length| Note {
            channel: ChannelId(1),
            start: Ticks(start),
            length: Ticks(length),
            velocity: 0.5,
            key: 62,
        };
        app.commit(Edit::ReplaceNotes {
            pattern: PatternId(1),
            remove: vec![],
            add: vec![note(12, 12), note(36, 24), note(60, 12), note(84, 12)],
        });
        select(&mut app, &[]);
        assert_eq!(lead(&app), ORIGINALS);
        let before = document(&app);
        send_quantize(&mut app, QuantizeMessage::Open);
        (app, player, before)
    }

    // A 1/2 grid merged most of the notes, which read as deleting them, and 1/32 did not bring
    // them back. Now the dialog previews: at 1/2 the roll draws HALVED, with the six
    // originals faint where they are, and the dialog says 3 of 6 merge; at 1/32 (12 ticks)
    // every original start is on a line already, so the preview is the notes as they were
    // (worked from the originals, not from the 1/2 preview) and none merge. Neither touches
    // the document or the undo history.
    #[test]
    fn the_quantize_dialog_previews_from_the_notes_as_they_were() {
        let (mut app, _player, before) = quantize_open();
        let undo_steps = app.session.history().undo_len();
        send_quantize(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(2)));
        assert_eq!(
            app.piano_roll().drawn(),
            (HALVED.to_vec(), ORIGINALS.to_vec())
        );
        assert_eq!(
            merge_line(&app).as_deref(),
            Some("3 of 6 notes land on another note and merge: the longest stays.")
        );
        assert_eq!(document(&app), before, "the document stays as it is");
        assert_eq!(app.session.history().undo_len(), undo_steps);
        send_quantize(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(32)));
        assert_eq!(
            app.piano_roll().drawn(),
            (ORIGINALS.to_vec(), ORIGINALS.to_vec()),
            "every note back"
        );
        assert_eq!(merge_line(&app).as_deref(), Some("No notes merge."));
        assert_eq!(document(&app), before);
        assert_eq!(app.session.history().undo_len(), undo_steps);
    }

    // Cancel, and Esc, put the dialog away: the roll draws the notes as they are, with no
    // faint originals, and the document and its undo history are as they were.
    #[test]
    fn cancelling_the_quantize_dialog_leaves_the_notes_as_they_were() {
        let (mut app, _player, before) = quantize_open();
        let undo_steps = app.session.history().undo_len();
        send_quantize(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(2)));
        send_quantize(&mut app, QuantizeMessage::Cancel);
        assert_eq!(app.quantize_form, None);
        assert_eq!(app.piano_roll().drawn(), (ORIGINALS.to_vec(), Vec::new()));
        assert_eq!(merge_line(&app), None);
        send_quantize(&mut app, QuantizeMessage::Open);
        send_quantize(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(2)));
        let _ = app.update(Message::ClearSelection);
        assert_eq!(app.quantize_form, None, "Esc closes it");
        assert_eq!(app.piano_roll().drawn(), (ORIGINALS.to_vec(), Vec::new()));
        assert_eq!(document(&app), before);
        assert_eq!(app.session.history().undo_len(), undo_steps);
    }

    // Quantize commits what the preview drew, HALVED, as one undo step; the roll then draws
    // the document with no faint originals, and one undo gives the bytes from before back.
    #[test]
    fn applying_the_quantize_dialog_commits_its_preview_as_one_step() {
        let (mut app, _player, before) = quantize_open();
        let undo_steps = app.session.history().undo_len();
        send_quantize(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(2)));
        let (previewed, _) = app.piano_roll().drawn();
        send_quantize(&mut app, QuantizeMessage::Apply);
        assert_eq!(lead(&app), previewed);
        assert_eq!(lead(&app), HALVED);
        assert_eq!(app.piano_roll().drawn(), (HALVED.to_vec(), Vec::new()));
        assert_eq!(app.session.history().undo_len(), undo_steps + 1);
        let _ = app.update(Message::Undo);
        assert_eq!(document(&app), before);
    }

    // An undo while the dialog is open takes the four 62s back out (one step added them): the
    // preview and the Apply move only the originals still there, A (on 0 already) and B (96,
    // half way, to 192), and nothing merges.
    #[test]
    fn the_quantize_dialog_moves_only_the_originals_still_there() {
        let (mut app, _player, _) = quantize_open();
        send_quantize(&mut app, QuantizeMessage::Grid(QuantizeGrid::Note(2)));
        let _ = app.update(Message::Undo);
        assert_eq!(lead(&app), [A, B]);
        assert_eq!(app.piano_roll().drawn().0, [A, (192, 96, 64)]);
        assert_eq!(merge_line(&app).as_deref(), Some("No notes merge."));
        send_quantize(&mut app, QuantizeMessage::Apply);
        assert_eq!(lead(&app), [A, (192, 96, 64)]);
    }

    // The menu's rows through the real overlay: a right press on B opens the notes menu on the
    // window's top layer, inside the window; its rows are NoteRow::ALL's, a ROW_HEIGHT each,
    // and a click on Delete (the fifth) takes B out. Cut, Copy and Delete are dim with
    // nothing selected, Paste with nothing copied. The strip's Notes button opens the menu
    // under the strip's right end, and a second press closes it.
    #[test]
    fn the_notes_menu_opens_on_the_overlay_and_its_rows_act() {
        use crate::ui::hint::NoteRow;
        use crate::ui::menu;
        use crate::ui::piano_roll::note_row_message;
        let (mut app, _player) = roll_alone();
        let _ = app.update(Message::Roll(RollMessage::GridPressed {
            at: Point::new(120.0, 66.0),
            button: mouse::Button::Right,
            double: false,
        }));
        let mut window = Window::new(&app);
        let menus = window.overlays(&app);
        let [shown] = menus[..] else {
            panic!("one menu: {menus:?}");
        };
        let rows = NoteRow::ALL.len() as f32;
        assert_eq!(shown.height, rows * menu::ROW_HEIGHT + 2.0 * menu::PADDING);
        assert!(shown.x + shown.width <= 1000.0 && shown.y + shown.height <= 560.0);
        let delete = NoteRow::ALL
            .iter()
            .position(|&row| row == NoteRow::Delete)
            .expect("listed") as f32;
        let at = Point::new(
            shown.x + 20.0,
            shown.y + menu::PADDING + menu::ROW_HEIGHT * (delete + 0.5),
        );
        let published = window.click_overlay(&app, at);
        for message in published {
            let _ = app.update(message);
        }
        assert_eq!(lead(&app), [A]);
        assert_eq!(app.roll.menu, None);
        for row in [NoteRow::Cut, NoteRow::Copy, NoteRow::Delete, NoteRow::Paste] {
            assert!(
                note_row_message(row, false, false, true).is_none(),
                "{row:?}"
            );
        }
        assert!(note_row_message(NoteRow::Paste, false, true, true).is_some());
        assert!(note_row_message(NoteRow::Legato, false, false, true).is_some());
        // The scale steps are dim with no Scale on the roll and no key.
        for row in [NoteRow::ScaleUp, NoteRow::ScaleDown] {
            assert!(
                note_row_message(row, false, false, false).is_none(),
                "{row:?}"
            );
            assert!(
                note_row_message(row, false, false, true).is_some(),
                "{row:?}"
            );
        }
        let _ = app.update(Message::Roll(RollMessage::MenuButton));
        assert!(
            app.roll.menu.is_some() && app.roll.menu_on_button,
            "opened by the button"
        );
        // It hangs under the Notes button from its left edge (before 0.1.9 it opened at the
        // strip's right end, wherever the button was): the first row's words start within the
        // two paddings' difference of the button's, below them.
        let dump = roll_window_dump(&app, Size::new(1000.0, 600.0));
        let at = |words: &str| {
            runs(&dump)
                .into_iter()
                .find(|run| run.0 == words)
                .map(|(_, x, y, _, _)| (x, y))
                .unwrap_or_else(|| panic!("{words} laid out"))
        };
        // Its rows are NoteRow::ON_BUTTON's, from Quantize… (0.1.9: Cut, Copy, Paste,
        // Duplicate and Delete are the right press's menu's alone).
        let (button, row) = (at("Notes"), at("Quantize\u{2026}"));
        assert!(
            (row.0 - button.0).abs() <= 12.0 && row.1 > button.1,
            "{button:?} {row:?}"
        );
        for gone in ["Cut", "Copy", "Paste", "Duplicate", "Delete"] {
            assert!(
                runs(&dump).iter().all(|run| run.0 != gone),
                "{gone} is not on the button's menu"
            );
        }
        assert!(row.0 < 700.0, "not at the strip's right end: {row:?}");
        let mut window = Window::new(&app);
        let [shown] = window.overlays(&app)[..] else {
            panic!("one menu");
        };
        assert!(shown.x + shown.width <= 1000.0, "{shown:?}");
        let _ = app.update(Message::Roll(RollMessage::MenuButton));
        assert_eq!(app.roll.menu, None, "pressed again, it closes");
    }

    /// Lane point (x, y) in the window: the lane (32 px) runs down to the window's foot.
    fn lane(x: f32, y: f32) -> Point {
        Point::new(x, 560.0 - crate::ui::piano_layout::LANE_HEIGHT + y)
    }

    fn lead_velocities(app: &App) -> Vec<f32> {
        app.session.project().patterns[&PatternId(1)]
            .notes
            .iter()
            .filter(|note| note.channel == ChannelId(1))
            .map(|note| note.velocity)
            .collect()
    }

    // Through the real lane: A's stem's middle is x 50, B's x 114; on the 32 px lane, y gives
    // round((32 − y)·4) steps. A drag from (50, 30) across to (114, 2) paints A 8 and B 120,
    // one step, both selected after. Both selected, a drag on A's stem from y 16 (64) to y 8
    // sets both to 96. Alt+drag from (50, 31.9) (0.4 of a step, rounded to 0; the lane's
    // last pixel row is y 31) to (114, 0) draws a ramp from 0 at A's tick to 128 at B's: A 0,
    // B 128. (Pins moved from the 64 px lane's y 60, 4, 32, 16 and 63.8: the same steps.)
    #[test]
    fn velocity_paints_across_stems_drags_a_selection_and_ramps_with_alt() {
        let (mut app, _player) = roll_alone();
        let before = document(&app);
        let mut window = Window::new(&app);
        window.drag(&mut app, lane(50.0, 30.0), lane(114.0, 2.0));
        assert_eq!(lead_velocities(&app), [8.0 / 128.0, 120.0 / 128.0]);
        assert_eq!(app.roll.selection, keys_of(&[0, 96]));
        assert_eq!(app.session.history().undo_len(), 1);
        window.drag(&mut app, lane(50.0, 16.0), lane(50.0, 8.0));
        assert_eq!(lead_velocities(&app), [0.75, 0.75]);
        window.hold(&mut app, Modifiers::ALT);
        window.drag(&mut app, lane(50.0, 31.9), lane(114.0, 0.0));
        window.hold(&mut app, Modifiers::empty());
        assert_eq!(lead_velocities(&app), [0.0, 1.0]);
        assert_eq!(app.session.history().undo_len(), 3);
        undo_redo_round_trip(&mut app, &before);
    }

    // ---------------------------------------------------------------------------------------
    // Live notes on the roll (A1), fed through the headless door as the recording tests feed
    // them: a MIDI device's bytes into the session's inbox, the player's calls, the window's
    // playhead timer reading what the player posted.
    // ---------------------------------------------------------------------------------------

    /// `calls` calls of the player, 512 frames each, the window's timer after each.
    fn run(app: &mut App, player: &mut Player, calls: usize) {
        for _ in 0..calls {
            player.process(&mut [[0.0; 2]; 512]);
            let _ = app.update(Message::Tick);
        }
    }

    /// The keys the roll lights on `channel`.
    fn lit(app: &App, channel: u32) -> Vec<u8> {
        app.live_notes
            .of(ChannelId(channel))
            .into_iter()
            .map(|(key, _)| key)
            .collect()
    }

    // Stopped: a device's D5 (62) held lights key 62 on the lead's roll and marks the live
    // strip (x 48, 6 px, key 62's row y 84..95); let go of, it goes. Playing p3_roll (44.1 kHz,
    // 120 BPM: 229.6875 samples a tick), a note heard from call 20 (sample 10240) started at
    // tick 44, so its bar starts at x 48 + 44/1.5 and grows to the playhead.
    #[test]
    fn live_notes_light_their_keys_and_grow_bars_on_the_roll() {
        use crate::midi::{ControllerQueue, Router};
        use crate::ui::live_notes::{bars, Held};
        use iced::Rectangle;
        let (mut app, mut player) = p3();
        let device = Router::new(app.session.midi_inbox(), ControllerQueue::default());
        device.deliver(&[0x90, 62, 100]);
        run(&mut app, &mut player, 1);
        assert_eq!(lit(&app, 1), [62]);
        let [(_, Held { tick, .. })] = app.live_notes.of(ChannelId(1))[..] else {
            panic!("one note held");
        };
        assert_eq!(tick, None, "the song is stopped");
        assert_eq!(
            bars(&app.roll.view, Ticks(384), app.playhead, 62, tick),
            [Rectangle::new(Point::new(48.0, 84.0), Size::new(6.0, 11.0))]
        );
        assert!(app.live_notes_due(), "the timer runs while a note is held");
        device.deliver(&[0x80, 62, 0]);
        run(&mut app, &mut player, 1);
        assert!(lit(&app, 1).is_empty());

        let _ = app.update(Message::Play);
        run(&mut app, &mut player, 20);
        device.deliver(&[0x90, 64, 90]);
        run(&mut app, &mut player, 10);
        let [(64, Held { tick, .. })] = app.live_notes.of(ChannelId(1))[..] else {
            panic!("E5 held: {:?}", app.live_notes);
        };
        assert_eq!(tick, Some(Ticks(44)));
        let playhead = app.playhead.expect("playing");
        let shown = bars(&app.roll.view, Ticks(384), Some(playhead), 64, tick);
        let [bar] = shown[..] else {
            panic!("one bar: {shown:?}");
        };
        assert_eq!(bar.x, 48.0 + 44.0 / 1.5);
        assert!(
            bar.x + bar.width > bar.x + 2.0,
            "it grew toward the playhead"
        );
        device.deliver(&[0x80, 64, 0]);
        run(&mut app, &mut player, 1);
        assert!(lit(&app, 1).is_empty());
        let _ = app.update(Message::Stop);
    }

    // A device's sustain pedal holds a note's bar on the roll past its note-off, until the pedal
    // lifts (the roll reads the player's note events, which end the note there); a pedal linked to
    // a control holds nothing.
    #[test]
    fn a_pedal_holds_a_notes_bar_until_it_lifts() {
        use crate::midi::{ControllerQueue, Router};
        let (mut app, mut player) = p3();
        let device = Router::new(app.session.midi_inbox(), ControllerQueue::default());
        device.deliver(&[0xB0, 64, 127]);
        device.deliver(&[0x90, 62, 100]);
        run(&mut app, &mut player, 1);
        device.deliver(&[0x80, 62, 0]);
        run(&mut app, &mut player, 3);
        assert_eq!(lit(&app, 1), [62], "held by the pedal");
        device.deliver(&[0xB0, 64, 0]);
        run(&mut app, &mut player, 1);
        assert!(lit(&app, 1).is_empty(), "the lift ends it");
        device.links(crate::midi::linked_controls(&{
            let mut project = app.session.project().clone();
            project.midi_links.insert(
                dawsome_engine::project::AutomationTarget::ChannelPan(ChannelId(1)),
                dawsome_engine::project::Controller {
                    cc: 64,
                    channel: None,
                },
            );
            project
        }));
        device.deliver(&[0xB0, 64, 127]);
        device.deliver(&[0x90, 62, 100]);
        run(&mut app, &mut player, 1);
        device.deliver(&[0x80, 62, 0]);
        run(&mut app, &mut player, 1);
        assert!(lit(&app, 1).is_empty(), "a linked pedal holds nothing");
    }

    // The typing keyboard's A (C5, 60) shows on the selected channel's roll the same way, and
    // a note played on an external input channel (p16_unity's Oriole, selected, which plays no
    // sound of its own) draws on its roll all the same.
    #[test]
    fn typed_notes_and_notes_on_an_input_channel_show_on_the_roll() {
        let (mut app, mut player) = p3();
        let a = Press(Key::Character("a".into()), Code::KeyA, Modifiers::empty());
        let Press(key, code, modifiers) = a;
        let _ = app.update(Message::Key(KeyInput {
            window: window::Id::unique(),
            key,
            code: Some(code),
            modifiers,
            pressed: true,
            repeat: false,
        }));
        assert!(app.live_notes_due(), "a key wakes the timer");
        run(&mut app, &mut player, 1);
        assert_eq!(lit(&app, 1), [60]);

        use crate::midi::{ControllerQueue, Router};
        let (mut app, mut player) = app_on(&Path::new(FIXTURES).join("p16_unity.json"));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        assert_eq!(app.selected_channel, Some(ChannelId(1)));
        let device = Router::new(app.session.midi_inbox(), ControllerQueue::default());
        device.deliver(&[0x90, 67, 100]);
        run(&mut app, &mut player, 1);
        assert_eq!(lit(&app, 1), [67]);
    }

    // ---------------------------------------------------------------------------------------
    // The piano roll's edge cases.
    // ---------------------------------------------------------------------------------------

    /// p3_roll with the roll closed: a device holds MIDI key 50, taps key 60 `taps` times and
    /// lets 50 go, the player called after each message and, when `window` says, the window's
    /// activity message after each call; then the roll opens and the timer runs 3 times.
    fn taps_with_the_roll_closed(taps: usize, window: bool) -> (App, Player) {
        use crate::midi::{ControllerQueue, Router};
        let (mut app, mut player) = p3();
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        assert!(!app.panels.piano_roll);
        let device = Router::new(app.session.midi_inbox(), ControllerQueue::default());
        let mut send = |app: &mut App, bytes: [u8; 3]| {
            device.deliver(&bytes);
            player.process(&mut [[0.0; 2]; 512]);
            if window {
                let _ = app.update(Message::MidiActivity);
            }
        };
        send(&mut app, [0x90, 50, 100]);
        for _ in 0..taps {
            send(&mut app, [0x90, 60, 100]);
            send(&mut app, [0x80, 60, 0]);
        }
        send(&mut app, [0x80, 50, 0]);
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        assert!(app.panels.piano_roll);
        run(&mut app, &mut player, 3);
        (app, player)
    }

    // 401 events with the roll closed, more than the player's
    // 256-event ring holds, so the last ends are lost; before the fix keys 50 and 60 stayed
    // lit and the timer ran for good once the roll opened. A lost event clears the live set:
    // none lit, no timer. The control, 50 taps (102 events), is heard whole: none lit either.
    #[test]
    fn notes_lost_with_the_roll_closed_leave_no_key_lit() {
        for taps in [200, 50] {
            let (mut app, mut player) = taps_with_the_roll_closed(taps, false);
            assert!(lit(&app, 1).is_empty(), "{taps} taps: {:?}", lit(&app, 1));
            assert!(!app.live_notes_due(), "{taps} taps: the timer stops");
            run(&mut app, &mut player, 100);
            assert!(lit(&app, 1).is_empty() && !app.live_notes_due());
        }
        let (app, _player) = taps_with_the_roll_closed(200, false);
        assert!(app.session.lost_live_events() > 0, "the ring overflowed");
    }

    // The window's path: each port message reads what the player posted, whether
    // the roll is open or not, so 200 taps never overflow the ring and key 50, held, shows as
    // soon as its message comes.
    #[test]
    fn each_port_message_reads_the_players_notes() {
        use crate::midi::{ControllerQueue, Router};
        let (mut app, mut player) = p3();
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        let device = Router::new(app.session.midi_inbox(), ControllerQueue::default());
        device.deliver(&[0x90, 50, 100]);
        player.process(&mut [[0.0; 2]; 512]);
        let _ = app.update(Message::MidiActivity);
        assert_eq!(
            lit(&app, 1),
            [50],
            "read on the port's message, the roll closed"
        );
        let (mut app, _player) = taps_with_the_roll_closed(200, true);
        assert_eq!(app.session.lost_live_events(), 0, "drained as they came");
        assert!(lit(&app, 1).is_empty());
        assert!(
            app.live_notes_due(),
            "a port message just came: the timer runs on a while"
        );
        app.live_wake = app
            .live_wake
            .map(|when| when - std::time::Duration::from_millis(600));
        assert!(!app.live_notes_due(), "and then stops");
    }

    // The cursor over the roll's grid with A selected gives
    // the roll the keys though the Library was pressed last; the window's cursor leaving
    // (iced sends only CursorLeft) used to leave that hover behind, so Up still moved A. Now
    // the grid and the lane let go of their hover: Up is the Library's walk again.
    #[test]
    fn the_roll_lets_go_of_the_keys_when_the_cursor_leaves_the_window() {
        let (mut app, _player) = roll_alone();
        let mut window = Window::new(&app);
        for over in [grid(300.0, 30.0), lane(50.0, 30.0)] {
            window.mouse(
                &mut app,
                mouse::Event::CursorMoved { position: over },
                mouse::Cursor::Available(over),
            );
            assert!(
                matches!(app.hover, Some(Hover::Roll(_))),
                "{over:?}: {:?}",
                app.hover
            );
            select(&mut app, &[0]);
            app.focus = Panel::Browser;
            assert!(app.roll_has_keys());
            window.mouse(
                &mut app,
                mouse::Event::CursorLeft,
                mouse::Cursor::Unavailable,
            );
            assert_eq!(app.hover, None, "{over:?}");
            assert!(!app.roll_has_keys());
            let asked_up = asked(&mut app, &up());
            assert!(
                !matches!(asked_up, Some(Message::RollKey(_))),
                "{asked_up:?}"
            );
        }
    }

    // With a text box open (the tempo's, a channel's name being
    // typed) and the roll holding the keys, Up and Delete edited notes and closed the box
    // unapplied. Now no roll edit runs while a box is open, in either layout: the note stays,
    // the box stays open.
    #[test]
    fn an_open_text_box_keeps_the_rolls_keys_from_editing_notes() {
        for layout in [NoteLayout::TwoRows, NoteLayout::Piano] {
            for open_box in ["tempo", "rename"] {
                let (mut app, _player) = p3();
                app.typing.layout = layout;
                select(&mut app, &[0]);
                assert!(app.roll_has_keys());
                match open_box {
                    "tempo" => app.tempo_edit = Some("120".to_owned()),
                    _ => app.channel_rename = Some((ChannelId(1), "lea".to_owned())),
                }
                for press in [up(), del(), ctrl("d", Code::KeyD), ctrl("v", Code::KeyV)] {
                    let message = asked(&mut app, &press);
                    assert!(
                        message.as_ref().is_none_or(|message| !matches!(
                            message,
                            Message::RollKey(_) | Message::Delete | Message::Duplicate
                        )),
                        "{layout:?}, {open_box}: {message:?}"
                    );
                    tap(&mut app, &press);
                }
                assert_eq!(lead(&app), [A, B], "{layout:?}, {open_box}");
                let still_open = app.tempo_edit.is_some() || app.channel_rename.is_some();
                assert!(still_open, "{layout:?}, {open_box}: the box stays open");
            }
        }
    }

    // The Library's search box: typed into (it takes the letters itself), it lets
    // Up through, which then moved the selected note while the cursor was over the roll; now
    // it edits nothing until a press lands elsewhere (here on the roll's grid).
    #[test]
    fn typing_in_the_library_search_keeps_the_rolls_keys_from_editing_notes() {
        use crate::ui::browser::SEARCH_INPUT;
        let (mut app, _player) = roll_alone();
        let _ = app.update(Message::TogglePanel(Panel::Browser));
        let mut window = Window::new(&app);
        window.focus(&app, SEARCH_INPUT);
        window.type_keys(&mut app, &[('k', Code::KeyK)]);
        assert_eq!(app.browse.model.search, "k", "the box took the letter");
        select(&mut app, &[0]);
        let over = Hover::Roll(RollPart::Note {
            key: 60,
            velocity: 100,
            edge: false,
        });
        let _ = app.update(Message::Hover(HoverMessage::Over(over)));
        assert!(app.roll_has_keys());
        window.press_named(&mut app, Named::ArrowUp, Code::ArrowUp);
        assert_eq!(
            lead(&app),
            [A, B],
            "Up edits nothing while the search has the keys"
        );
        let _ = app.update(Message::Roll(RollMessage::GridPressed {
            at: Point::new(56.0, 114.0),
            button: mouse::Button::Left,
            double: false,
        }));
        let _ = app.update(Message::Roll(RollMessage::GridReleased(Point::new(
            56.0, 114.0,
        ))));
        tap(&mut app, &up());
        assert_eq!(
            lead(&app),
            [(0, 48, 61), B],
            "a press on the grid gave the roll its keys"
        );
    }

    // A paste lands where the grid was last clicked only in the pattern clicked
    // in. A click at tick 700 in a 2-bar pattern, then Ctrl+V on a 1-bar pattern: before, the
    // copy landed at 700, past the end, and grew the pattern; now it lands at the pattern's
    // start. Pasting again in that pattern lays the copies end to end as before.
    #[test]
    fn a_paste_after_a_pattern_change_lands_at_the_patterns_start() {
        use dawsome_engine::edit::Edit;
        let (mut app, _player) = p3();
        select(&mut app, &[0]);
        tap(&mut app, &ctrl("c", Code::KeyC));
        let _ = app.update(Message::Pattern(PatternMessage::Next));
        let two = app.pattern.expect("pattern 2");
        app.commit(Edit::SetPatternBars {
            pattern: two,
            bars: 2,
        });
        // Tick 700 is x 48 + 700/1.5 at the roll's zoom: the click lands on empty grid, which
        // draws a note there on release; that note is not the point, the click's tick is.
        let x = 48.0 + 700.0 / 1.5;
        let _ = app.update(Message::Roll(RollMessage::GridPressed {
            at: Point::new(x, 150.0),
            button: mouse::Button::Left,
            double: false,
        }));
        assert_eq!(app.roll.paste_at(two), Ticks(696), "700 down to the step");
        let _ = app.update(Message::Roll(RollMessage::GridReleased(Point::new(
            x, 150.0,
        ))));
        let _ = app.update(Message::PatternSelected(PatternId(1)));
        tap(&mut app, &ctrl("v", Code::KeyV));
        assert_eq!(app.session.project().patterns[&PatternId(1)].length_bars, 1);
        assert_eq!(lead(&app), [A, B], "A's copy on A itself: nothing changes");
        let _ = app.update(Message::PatternSelected(two));
        tap(&mut app, &ctrl("v", Code::KeyV));
        assert!(
            notes_of(&app, two.0, 1).contains(&(696, 48, 60)),
            "at the click in its pattern"
        );
    }

    /// The roll alone with the Library open, "k" typed into its search box through the real
    /// widgets, A selected and the roll the last panel pressed in.
    fn typed_into_the_search() -> (App, Player, Window) {
        use crate::ui::browser::SEARCH_INPUT;
        let (mut app, player) = roll_alone();
        let _ = app.update(Message::TogglePanel(Panel::Browser));
        let mut window = Window::new(&app);
        window.focus(&app, SEARCH_INPUT);
        window.type_keys(&mut app, &[('k', Code::KeyK)]);
        assert_eq!(app.browse.model.search, "k");
        select(&mut app, &[0]);
        app.focus = Panel::PianoRoll;
        (app, player, window)
    }

    // Once the search box lets go of the keys
    // (a press elsewhere, here the roll's Notes button twice; or Esc, which closes the
    // instrument window first), the roll's keys work again at once. Before, the flag kept by
    // a list of presses missed both and Up did nothing until a press on the grid.
    #[test]
    fn the_rolls_keys_come_back_once_the_search_box_lets_go() {
        let (mut app, _player, _window) = typed_into_the_search();
        for _ in 0..2 {
            let _ = app.update(Message::Roll(RollMessage::MenuButton));
        }
        tap(&mut app, &up());
        assert_eq!(lead(&app), [(0, 48, 61), B], "after the Notes button");

        let (mut app, _player, mut window) = typed_into_the_search();
        app.open_instrument(ChannelId(1));
        assert!(app.instrument_on().is_some());
        window.type_keys(&mut app, &[('i', Code::KeyI)]);
        let _ = app.update(Message::Escape(window::Id::unique()));
        assert!(app.instrument_on().is_none(), "Esc closed the window first");
        tap(&mut app, &up());
        assert_eq!(lead(&app), [(0, 48, 61), B], "after Esc");
    }

    // ... and while the search box has the keys (typed into, nothing done since but key
    // releases, hovers and timers), no key edits the roll: Up, Shift+Up, Down and Ctrl+D, the
    // ones the box lets through.
    #[test]
    fn typing_in_the_search_never_fires_the_rolls_keys() {
        let (mut app, mut player, mut window) = typed_into_the_search();
        let over = Hover::Roll(RollPart::Empty { key: 60 });
        let _ = app.update(Message::Hover(HoverMessage::Over(over)));
        run(&mut app, &mut player, 3);
        for (named, code, modifiers) in [
            (Named::ArrowUp, Code::ArrowUp, Modifiers::empty()),
            (Named::ArrowUp, Code::ArrowUp, Modifiers::SHIFT),
            (Named::ArrowDown, Code::ArrowDown, Modifiers::empty()),
        ] {
            tap(&mut app, &Press(Key::Named(named), code, modifiers));
        }
        tap(&mut app, &ctrl("d", Code::KeyD));
        window.type_keys(&mut app, &[('i', Code::KeyI)]);
        window.press_named(&mut app, Named::ArrowUp, Code::ArrowUp);
        assert_eq!(lead(&app), [A, B], "nothing edited");
        assert_eq!(app.browse.model.search, "ki");
    }

    // ---------------------------------------------------------------------------------------
    // The Chord window (gen_p46_expected.py): p46_chord_shot.json, C major, single notes on
    // one channel (60 and 69 at 0, 65 at 192, 67 at 288), nothing selected, so the window acts
    // on the whole channel. Expected documents come from the generator's case
    // "shot_whole_channel".
    // ---------------------------------------------------------------------------------------

    /// The generator's case `name`.
    fn p46_case(name: &str) -> serde_json::Value {
        let text = std::fs::read_to_string(Path::new(FIXTURES).join("p46_expected.json"))
            .expect("p46_expected.json (run gen_p46_expected.py --write tests/fixtures)");
        let expected: serde_json::Value = serde_json::from_str(&text).expect("parses");
        expected["cases"][name].clone()
    }

    /// p46_chord_shot.json with the piano roll open on its channel, nothing selected.
    fn chord_shot() -> (App, Player) {
        let (mut app, player) = app_on(&Path::new(FIXTURES).join("p46_chord_shot.json"));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        assert!(app.panels.piano_roll && app.roll.selection.is_empty());
        (app, player)
    }

    fn send_chord(app: &mut App, message: ChordMessage) {
        let _ = app.update(Message::Chord(message));
    }

    fn chord_form(app: &App) -> Option<crate::ui::roll::ChordForm> {
        match app.helper {
            Some(HelperForm::Chord(form)) => Some(form),
            _ => None,
        }
    }

    fn chord_words(app: &App) -> Option<String> {
        app.chord_line().map(|line| line.to_string())
    }

    // Opened from the notes menu's row, the window previews the in-key triads on the notes as
    // they were (the originals faint), the document untouched; Apply writes the generator's
    // document as one undo step named "Chord", which undoes to the bytes before and redoes.
    #[test]
    fn the_chord_window_previews_then_applies_the_generators_document_as_one_step() {
        use crate::ui::hint::NoteRow;
        use crate::ui::piano_roll::note_row_message;
        let (mut app, _player) = chord_shot();
        let case = p46_case("shot_whole_channel");
        let before = document(&app);
        assert_eq!(before, case["before"].as_str().expect("before"));
        let steps = app.session.history().undo_len();
        let open = note_row_message(NoteRow::Chord, false, false, true).expect("acts");
        let _ = app.update(open);
        assert_eq!(chord_form(&app), Some(Default::default()));
        let place = |notes: &serde_json::Value| -> Vec<(i64, i64, u8)> {
            let mut placed: Vec<_> = notes
                .as_array()
                .expect("notes")
                .iter()
                .map(|note| {
                    let key = note.get("key").and_then(serde_json::Value::as_u64);
                    let key = u8::try_from(key.unwrap_or(60)).expect("a key");
                    (
                        note["tick"].as_i64().expect("tick"),
                        note["length"].as_i64().expect("len"),
                        key,
                    )
                })
                .collect();
            placed.sort_by_key(|&(start, _, key)| (start, key));
            placed
        };
        let after: serde_json::Value =
            serde_json::from_str(case["after"].as_str().expect("after")).expect("parses");
        let (shown, faint) = app.piano_roll().drawn();
        assert_eq!(shown, place(&after["patterns"][0]["notes"]));
        assert_eq!(faint, place(&case["inverse"]["add"]));
        assert_eq!(document(&app), before, "a preview writes nothing");
        assert_eq!(chord_words(&app).as_deref(), Some("3 chords."));
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!(app.helper, None);
        assert_eq!(document(&app), case["after"].as_str().expect("after"));
        assert_eq!(app.session.history().undo_len(), steps + 1);
        assert_eq!(app.session.history().undo_name(), Some("Chord"));
        undo_redo_round_trip(&mut app, &before);
    }

    // One helper window at a time: Chord opened over Quantize puts Quantize away unapplied, and
    // Quantize over Chord the same; Close and Esc put Chord away; nothing is written. The choice
    // is kept for the next opening only once applied, as Quantize's is.
    #[test]
    fn one_helper_window_at_a_time_and_the_choice_kept_once_applied() {
        use dawsome_engine::notes::Stack;
        let (mut app, _player) = chord_shot();
        let before = document(&app);
        send_quantize(&mut app, QuantizeMessage::Open);
        send_chord(&mut app, ChordMessage::Open);
        assert!(app.quantize_form.is_none() && app.helper.is_some());
        send_quantize(&mut app, QuantizeMessage::Open);
        assert!(app.quantize_form.is_some() && app.helper.is_none());
        send_chord(&mut app, ChordMessage::Open);
        send_chord(&mut app, ChordMessage::Stack(Stack::Seventh));
        send_chord(&mut app, ChordMessage::Close);
        assert_eq!(app.helper, None);
        send_chord(&mut app, ChordMessage::Open);
        assert_eq!(chord_form(&app).map(|form| form.stack), Some(Stack::Triad));
        let _ = app.update(Message::ClearSelection);
        assert_eq!(app.helper, None, "Esc closes it");
        assert_eq!(document(&app), before);
        send_chord(&mut app, ChordMessage::Open);
        send_chord(&mut app, ChordMessage::Stack(Stack::Seventh));
        send_chord(&mut app, ChordMessage::Inversion(3));
        send_chord(&mut app, ChordMessage::Apply);
        send_chord(&mut app, ChordMessage::Open);
        let form = chord_form(&app).expect("open");
        assert_eq!((form.stack, form.inversion), (Stack::Seventh, 3));
    }

    // Which scale: the roll's Scale wins over the project's key (C major pentatonic leaves F,
    // outside it, as it is); with neither, In key is not offered and the shape is used.
    #[test]
    fn the_chord_window_stacks_in_the_rolls_scale_then_the_key_else_shapes() {
        use crate::ui::scale::{Root, Scale, ScaleMode};
        use dawsome_engine::edit::Edit;
        use dawsome_engine::notes::Shape;
        let (mut app, _player) = chord_shot();
        app.roll.scale = Scale {
            root: Root(0),
            mode: ScaleMode::MajorPentatonic,
        };
        send_chord(&mut app, ChordMessage::Open);
        assert_eq!(
            chord_words(&app).as_deref(),
            Some("2 chords. 1 note outside the key left as it is.")
        );
        assert!(app.chord_keyed());
        app.roll.scale = Scale::default();
        app.commit(Edit::SetKey { key: None });
        assert!(!app.chord_keyed());
        send_chord(&mut app, ChordMessage::Shape(Shape::Minor));
        assert_eq!(chord_words(&app).as_deref(), Some("3 chords."));
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!(
            lead_of_shot(&app)[..3],
            [(0, 192, 60), (0, 192, 63), (0, 192, 67)]
        );
    }

    fn lead_of_shot(app: &App) -> Vec<(i64, i64, u8)> {
        notes_of(app, 1, 1)
    }

    // A change from elsewhere while the window is open: the preview works from the originals
    // still there (Quantize's rule), so a note deleted meanwhile is neither chorded nor named
    // by the edit; on another channel the window shows nothing and Apply does nothing. The
    // preview is kept while nothing it reads changes, and worked out again when the notes do.
    #[test]
    fn the_chord_preview_follows_changes_from_elsewhere_and_is_kept_between_draws() {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::project::Note;
        let (mut app, _player) = chord_shot();
        send_chord(&mut app, ChordMessage::Open);
        let form = chord_form(&app).expect("open");
        let preview = |app: &App| {
            let project = app.session.project();
            let target = Target::of(project, app.pattern, app.selected_channel).expect("target");
            app.roll
                .chord_preview(&target, form, project.key)
                .expect("previews")
        };
        let first = preview(&app);
        assert!(
            std::sync::Arc::ptr_eq(&first, &preview(&app)),
            "kept between draws"
        );
        app.commit(Edit::ReplaceNotes {
            pattern: PatternId(1),
            remove: vec![Note {
                channel: ChannelId(1),
                start: Ticks(192),
                length: Ticks(96),
                velocity: 0.75,
                key: 65,
            }],
            add: vec![],
        });
        assert!(
            !std::sync::Arc::ptr_eq(&first, &preview(&app)),
            "worked out again"
        );
        assert_eq!(chord_words(&app).as_deref(), Some("2 chords."));
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!(
            lead_of_shot(&app),
            [
                (0, 192, 60),
                (0, 192, 64),
                (0, 192, 67),
                (288, 96, 67),
                (288, 96, 71),
                (288, 96, 74)
            ]
        );
        app.selected_channel = Some(ChannelId(2));
        send_chord(&mut app, ChordMessage::Open);
        app.selected_channel = Some(ChannelId(1));
        assert_eq!(chord_words(&app), None, "opened on another channel");
        let steps = app.session.history().undo_len();
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!(app.session.history().undo_len(), steps);
    }

    // The cap: 5001 roots of a Seventh would put in 20004 notes; the line says so and Apply
    // does nothing, the window staying; a Triad's 15003 apply.
    #[test]
    fn the_chord_window_refuses_past_the_cap_with_a_line() {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::notes::Stack;
        use dawsome_engine::project::Note;
        let (mut app, _player) = chord_shot();
        let pattern = PatternId(1);
        let old = app.session.project().patterns[&pattern].notes.clone();
        let roots = (0..5001)
            .map(|tick| Note {
                channel: ChannelId(1),
                start: Ticks(tick),
                length: Ticks(1),
                velocity: 0.75,
                key: 60,
            })
            .collect();
        app.commit(Edit::Transaction(vec![
            Edit::ReplaceNotes {
                pattern,
                remove: old,
                add: roots,
            },
            Edit::SetPatternBars { pattern, bars: 14 },
        ]));
        send_chord(&mut app, ChordMessage::Open);
        send_chord(&mut app, ChordMessage::Stack(Stack::Seventh));
        assert_eq!(
            chord_words(&app).as_deref(),
            Some("20004 notes would go in: one Apply puts in at most 20000.")
        );
        let steps = app.session.history().undo_len();
        send_chord(&mut app, ChordMessage::Apply);
        assert!(app.helper.is_some(), "the window stays");
        assert_eq!(app.session.history().undo_len(), steps);
        send_chord(&mut app, ChordMessage::Stack(Stack::Triad));
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!(lead_of_shot(&app).len(), 15003);
        assert_eq!(app.session.history().undo_name(), Some("Chord"));
    }

    // The notes menu with Chord…, Arpeggiate…, Strum… and the two scale steps: 17 rows on a
    // right press, 17 · 26 + 2 · 4 = 450 px; the Notes button's the same less Cut, Copy, Paste,
    // Duplicate and Delete (0.1.9), in the same order: 12 rows, 12 · 26 + 2 · 4 = 320 px.
    // Chord's and Arpeggiate's labels no wider than "Chop at snap", and every label inside the
    // menu's width less its rows' padding (10 a side) and its scroll bar's 4 px.
    #[test]
    fn the_chord_row_fits_the_notes_menu() {
        use crate::ui::fonts::size;
        use crate::ui::hint::NoteRow;
        use crate::ui::menu;
        use crate::ui::piano_roll::NOTE_MENU_WIDTH;
        use crate::ui::text_fit::text_width;
        assert_eq!(NoteRow::ALL.len(), 17);
        let height = NoteRow::ALL.len() as f32 * menu::ROW_HEIGHT + 2.0 * menu::PADDING;
        assert_eq!(height, 450.0);
        let clipboard = [
            NoteRow::Cut,
            NoteRow::Copy,
            NoteRow::Paste,
            NoteRow::Duplicate,
            NoteRow::Delete,
        ];
        let rest: Vec<NoteRow> = NoteRow::ALL
            .into_iter()
            .filter(|row| !clipboard.contains(row))
            .collect();
        assert_eq!(NoteRow::ON_BUTTON[..], rest[..]);
        let height = NoteRow::ON_BUTTON.len() as f32 * menu::ROW_HEIGHT + 2.0 * menu::PADDING;
        assert_eq!(height, 320.0);
        let widest = |row: NoteRow| text_width(row.label(), size::BODY);
        assert!(widest(NoteRow::Chord) <= widest(NoteRow::Chop));
        assert!(widest(NoteRow::Arpeggiate) <= widest(NoteRow::Chop));
        for row in NoteRow::ALL {
            assert!(
                widest(row) <= NOTE_MENU_WIDTH - 2.0 * 10.0 - 4.0,
                "{row:?}: {}",
                widest(row)
            );
        }
    }

    /// `app`'s piano roll as the roll's own window lays it out, `size` big, dumped offscreen.
    fn roll_window_dump(app: &App, size: Size) -> serde_json::Value {
        super::super::layout_dump::dump(
            app.panel_window_view(Panel::PianoRoll),
            size,
            crate::zoom::Zoom::DEFAULT,
            1.0,
        )
    }

    /// The dump's text runs as (text, x, y, height, scrolled).
    fn runs(dump: &serde_json::Value) -> Vec<(String, f32, f32, f32, bool)> {
        dump["texts"]
            .as_array()
            .expect("texts")
            .iter()
            .map(|run| {
                let at = |field: &str| run[field].as_f64().expect("a number") as f32;
                (
                    run["text"].as_str().expect("text").to_owned(),
                    at("x"),
                    at("y"),
                    at("height"),
                    run["scrolled"].as_bool().expect("scrolled"),
                )
            })
            .collect()
    }

    // The Notes button's menu (12 rows, 320 px) in the roll's own window at its
    // least, 608 x 224 (ROLL_WINDOW_MIN_WIDTH, MIN_ROLL_HEIGHT): every row is laid out, each
    // either inside the window or in the menu's scrolling rows, and some of them scroll.
    #[test]
    fn every_notes_menu_row_is_in_reach_at_the_rolls_least_size() {
        use crate::ui::hint::NoteRow;
        let (mut app, _player) = chord_shot();
        let _ = app.update(Message::Roll(RollMessage::MenuButton));
        assert!(app.roll.menu.is_some());
        let least = Size::new(
            crate::desktop::ROLL_WINDOW_MIN_WIDTH,
            crate::ui::panels::MIN_ROLL_HEIGHT,
        );
        let runs = runs(&roll_window_dump(&app, least));
        // Under its Notes button, never over it: the menu (320 px) fits neither below nor above
        // it here, so it takes the room below, its rows scrolling (it covered the button when it
        // ended on the window's foot).
        let run_of = |words: &str| {
            runs.iter()
                .find(|run| run.0 == words)
                .unwrap_or_else(|| panic!("{words} laid out"))
                .clone()
        };
        let (button, first) = (run_of("Notes"), run_of("Quantize\u{2026}"));
        assert!(
            first.2 >= button.2 + button.3 && (first.1 - button.1).abs() <= 12.0,
            "{button:?} {first:?}"
        );
        let mut scrolled = 0;
        for row in NoteRow::ON_BUTTON {
            let (_, _, y, height, scrolls) = runs
                .iter()
                .find(|run| run.0 == row.label())
                .unwrap_or_else(|| panic!("{row:?} laid out: {runs:?}"));
            let inside = *y >= 0.0 && y + height <= least.height;
            assert!(inside || *scrolls, "{row:?} out of reach at y {y}");
            scrolled += usize::from(*scrolls);
        }
        assert_eq!(
            scrolled,
            NoteRow::ON_BUTTON.len(),
            "the rows scroll in a window this short"
        );
    }

    // With nothing selected Chord and
    // Arpeggiate act only on notes that start inside the pattern; a note kept past a shortened
    // pattern's end stays exactly as it is and the pattern stays 1 bar (Chord's line counts 3
    // chords, not 4). A selection is taken as given: Select all (Ctrl+A's) takes the note past
    // the end too (the roll shows it, dimmed), which is then chorded where it is, still without
    // growing the pattern.
    #[test]
    fn helpers_leave_notes_past_the_end_and_never_grow_the_pattern() {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::project::Note;
        let past = Note {
            channel: ChannelId(1),
            start: Ticks(400),
            length: Ticks(10),
            velocity: 0.75,
            key: 62,
        };
        let shortened = |app: &mut App| {
            let pattern = PatternId(1);
            app.commit(Edit::SetPatternBars { pattern, bars: 2 });
            app.commit(Edit::ReplaceNotes {
                pattern,
                remove: vec![],
                add: vec![past.clone()],
            });
            app.commit(Edit::SetPatternBars { pattern, bars: 1 });
        };
        let bars = |app: &App| app.session.project().patterns[&PatternId(1)].length_bars;
        let past_notes = |app: &App| -> Vec<(i64, i64, u8)> {
            lead_of_shot(app)
                .into_iter()
                .filter(|n| n.0 >= 384)
                .collect()
        };
        let (mut app, _player) = chord_shot();
        shortened(&mut app);
        let before = document(&app);
        send_chord(&mut app, ChordMessage::Open);
        assert_eq!(chord_words(&app).as_deref(), Some("3 chords."));
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!((bars(&app), past_notes(&app)), (1, vec![(400, 10, 62)]));
        assert_eq!(app.session.history().undo_name(), Some("Chord"));
        let after = document(&app);
        let _ = app.update(Message::Undo);
        assert_eq!(document(&app), before, "one undo");
        let _ = app.update(Message::Redo);
        assert_eq!(document(&app), after, "redone");
        let _ = app.update(Message::Undo);
        send_arpeggiate(&mut app, ArpMessage::Open);
        send_arpeggiate(&mut app, ArpMessage::Apply);
        assert_eq!((bars(&app), past_notes(&app)), (1, vec![(400, 10, 62)]));
        let _ = app.update(Message::Undo);
        assert_eq!(document(&app), before);
        let project = app.session.project();
        let target = Target::of(project, app.pattern, app.selected_channel).expect("target");
        app.roll.select_all(&target);
        assert!(app.roll.selection.contains(&(ChannelId(1), Ticks(400), 62)));
        send_chord(&mut app, ChordMessage::Open);
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!(
            (bars(&app), past_notes(&app)),
            (1, vec![(400, 10, 62), (400, 10, 65), (400, 10, 69)])
        );
    }

    // File → New puts an open Chord, Arpeggiate or Quantize
    // window away unapplied, so none stays over the new document's roll.
    #[test]
    fn a_new_document_closes_the_helper_windows() {
        use crate::app::files::FileMessage;
        for open in [
            Message::Chord(ChordMessage::Open),
            Message::Arpeggiate(ArpMessage::Open),
            Message::Strum(StrumMessage::Open),
            Message::Quantize(QuantizeMessage::Open),
        ] {
            let (mut app, _player) = chord_shot();
            let _ = app.update(open.clone());
            assert!(
                app.helper.is_some() || app.quantize_form.is_some(),
                "{open:?}"
            );
            let _ = app.update(Message::File(FileMessage::New));
            assert!(
                app.helper.is_none() && app.quantize_form.is_none(),
                "{open:?}"
            );
            assert_eq!(
                app.piano_roll().drawn().1,
                Vec::new(),
                "nothing faint: {open:?}"
            );
        }
        // The choices applied last are the session's: a new document keeps them.
        use dawsome_engine::notes::ArpPattern;
        let (mut app, _player) = chord_shot();
        send_arpeggiate(&mut app, ArpMessage::Open);
        send_arpeggiate(&mut app, ArpMessage::Pattern(ArpPattern::Down));
        send_arpeggiate(&mut app, ArpMessage::Apply);
        send_chord(&mut app, ChordMessage::Open);
        send_chord(&mut app, ChordMessage::Voicing(true));
        send_chord(&mut app, ChordMessage::Apply);
        // Quantize's and Strum's too (0.1.9: Quantize's went back to its first choice).
        send_quantize(&mut app, QuantizeMessage::Open);
        send_quantize(&mut app, QuantizeMessage::Strength(40));
        send_quantize(&mut app, QuantizeMessage::Apply);
        send_strum(&mut app, StrumMessage::Open);
        send_strum(&mut app, StrumMessage::Delay(9));
        send_strum(&mut app, StrumMessage::Apply);
        let (quantize, strum) = (app.roll.quantize, app.roll.strum);
        assert_eq!((quantize.strength, strum.delay), (40, 9));
        let _ = app.update(Message::File(FileMessage::New));
        let answer = FileMessage::Unsaved(crate::app::files::Choice::DontSave);
        let _ = app.update(Message::File(answer));
        assert_eq!(app.session.history().undo_len(), 0, "a new document");
        assert_eq!(app.roll.arpeggio.pattern, ArpPattern::Down);
        assert!(app.roll.chord.open);
        assert_eq!((app.roll.quantize, app.roll.strum), (quantize, strum));
    }

    // Where a helper window stands: centred, the Chord window covered the very notes it
    // previews. Now it stands at the roll's right under its strip: at 1000 x 560 with the roll alone its title
    // is right of the window's middle and under the strip, the notes at the pattern's start
    // (x < 500) clear of it. In the roll's own window at its least (608 x 224) it does not fit
    // there and is centred, as before; at 608 x 560 it stands under the strip again.
    #[test]
    fn the_helper_windows_stand_at_the_rolls_right_under_its_strip() {
        use crate::ui::beside_roll::MARGIN;
        use crate::ui::layout::TOOLBAR_HEIGHT;
        use crate::ui::piano_layout::STRIP_HEIGHT;
        let title = |dump: &serde_json::Value, words: &str| {
            runs(dump)
                .into_iter()
                .find(|run| run.0 == words)
                .map(|run| (run.1, run.2))
                .unwrap_or_else(|| panic!("no {words}"))
        };
        for (open, words) in [
            (Message::Chord(ChordMessage::Open), "Chord"),
            (Message::Arpeggiate(ArpMessage::Open), "Arpeggiate"),
            (Message::Strum(StrumMessage::Open), "Strum"),
            (Message::Quantize(QuantizeMessage::Open), "Quantize"),
        ] {
            let (mut app, _player) = chord_shot();
            app.window_size = Size::new(1000.0, 560.0);
            let _ = app.update(open);
            let main = super::super::layout_dump::dump(
                app.view(),
                app.window_size,
                crate::zoom::Zoom::DEFAULT,
                1.0,
            );
            let (x, y) = title(&main, words);
            assert!(x > 500.0, "{words} at {x}");
            assert!(
                y >= TOOLBAR_HEIGHT + STRIP_HEIGHT + MARGIN,
                "{words} at {y}"
            );
            let least = roll_window_dump(&app, Size::new(608.0, 224.0));
            let (_, y_least) = title(&least, words);
            assert!(
                y_least < STRIP_HEIGHT + MARGIN,
                "{words} centred at {y_least}"
            );
            // Its rows scroll there rather than being squeezed: its Apply is whole, in reach.
            let apply = if words == "Quantize" {
                "Quantize"
            } else {
                "Apply"
            };
            let (_, _, y, height, scrolled) = runs(&least)
                .into_iter()
                .rfind(|run| run.0 == apply)
                .expect("an apply button");
            assert!(height > 10.0, "{words}: {apply} squeezed to {height}");
            assert!(
                scrolled || y + height <= 224.0,
                "{words}: {apply} out of reach"
            );
            let tall = roll_window_dump(&app, Size::new(608.0, 560.0));
            let (_, y_tall) = title(&tall, words);
            assert!(
                (STRIP_HEIGHT + MARGIN..STRIP_HEIGHT + MARGIN + 30.0).contains(&y_tall),
                "{words} under the strip at {y_tall}"
            );
        }
    }

    fn send_arpeggiate(app: &mut App, message: ArpMessage) {
        let _ = app.update(Message::Arpeggiate(message));
    }

    fn arpeggio_form(app: &App) -> Option<dawsome_engine::notes::Arpeggio> {
        match app.helper {
            Some(HelperForm::Arpeggiate(form)) => Some(form),
            _ => None,
        }
    }

    fn arpeggio_words(app: &App) -> Option<String> {
        app.arpeggio_line().map(|line| line.to_string())
    }

    /// The generator's Arpeggiate case `name`.
    fn p46_arpeggio(name: &str) -> serde_json::Value {
        let text = std::fs::read_to_string(Path::new(FIXTURES).join("p46_expected.json"))
            .expect("p46_expected.json (run gen_p46_expected.py --write tests/fixtures)");
        let expected: serde_json::Value = serde_json::from_str(&text).expect("parses");
        expected["arpeggios"][name].clone()
    }

    // Opened from the notes menu's row on p46_arp_shot (a C major chord a bar long), the window
    // previews Up in sixteenths at 50 % (the originals faint), writing nothing; Apply writes the
    // generator's document (a1_up_16th) as one undo step named "Arpeggiate", which undoes to the
    // bytes before and redoes. Down's preview is its case's; Random's Reroll draws seed 1, the
    // preview following, and the choice (seed with it) is kept once applied.
    #[test]
    fn the_arpeggiate_window_previews_then_applies_the_generators_document_as_one_step() {
        use crate::ui::hint::NoteRow;
        use crate::ui::piano_roll::note_row_message;
        use dawsome_engine::notes::{ArpPattern, Arpeggio};
        let (mut app, _player) = app_on(&Path::new(FIXTURES).join("p46_arp_shot.json"));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        let case = p46_arpeggio("a1_up_16th");
        let before = document(&app);
        assert_eq!(before, case["before"].as_str().expect("before"));
        let steps = app.session.history().undo_len();
        let open = note_row_message(NoteRow::Arpeggiate, false, false, true).expect("acts");
        let _ = app.update(open);
        assert_eq!(arpeggio_form(&app), Some(Arpeggio::default()));
        assert_eq!(arpeggio_words(&app).as_deref(), Some("1 chord"));
        let (shown, faint) = app.piano_roll().drawn();
        assert_eq!(shown.len(), 16);
        assert_eq!(faint, [(0, 384, 60), (0, 384, 64), (0, 384, 67)]);
        assert_eq!(document(&app), before, "a preview writes nothing");
        let keys_of_preview = |app: &App| -> Vec<u8> {
            let mut shown = app.piano_roll().drawn().0;
            shown.sort();
            shown.into_iter().map(|(_, _, key)| key).collect()
        };
        let case_keys = |name: &str| -> Vec<u8> {
            p46_arpeggio(name)["inverse"]["remove"]
                .as_array()
                .expect("notes")
                .iter()
                .map(|note| {
                    note.get("key")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(60) as u8
                })
                .collect()
        };
        send_arpeggiate(&mut app, ArpMessage::Pattern(ArpPattern::Down));
        assert_eq!(keys_of_preview(&app), case_keys("a2_down"));
        send_arpeggiate(&mut app, ArpMessage::Pattern(ArpPattern::Random));
        send_arpeggiate(&mut app, ArpMessage::Octaves(2));
        assert_eq!(keys_of_preview(&app), case_keys("a8_random_seed_0"));
        send_arpeggiate(&mut app, ArpMessage::Reroll);
        assert_eq!(arpeggio_form(&app).map(|form| form.seed), Some(1));
        assert_eq!(keys_of_preview(&app), case_keys("a8_random_seed_1"));
        send_arpeggiate(&mut app, ArpMessage::Close);
        assert_eq!(document(&app), before);
        send_arpeggiate(&mut app, ArpMessage::Open);
        assert_eq!(
            arpeggio_form(&app),
            Some(Arpeggio::default()),
            "kept once applied only"
        );
        send_arpeggiate(&mut app, ArpMessage::Apply);
        assert_eq!(app.helper, None);
        assert_eq!(document(&app), case["after"].as_str().expect("after"));
        assert_eq!(app.session.history().undo_len(), steps + 1);
        assert_eq!(app.session.history().undo_name(), Some("Arpeggiate"));
        undo_redo_round_trip(&mut app, &before);
        let _ = app.update(Message::Undo);
        send_arpeggiate(&mut app, ArpMessage::Open);
        send_arpeggiate(&mut app, ArpMessage::Pattern(ArpPattern::Random));
        send_arpeggiate(&mut app, ArpMessage::Reroll);
        send_arpeggiate(&mut app, ArpMessage::Apply);
        send_arpeggiate(&mut app, ArpMessage::Open);
        let kept = arpeggio_form(&app).expect("open");
        assert_eq!((kept.pattern, kept.seed), (ArpPattern::Random, 1));
    }

    // The cap through the app: 626 two-note chords a bar long at 1/32 would put in 20032 notes;
    // the line says so and Apply does nothing, the window staying; at 1/16 (10016) it applies.
    #[test]
    fn the_arpeggiate_window_refuses_past_the_cap_with_a_line() {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::notes::ArpRate;
        use dawsome_engine::project::Note;
        let (mut app, _player) = chord_shot();
        let pattern = PatternId(1);
        let old = app.session.project().patterns[&pattern].notes.clone();
        let chords = (0..626)
            .flat_map(|c| {
                [60, 64].map(|key| Note {
                    channel: ChannelId(1),
                    start: Ticks(384 * c),
                    length: Ticks(384),
                    velocity: 0.75,
                    key,
                })
            })
            .collect();
        app.commit(Edit::Transaction(vec![
            Edit::ReplaceNotes {
                pattern,
                remove: old,
                add: chords,
            },
            Edit::SetPatternBars { pattern, bars: 626 },
        ]));
        send_arpeggiate(&mut app, ArpMessage::Open);
        send_arpeggiate(&mut app, ArpMessage::Rate(ArpRate::ThirtySecond));
        assert_eq!(
            arpeggio_words(&app).as_deref(),
            Some("20032 notes would go in: one Apply puts in at most 20000.")
        );
        let steps = app.session.history().undo_len();
        send_arpeggiate(&mut app, ArpMessage::Apply);
        assert!(app.helper.is_some(), "the window stays");
        assert_eq!(app.session.history().undo_len(), steps);
        send_arpeggiate(&mut app, ArpMessage::Rate(ArpRate::Sixteenth));
        assert_eq!(arpeggio_words(&app).as_deref(), Some("626 chords"));
        send_arpeggiate(&mut app, ArpMessage::Apply);
        assert_eq!(lead_of_shot(&app).len(), 626 * 16);
        assert_eq!(app.session.history().undo_name(), Some("Arpeggiate"));
    }

    fn arpeggio_short_words(app: &App) -> Option<String> {
        app.arpeggio_line().and_then(|line| line.short_words())
    }

    // The generator's short cases through the app: a triad a 16th long (short_triad_one_step,
    // short 1) and one three 16ths long (triad_three_steps_not_short, 0). Together, nothing
    // selected, the window says "1 chord too short for this rate" under "2 chords" and follows
    // its controls live: at 1/32 the long triad has 6 steps and the short one 2, still short;
    // at 1/8 both are ("2 chords …"); the Chord pattern never is; at 1/16 again, back to one.
    // Applied, the notes are the generator's for the short triad: the line changes no note.
    #[test]
    fn the_arpeggiate_window_says_how_many_chords_are_too_short_for_the_rate() {
        use dawsome_engine::notes::{ArpPattern, ArpRate};
        let case = p46_arpeggio("short_triad_one_step");
        assert_eq!(case["short"].as_u64(), Some(1));
        assert_eq!(
            p46_arpeggio("triad_three_steps_not_short")["short"].as_u64(),
            Some(0)
        );
        let triad = |start: i64, length: i64| [60, 64, 67].map(|key| cn(start, length, key, 0.75));
        let (mut app, _player) = shot_with([triad(0, 24), triad(96, 72)].concat(), 1);
        send_arpeggiate(&mut app, ArpMessage::Open);
        assert_eq!(arpeggio_words(&app).as_deref(), Some("2 chords"));
        assert_eq!(
            arpeggio_short_words(&app).as_deref(),
            Some("1 chord too short for this rate")
        );
        send_arpeggiate(&mut app, ArpMessage::Rate(ArpRate::ThirtySecond));
        assert_eq!(
            arpeggio_short_words(&app).as_deref(),
            Some("1 chord too short for this rate")
        );
        send_arpeggiate(&mut app, ArpMessage::Rate(ArpRate::Eighth));
        assert_eq!(
            arpeggio_short_words(&app).as_deref(),
            Some("2 chords too short for this rate")
        );
        send_arpeggiate(&mut app, ArpMessage::Pattern(ArpPattern::Chord));
        assert_eq!(arpeggio_short_words(&app), None);
        send_arpeggiate(&mut app, ArpMessage::Pattern(ArpPattern::Up));
        send_arpeggiate(&mut app, ArpMessage::Rate(ArpRate::Sixteenth));
        assert_eq!(
            arpeggio_short_words(&app).as_deref(),
            Some("1 chord too short for this rate")
        );
        let (mut app, _player) = shot_with(triad(0, 24).to_vec(), 1);
        send_arpeggiate(&mut app, ArpMessage::Open);
        send_arpeggiate(&mut app, ArpMessage::Apply);
        let stated: Vec<(i64, u8, i64)> = case["inverse"]["remove"]
            .as_array()
            .expect("notes")
            .iter()
            .map(|note| {
                (
                    note["tick"].as_i64().expect("tick"),
                    note.get("key")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(60) as u8,
                    note["length"].as_i64().expect("length"),
                )
            })
            .collect();
        let pattern = &app.session.project().patterns[&PatternId(1)];
        let applied: Vec<(i64, u8, i64)> = pattern
            .notes
            .iter()
            .filter(|note| note.channel == ChannelId(1))
            .map(|note| (note.start.0, note.key, note.length.0))
            .collect();
        assert_eq!(applied, stated);
    }

    fn send_strum(app: &mut App, message: StrumMessage) {
        let _ = app.update(Message::Strum(message));
    }

    fn strum_words(app: &App) -> Option<String> {
        app.strum_line().map(|line| line.to_string())
    }

    /// The generator's case `name` of the list `list`.
    fn p46_of(list: &str, name: &str) -> serde_json::Value {
        let text = std::fs::read_to_string(Path::new(FIXTURES).join("p46_expected.json"))
            .expect("p46_expected.json (run gen_p46_expected.py --write tests/fixtures)");
        let expected: serde_json::Value = serde_json::from_str(&text).expect("parses");
        expected[list][name].clone()
    }

    fn short(app: &App) -> Vec<(i64, i64, u8)> {
        lead_of_shot(app)
    }

    /// chord_shot with its notes replaced by `add` while 2 bars long, then `bars` long.
    fn shot_with(add: Vec<dawsome_engine::project::Note>, bars: u32) -> (App, Player) {
        use dawsome_engine::edit::Edit;
        let (mut app, player) = chord_shot();
        let pattern = PatternId(1);
        let old = app.session.project().patterns[&pattern].notes.clone();
        app.commit(Edit::SetPatternBars { pattern, bars: 2 });
        app.commit(Edit::ReplaceNotes {
            pattern,
            remove: old,
            add,
        });
        app.commit(Edit::SetPatternBars { pattern, bars });
        (app, player)
    }

    fn cn(start: i64, length: i64, key: u8, velocity: f32) -> dawsome_engine::project::Note {
        dawsome_engine::project::Note {
            channel: ChannelId(1),
            start: Ticks(start),
            length: Ticks(length),
            velocity,
            key,
        }
    }

    // Opened from the notes menu's row on p46_strum_shot (C major and F major chords, nothing
    // selected), the window previews Low to high at 4 ticks with ends kept (the originals
    // faint), writing nothing; its delay reads "4 ticks · 21 ms" at 120 BPM; Apply writes the
    // generator's document (shot_low_to_high) as one undo step named "Strum", which undoes to
    // the bytes before and redoes. Strummed, the notes no longer share a start: Strum again
    // finds no chord, counts every note left, and Apply makes no undo step.
    #[test]
    fn the_strum_window_previews_then_applies_the_generators_document_as_one_step() {
        use crate::ui::hint::NoteRow;
        use crate::ui::piano_roll::note_row_message;
        use dawsome_engine::notes::Strum;
        let (mut app, _player) = app_on(&Path::new(FIXTURES).join("p46_strum_shot.json"));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        let case = p46_of("strums", "shot_low_to_high");
        let before = document(&app);
        assert_eq!(before, case["before"].as_str().expect("before"));
        let steps = app.session.history().undo_len();
        let _ = app.update(note_row_message(NoteRow::Strum, false, false, true).expect("acts"));
        assert_eq!(app.helper, Some(HelperForm::Strum(Strum::default())));
        assert_eq!(strum_words(&app).as_deref(), Some("2 chords"));
        let (shown, faint) = app.piano_roll().drawn();
        assert_eq!(faint.len(), 7, "every chord note faint where it is");
        let after: serde_json::Value =
            serde_json::from_str(case["after"].as_str().expect("after")).expect("parses");
        let mut placed: Vec<(i64, i64, u8)> = after["patterns"][0]["notes"]
            .as_array()
            .expect("notes")
            .iter()
            .map(|note| {
                let key = note
                    .get("key")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(60);
                (
                    note["tick"].as_i64().expect("tick"),
                    note["length"].as_i64().expect("length"),
                    u8::try_from(key).expect("a key"),
                )
            })
            .collect();
        placed.sort_by_key(|&(start, _, key)| (start, key));
        assert_eq!(shown, placed);
        assert_eq!(document(&app), before, "a preview writes nothing");
        let project = app.session.project();
        let ms = crate::ui::roll::delay_ms(4, project.tempo, project.ppq);
        assert_eq!(
            crate::ui::dialog::delay_words(4, ms),
            "4 ticks \u{b7} 21 ms"
        );
        send_strum(&mut app, StrumMessage::Apply);
        assert_eq!(app.helper, None);
        assert_eq!(document(&app), case["after"].as_str().expect("after"));
        assert_eq!(app.session.history().undo_len(), steps + 1);
        assert_eq!(app.session.history().undo_name(), Some("Strum"));
        let after = document(&app);
        undo_redo_round_trip(&mut app, &before);
        assert_eq!(document(&app), after);
        send_strum(&mut app, StrumMessage::Open);
        assert_eq!(
            strum_words(&app).as_deref(),
            Some("No chords: 2 or more notes starting together make one \u{b7} 7 notes left where they were")
        );
        send_strum(&mut app, StrumMessage::Apply);
        assert_eq!(
            app.session.history().undo_len(),
            steps + 1,
            "no step: nothing moved"
        );
        assert_eq!(document(&app), after);
    }

    // The window's controls: each direction, the delay and the curve held to their ranges,
    // Reset (the curve to 0), Keep ends; Close leaves the document; the choice is kept for the
    // next opening once applied.
    #[test]
    fn the_strum_windows_controls_hold_their_ranges_and_the_choice_is_kept() {
        use dawsome_engine::notes::StrumDirection;
        let (mut app, _player) = app_on(&Path::new(FIXTURES).join("p46_strum_shot.json"));
        let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
        let before = document(&app);
        send_strum(&mut app, StrumMessage::Open);
        send_strum(&mut app, StrumMessage::Direction(StrumDirection::Alternate));
        send_strum(&mut app, StrumMessage::Delay(0));
        send_strum(&mut app, StrumMessage::Curve(-128));
        send_strum(&mut app, StrumMessage::KeepEnds(false));
        let Some(HelperForm::Strum(form)) = app.helper else {
            panic!("open");
        };
        assert_eq!(
            (form.direction, form.delay, form.curve, form.keep_ends),
            (StrumDirection::Alternate, 1, -100, false)
        );
        send_strum(&mut app, StrumMessage::Delay(200));
        send_strum(&mut app, StrumMessage::Curve(0));
        let Some(HelperForm::Strum(form)) = app.helper else {
            panic!("open");
        };
        assert_eq!((form.delay, form.curve), (48, 0));
        send_strum(&mut app, StrumMessage::Close);
        assert_eq!((app.helper, document(&app)), (None, before.clone()));
        send_strum(&mut app, StrumMessage::Open);
        assert_eq!(
            app.helper,
            Some(HelperForm::Strum(Default::default())),
            "kept once applied only"
        );
        send_strum(&mut app, StrumMessage::Direction(StrumDirection::HighToLow));
        send_strum(&mut app, StrumMessage::Apply);
        assert_ne!(document(&app), before);
        send_strum(&mut app, StrumMessage::Open);
        let Some(HelperForm::Strum(form)) = app.helper else {
            panic!("open");
        };
        assert_eq!(form.direction, StrumDirection::HighToLow);
    }

    // The scale step rows on p46_chord_shot (C major, nothing selected): Up writes the
    // generator's shot_up document as one undo step named "Scale step up", Down's shot_down as
    // "Scale step down", each undone to the bytes before. A note at 127 refuses Up: nothing
    // moves, no undo step, the notice says why. With no Scale on the roll and no key the rows do
    // nothing (they are dim in the menu).
    #[test]
    fn the_scale_step_rows_move_the_notes_one_step_of_the_key() {
        use dawsome_engine::edit::Edit;
        let (mut app, _player) = chord_shot();
        let before = document(&app);
        let steps = app.session.history().undo_len();
        for (up, name, undo) in [
            (true, "shot_up", "Scale step up"),
            (false, "shot_down", "Scale step down"),
        ] {
            let case = p46_of("scale_steps", name);
            assert_eq!(before, case["before"].as_str().expect("before"));
            let _ = app.update(Message::NoteEdit(NoteEdit::ScaleStep(up)));
            assert_eq!(
                document(&app),
                case["after"].as_str().expect("after"),
                "{name}"
            );
            assert_eq!(app.session.history().undo_len(), steps + 1);
            assert_eq!(app.session.history().undo_name(), Some(undo));
            let _ = app.update(Message::Undo);
            assert_eq!(document(&app), before, "{name} undone");
        }
        app.commit(Edit::ReplaceNotes {
            pattern: PatternId(1),
            remove: vec![],
            add: vec![cn(96, 24, 127, 0.75)],
        });
        let top = document(&app);
        let steps = app.session.history().undo_len();
        let _ = app.update(Message::NoteEdit(NoteEdit::ScaleStep(true)));
        assert_eq!(document(&app), top, "nothing moves");
        assert_eq!(app.session.history().undo_len(), steps);
        assert_eq!(
            app.notice.as_deref(),
            Some("No note moved: one would go above key 127.")
        );
        let _ = app.update(Message::Undo);
        app.commit(Edit::SetKey { key: None });
        assert!(app.roll.chord_scale(None).is_none());
        let keyless = document(&app);
        let _ = app.update(Message::NoteEdit(NoteEdit::ScaleStep(true)));
        assert_eq!(document(&app), keyless);
    }

    // The swing changed under the open Strum window (an Undo) is the swing Apply strums at, not
    // the one its preview was worked out at (0.1.9: the preview's key lacked the swing).
    #[test]
    fn strum_applies_at_the_swing_now_after_a_change_under_the_window() {
        use dawsome_engine::edit::Edit;
        use dawsome_engine::notes::{self, Strum};
        let chord = vec![
            cn(24, 96, 60, 0.75),
            cn(24, 96, 64, 0.75),
            cn(24, 96, 67, 0.75),
        ];
        let (mut app, mut player) = shot_with(chord.clone(), 1);
        app.commit(Edit::SetPatternSwing {
            pattern: PatternId(1),
            swing_tenths: 750,
        });
        send_strum(&mut app, StrumMessage::Open);
        let _ = strum_words(&app);
        run(&mut app, &mut player, 2);
        let _ = app.update(Message::Undo);
        run(&mut app, &mut player, 2);
        let swing = app.session.project().patterns[&PatternId(1)].swing_tenths;
        assert_eq!(swing, 500, "the swing undone under the window");
        let fresh = notes::strum(
            &chord,
            &chord,
            ChannelId(1),
            Strum::default(),
            96,
            swing,
            Ticks(384),
        )
        .expect("ok");
        let mut want: Vec<(i64, i64, u8)> = chord
            .iter()
            .filter(|n| !fresh.remove.contains(n))
            .chain(&fresh.add)
            .map(|n| (n.start.0, n.length.0, n.key))
            .collect();
        want.sort_unstable();
        send_strum(&mut app, StrumMessage::Apply);
        assert_eq!(short(&app), want, "Strum applied at a stale swing");
        assert_eq!(want, [(24, 96, 60), (28, 92, 64), (32, 88, 67)]);
    }

    // The preview's key holds the PPQ too, which makes the pattern's end and Arpeggiate's steps:
    // no edit changes it under an open window (only File > New or Open, which close it), so the
    // roll is asked directly with the same notes at 96 and then 192 PPQ. The second preview and
    // its Apply are worked out at 192, not kept from 96.
    #[test]
    fn a_helper_preview_follows_the_ppq() {
        use dawsome_engine::notes::{self, Arpeggio};
        let (mut app, _player) = shot_with(vec![cn(0, 96, 60, 0.75), cn(0, 96, 64, 0.75)], 1);
        send_arpeggiate(&mut app, ArpMessage::Open);
        let arp = Arpeggio::default();
        let mut project = app.session.project().clone();
        let at_96 = Target::of(&project, app.pattern, app.selected_channel).expect("target");
        let first = app.roll.arpeggio_preview(&at_96, arp).expect("previews");
        assert_eq!(first.change.add.len(), 4, "1/16 steps of 24 over 96 ticks");
        project.ppq = 192;
        let at_192 = Target::of(&project, app.pattern, app.selected_channel).expect("target");
        let second = app.roll.arpeggio_preview(&at_192, arp).expect("previews");
        let chord = [cn(0, 96, 60, 0.75), cn(0, 96, 64, 0.75)];
        let fresh =
            notes::arpeggiate(&chord, &chord, ChannelId(1), arp, 192, at_192.end()).expect("ok");
        assert_eq!(second.change.add, fresh.add);
        assert_eq!(second.change.add.len(), 2, "1/16 steps of 48 over 96 ticks");
        let commit = app.roll.arpeggio_commit(&at_192, arp).expect("applies");
        let dawsome_engine::edit::Edit::ReplaceNotes { add, .. } = commit.edit else {
            panic!("one ReplaceNotes");
        };
        assert_eq!(add, fresh.add);
    }

    // 0.1.9's ruling for Chord: a selected root past the end whose
    // chord notes would land on hidden notes not selected is left as it is, the line saying why,
    // and Apply makes no change. Before, the chord notes were dropped and the root taken out.
    #[test]
    fn a_chord_that_would_land_on_a_hidden_note_leaves_its_root() {
        let notes = vec![
            cn(384, 48, 60, 0.9),
            cn(384, 24, 64, 0.3),
            cn(384, 24, 67, 0.3),
            cn(384, 24, 72, 0.3),
        ];
        let (mut app, _player) = shot_with(notes, 1);
        app.roll.selection = [(ChannelId(1), Ticks(384), 60u8)].into_iter().collect();
        let before = document(&app);
        let steps = app.session.history().undo_len();
        send_chord(&mut app, ChordMessage::Open);
        send_chord(&mut app, ChordMessage::InKey(false));
        send_chord(
            &mut app,
            ChordMessage::Shape(dawsome_engine::notes::Shape::Major),
        );
        send_chord(&mut app, ChordMessage::Inversion(1));
        assert_eq!(
            chord_words(&app).as_deref(),
            Some("1 chord left as it is: it would land on a note past the pattern's end.")
        );
        send_chord(&mut app, ChordMessage::Apply);
        assert_eq!(document(&app), before, "the root is kept");
        assert_eq!(app.session.history().undo_len(), steps);
        let line = crate::ui::roll::ChordLine {
            chords: 2,
            left: 1,
            blocked: 2,
            refused: None,
        };
        assert!(line.warns());
        assert_eq!(
            line.to_string(),
            "2 chords. 1 note outside the key left as it is. 2 chords left as they are: each \
             would land on a note past the pattern's end."
        );
    }

    // What Strum's line and the scale step's notice say of the notes not moved, from the
    // generator's cases: two chords' 64s merged at the end's last tick (merged 1); a move onto
    // a hidden note kept where it was (left 1); the scale step's A♯ and B meeting on C (merged
    // 1) and its note past the end meeting a hidden one (left 1, nothing moved). Each part only
    // when not 0; the line cut with an ellipsis to the delay's row when long.
    #[test]
    fn strum_and_the_scale_step_say_the_notes_left_and_merged() {
        use crate::ui::roll::{left_and_merged, StrumLine};
        let merge = p46_of("strums", "two_chords_merge_at_the_end");
        assert_eq!(
            (merge["merged"].as_u64(), merge["left"].as_u64()),
            (Some(1), Some(0))
        );
        let (mut app, _player) = shot_with(
            vec![
                cn(360, 24, 60, 0.75),
                cn(360, 24, 64, 0.75),
                cn(370, 14, 62, 0.75),
                cn(370, 14, 64, 0.75),
            ],
            1,
        );
        send_strum(&mut app, StrumMessage::Open);
        send_strum(&mut app, StrumMessage::Delay(48));
        send_strum(&mut app, StrumMessage::KeepEnds(false));
        assert_eq!(
            strum_words(&app).as_deref(),
            Some("2 chords \u{b7} 1 merged onto another")
        );
        let onto = p46_of("strums", "moved_onto_hidden_stays");
        assert_eq!(
            (onto["merged"].as_u64(), onto["left"].as_u64()),
            (Some(0), Some(1))
        );
        let chord = [
            cn(400, 96, 62, 0.75),
            cn(400, 96, 65, 0.75),
            cn(400, 96, 69, 0.75),
        ];
        let mut notes = chord.to_vec();
        notes.push(cn(410, 10, 65, 1.0));
        let (mut app, _player) = shot_with(notes, 1);
        app.roll.selection = chord.iter().map(|n| (n.channel, n.start, n.key)).collect();
        send_strum(&mut app, StrumMessage::Open);
        send_strum(&mut app, StrumMessage::Delay(10));
        send_strum(&mut app, StrumMessage::KeepEnds(false));
        assert_eq!(
            strum_words(&app).as_deref(),
            Some("1 chord \u{b7} 1 note left where it was")
        );
        // The scale step: A♯ and B up to C in C major, one stays, the notice says so.
        let meet = p46_of("scale_steps", "a_sharp_up_meets_b");
        assert_eq!(meet["merged"].as_u64(), Some(1));
        let (mut app, _player) = shot_with(vec![cn(0, 96, 70, 0.75), cn(0, 96, 71, 0.75)], 1);
        let _ = app.update(Message::NoteEdit(NoteEdit::ScaleStep(true)));
        assert_eq!(app.session.history().undo_name(), Some("Scale step up"));
        assert_eq!(
            app.notice.as_deref(),
            Some("Scale step up: 1 merged onto another")
        );
        let hidden = p46_of("scale_steps", "selected_past_the_end_meets_a_hidden_note");
        assert_eq!(
            (hidden["left"].as_u64(), hidden["after"].is_null()),
            (Some(1), true)
        );
        let (mut app, _player) = shot_with(vec![cn(400, 96, 60, 0.75), cn(400, 10, 62, 1.0)], 1);
        app.roll.selection = [(ChannelId(1), Ticks(400), 60u8)].into_iter().collect();
        let steps = app.session.history().undo_len();
        let _ = app.update(Message::NoteEdit(NoteEdit::ScaleStep(true)));
        assert_eq!(app.session.history().undo_len(), steps, "nothing moved");
        assert_eq!(
            app.notice.as_deref(),
            Some("Scale step up: 1 note left where it was")
        );
        assert_eq!(left_and_merged(0, 0), None);
        assert_eq!(
            left_and_merged(2, 3).as_deref(),
            Some("2 notes left where they were \u{b7} 3 merged onto others")
        );
        let long = StrumLine {
            chords: 20_000,
            left: 19_999,
            merged: 19_999,
            refused: None,
        };
        let cut = crate::ui::dialog::strum_line_words(long);
        assert!(
            cut.ends_with('\u{2026}') && cut.starts_with("20000 chords"),
            "{cut}"
        );
        let short_line = StrumLine {
            chords: 2,
            left: 0,
            merged: 1,
            refused: None,
        };
        assert_eq!(
            crate::ui::dialog::strum_line_words(short_line),
            "2 chords \u{b7} 1 merged onto another"
        );
    }

    // Through the app: a 1-bar pattern, a chord at 288 held to 480 and
    // a hidden note at 384 on a step's tick and key; nothing selected; Arpeggiate at its
    // defaults: the run stops at the end and the hidden note stays (it was replaced).
    #[test]
    fn arpeggiate_leaves_a_hidden_note_on_a_steps_tick_and_key() {
        let hidden = cn(384, 24, 60, 0.3);
        let (mut app, _player) = shot_with(
            vec![
                cn(288, 192, 60, 0.75),
                cn(288, 192, 64, 0.75),
                hidden.clone(),
            ],
            1,
        );
        send_arpeggiate(&mut app, ArpMessage::Open);
        assert_eq!(arpeggio_words(&app).as_deref(), Some("1 chord"));
        send_arpeggiate(&mut app, ArpMessage::Apply);
        assert_eq!(
            short(&app),
            [
                (288, 12, 60),
                (312, 12, 64),
                (336, 12, 60),
                (360, 12, 64),
                (384, 24, 60)
            ]
        );
        assert!(app.session.project().patterns[&PatternId(1)]
            .notes
            .contains(&hidden));
    }

    // A helper opened on a 2-bar pattern (nothing selected: both
    // chords inside), then the pattern shortened under it (Undo): the chord now past the end is
    // left out of the preview and the line, and Apply leaves it; for Arpeggiate, Chord and Strum.
    #[test]
    fn helpers_recheck_the_end_when_the_pattern_shortens_under_them() {
        use dawsome_engine::edit::Edit;
        let past = |app: &App| -> Vec<(i64, i64, u8)> {
            short(app).into_iter().filter(|n| n.0 >= 384).collect()
        };
        let notes = vec![
            cn(0, 96, 60, 0.75),
            cn(0, 96, 64, 0.75),
            cn(400, 96, 62, 0.75),
            cn(400, 96, 65, 0.75),
        ];
        for open in [
            Message::Arpeggiate(ArpMessage::Open),
            Message::Chord(ChordMessage::Open),
            Message::Strum(StrumMessage::Open),
        ] {
            let (mut app, _player) = shot_with(notes.clone(), 1);
            app.commit(Edit::SetPatternBars {
                pattern: PatternId(1),
                bars: 2,
            });
            let _ = app.update(open.clone());
            let _ = app.update(Message::Undo);
            assert_eq!(app.session.project().patterns[&PatternId(1)].length_bars, 1);
            let hidden = past(&app);
            let (line, apply) = match open {
                Message::Arpeggiate(_) => {
                    (arpeggio_words(&app), Message::Arpeggiate(ArpMessage::Apply))
                }
                Message::Chord(_) => (chord_words(&app), Message::Chord(ChordMessage::Apply)),
                _ => (strum_words(&app), Message::Strum(StrumMessage::Apply)),
            };
            assert!(
                line.as_deref()
                    .is_some_and(|line| line.starts_with("1 chord")),
                "{open:?}: {line:?}"
            );
            let unapplied = document(&app);
            let _ = app.update(apply);
            assert_eq!(past(&app), hidden, "{open:?}");
            assert_ne!(
                document(&app),
                unapplied,
                "{open:?} acted on the chord inside"
            );
        }
    }

    // The roll closed (F7's message, or the make-room rule) under an
    // open helper window puts it away unapplied, with what it held: no window is left whose
    // Apply would do nothing; nothing is written.
    #[test]
    fn closing_the_roll_puts_the_helper_windows_away() {
        for open in [
            Message::Chord(ChordMessage::Open),
            Message::Arpeggiate(ArpMessage::Open),
            Message::Strum(StrumMessage::Open),
            Message::Quantize(QuantizeMessage::Open),
        ] {
            let (mut app, _player) = chord_shot();
            let before = document(&app);
            let _ = app.update(open.clone());
            assert!(
                app.helper.is_some() || app.quantize_form.is_some(),
                "{open:?}"
            );
            let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
            assert!(!app.panels.piano_roll);
            assert!(
                app.helper.is_none() && app.quantize_form.is_none(),
                "{open:?} left open"
            );
            assert_eq!(document(&app), before, "{open:?}");
            let _ = app.update(Message::TogglePanel(Panel::PianoRoll));
            assert_eq!(
                app.piano_roll().drawn().1,
                Vec::new(),
                "nothing faint: {open:?}"
            );
        }
    }

    // The delay's milliseconds, by hand: 60,000 ms a minute over (BPM · PPQ) ticks, rounded
    // half up. 120 BPM: a tick 5.21 ms, 4 ticks 20.83 (21), 48 ticks 250; 174.5 BPM: 4 ticks
    // 14.33 (14); 60 BPM: 1 tick 10.42 (10).
    #[test]
    fn the_strum_delay_reads_in_milliseconds_at_the_tempo() {
        use crate::ui::roll::delay_ms;
        use dawsome_engine::time::MilliBpm;
        assert_eq!(delay_ms(1, MilliBpm(120_000), 96), 5);
        assert_eq!(delay_ms(4, MilliBpm(120_000), 96), 21);
        assert_eq!(delay_ms(48, MilliBpm(120_000), 96), 250);
        assert_eq!(delay_ms(4, MilliBpm(174_500), 96), 14);
        assert_eq!(delay_ms(1, MilliBpm(60_000), 96), 10);
        assert_eq!(crate::ui::dialog::delay_words(1, 5), "1 tick \u{b7} 5 ms");
    }
}
