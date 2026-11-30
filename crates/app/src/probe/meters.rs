//! The Meters window's screenshot probes, as scripts/ui-check.sh shoots it alone (`--panels
//! meters --screenshot-window meters`) at its first size with no audio device (`--null-output`,
//! a thread calling the player in real time): stopped, nothing is measured, so every part shows
//! at rest and the spectrum's curves lie along its floor; with `--play`, F1's kicks lift the
//! spectrum's curve. Positions come from the window's layout (`ui/meters_layout.rs`), colors
//! from [`crate::ui::style`] and the accent.

use iced::{Point, Rectangle};

use super::near;
use super::tests::{read_ui_shot, rgb8};
use crate::ui::meters_layout::{
    canvas_size, frequency_x, level_y, Layout, Readout, READOUT_INSET, WINDOW_SIZE,
};
use crate::ui::{palette, style};

/// How far a filled box may be off its color.
const FACE: u8 = 3;

// The spectrum's panel and both peak meters on the meters' ground (nothing measured: no bar,
// no hold mark), both clip marks unlit, each readout's glass with its words and its "—" on it
// (pixels off the glass in the left half of each row), and the loudness bar's ground away from
// its ticks.
#[test]
#[ignore = "needs a screenshot of the Meters window: scripts/ui-check.sh takes one and runs this"]
fn mt1_the_meters_window_shows_its_grounds_and_its_readouts() {
    let shot = read_ui_shot();
    assert_eq!(
        (
            shot.width as f32 / shot.scale,
            shot.height as f32 / shot.scale
        ),
        (WINDOW_SIZE.width, WINDOW_SIZE.height),
        "the Meters window at its first size"
    );
    let palette = style::palette();
    let (ground, glass, unlit) = (
        rgb8(palette.meter_ground),
        rgb8(palette.lcd),
        rgb8(palette.led_off),
    );
    let layout = Layout::of(canvas_size(WINDOW_SIZE));
    let loudness = layout.loudness;
    let grounds = [
        ("the spectrum's panel", layout.spectrum.center()),
        ("the left meter", layout.bars[0].center()),
        ("the right meter", layout.bars[1].center()),
        (
            "the left meter's foot",
            Point::new(layout.bars[0].center_x(), 418.0),
        ),
        (
            "the loudness bar",
            Point::new(loudness.x + 20.0, loudness.center_y()),
        ),
    ];
    for (what, at) in grounds {
        let pixel = shot.pixel(at);
        println!("{what} at {at:?}: {pixel:02X?}");
        assert!(near(pixel, ground, FACE), "{what}: the meters' ground");
    }
    for clip in layout.clips {
        assert!(
            near(shot.pixel(clip.center()), unlit, FACE),
            "a clip mark unlit"
        );
    }
    let off_glass = |pixel: [u8; 3]| !near(pixel, glass, 12);
    for (rect, readout) in layout.readouts.into_iter().zip(Readout::ALL) {
        let corner = Point::new(rect.x + rect.width - 3.0, rect.y + 3.0);
        assert!(near(shot.pixel(corner), glass, FACE), "{readout:?}'s glass");
        let words = band(rect, rect.y + READOUT_INSET, rect.y + READOUT_INSET + 14.0);
        let number = band(
            rect,
            rect.y + rect.height - 30.0,
            rect.y + rect.height - 4.0,
        );
        let drawn = |area: Rectangle| {
            shot.count_matching(
                area.x..area.x + area.width / 2.0,
                area.y..area.y + area.height,
                off_glass,
            )
        };
        let (on_words, on_number) = (drawn(words), drawn(number));
        println!("{readout:?}: {on_words} pixels of words, {on_number} of the number");
        assert!(on_words > 20, "{readout:?}'s words are drawn");
        assert!(on_number > 4, "{readout:?}'s \u{2014} is drawn");
    }
    // The spectrum's grid: its 1 kHz line half way down the plot, its −40 dB line between the
    // 2 and 5 kHz lines; and, silence, its curves drawn along the plot's foot, off the ground
    // there across most of the plot's width.
    let plot = layout.plot;
    let line = rgb8(palette.grid_beat);
    let lines = [
        (
            "the 1 kHz line",
            Point::new(frequency_x(1000.0, plot).round(), plot.center_y()),
        ),
        (
            "the \u{2212}40 dB line",
            Point::new(frequency_x(3000.0, plot), level_y(-40.0, plot).round()),
        ),
    ];
    for (what, at) in lines {
        let pixel = shot.pixel(at);
        println!("{what} at {at:?}: {pixel:02X?}");
        assert!(near(pixel, line, FACE), "{what}");
    }
    let foot = plot.y + plot.height;
    let drawn = shot.count_matching(
        plot.x..plot.x + plot.width,
        foot - 2.0..foot + 2.0,
        |pixel| !near(pixel, ground, 12),
    );
    println!("the curves along the foot: {drawn} pixels");
    assert!(
        drawn as f32 > 0.8 * plot.width,
        "silence: the curves at the floor"
    );
}

// F1 playing (`--play`; `--null-output` calls the player in real time and the spectrum is fed
// as from a device): the shown curve, in the accent, rises over the floor, and so does its hold
// line, a 1 px grey (the disabled text's, blended with the ground at its edges): pixels grey and
// off the ground that are not the grid's. Counted right of the level lines' words, whose edges
// blend through the same greys, and over the floor's band, where both curves lie in silence.
#[test]
#[ignore = "needs a screenshot of the Meters window while F1 plays: scripts/ui-check.sh takes one"]
fn mt2_the_spectrum_rises_while_f1_plays() {
    let shot = read_ui_shot();
    let plot = Layout::of(canvas_size(WINDOW_SIZE)).plot;
    let palette = style::palette();
    let (accent, ground, grid) = (
        rgb8(palette::accent()),
        rgb8(palette.meter_ground),
        rgb8(palette.grid_beat),
    );
    let over_the_floor = |matches: &dyn Fn([u8; 3]) -> bool| {
        shot.count_matching(
            plot.x + 60.0..plot.x + plot.width,
            plot.y..plot.y + plot.height - 6.0,
            matches,
        )
    };
    let curve = over_the_floor(&|pixel| near(pixel, accent, 60));
    let hold = over_the_floor(&|pixel| {
        let spread = pixel.iter().max().unwrap_or(&0) - pixel.iter().min().unwrap_or(&0);
        let lit = pixel
            .iter()
            .zip(ground)
            .all(|(&value, under)| value >= under.saturating_add(20));
        spread <= 20 && lit && !near(pixel, grid, 4)
    });
    println!("over the floor: {curve} pixels of the curve, {hold} of the hold");
    assert!(curve > 100, "the curve rises while F1 plays");
    assert!(hold > 50, "its hold line too");
}

/// The part of `rect` from `top` to `bottom`, inside its inset at the sides.
fn band(rect: Rectangle, top: f32, bottom: f32) -> Rectangle {
    Rectangle {
        x: rect.x + READOUT_INSET,
        y: top,
        width: rect.width - 2.0 * READOUT_INSET,
        height: bottom - top,
    }
}
