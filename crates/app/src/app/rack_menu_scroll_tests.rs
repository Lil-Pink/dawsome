//! The rack's rows keep their scroll up and down while a menu opens over them. Why its own
//! file: the menus open in a layer of the rows' stack, and how that stack is sized decides how
//! far the rows may stay scrolled.

use std::path::Path;

use iced::advanced::renderer::Headless;
use iced::advanced::widget::operation::{self, scrollable::AbsoluteOffset};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{layout, Layout};
use iced::widget::Id;
use iced::{Element, Pixels, Rectangle, Size, Vector};

use super::layout_dump::ready;
use super::tests::app_on;
use super::{App, Knob, MediaMessage, Message};
use crate::ui::fonts;

/// p5_saturated's sixteen channels: 16 rows of 36 px, far taller than the panel below.
const SIXTEEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/p5_saturated.json"
);

/// The panel the rack is laid out in: 200 px tall, so its rows scroll.
const PANEL: Size = Size::new(1000.0, 200.0);

/// Each scrollable met, outermost first: its bounds, its content's and how far it is scrolled
/// (down: a positive `y`);
/// each one scrolled to `to` first when set.
struct Scrolls {
    to: Option<f32>,
    seen: Vec<(Rectangle, Rectangle, Vector)>,
}

impl Operation for Scrolls {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if let Some(y) = self.to {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(y),
            });
        }
        self.seen.push((bounds, content_bounds, translation));
    }
}

/// The rack's view as the panel keeps it between frames: its tree diffed to the view `app`
/// shows now, laid out at [`PANEL`], then operated on: the rows' scrollable (the outermost) as
/// it is then, scrolled to `to` first when set.
fn rows_scroll(
    app: &App,
    tree: &mut Tree,
    renderer: &iced::Renderer,
    to: Option<f32>,
) -> (Rectangle, Vector) {
    let mut view: Element<'_, Message> = app.rack_view();
    tree.diff(view.as_widget());
    let node = view
        .as_widget_mut()
        .layout(tree, renderer, &layout::Limits::new(Size::ZERO, PANEL));
    let mut scrolls = Scrolls {
        to,
        seen: Vec::new(),
    };
    view.as_widget_mut()
        .operate(tree, Layout::new(&node), renderer, &mut scrolls);
    let (_, content, translation) = *scrolls.seen.first().expect("the rows' scrollable");
    (content, translation)
}

fn renderer() -> iced::Renderer {
    fonts::load();
    ready(<iced::Renderer as Headless>::new(
        fonts::UI,
        Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("the CPU renderer")
}

// Scrolled to the foot of sixteen rows, a right press on the last row's name (the message the
// name sends) opens its menu and the rows stay where they were, the row pressed in view; so do
// they for the knob's menu (the automation menu, opened the same way). Before, the open menu's
// place was the rows' stack's first layer, which iced sizes the stack by: a place that takes no
// room made the rows' content as tall as the panel, and the rows jumped back to the first.
#[test]
fn the_racks_rows_keep_their_scroll_when_a_menu_opens_over_them() {
    let renderer = renderer();
    let (mut app, _player) = app_on(Path::new(SIXTEEN));
    let rows = app.rack_rows();
    let (row, last) = rows.channels().last().expect("channels");
    assert_eq!(row, 15, "sixteen rows");
    let name = crate::ui::layout::name_button_rect(row);
    let mut tree = Tree::new(app.rack_view().as_widget());
    let _ = rows_scroll(&app, &mut tree, &renderer, None);
    let _ = rows_scroll(&app, &mut tree, &renderer, Some(f32::MAX));
    let (content, scrolled) = rows_scroll(&app, &mut tree, &renderer, None);
    assert!(content.height > 2.0 * PANEL.height, "{content:?}");
    assert!(
        scrolled.y > PANEL.height,
        "scrolled to the foot: {scrolled:?}"
    );
    let shown =
        |translation: Vector| (name.y - translation.y, name.y + name.height - translation.y);
    let (top, foot) = shown(scrolled);
    assert!(
        top >= 0.0 && foot <= PANEL.height,
        "the last row in view: {top}..{foot}"
    );

    let _ = app.update(Message::Media(MediaMessage::SamplerMenu {
        channel: last,
        at: name.center(),
    }));
    assert!(app.sampler_menu_view().is_some(), "the menu shows");
    let (open_content, open) = rows_scroll(&app, &mut tree, &renderer, None);
    assert_eq!(
        open_content.height, content.height,
        "the rows' content keeps its height"
    );
    assert_eq!(
        open, scrolled,
        "the rows keep their scroll with the channel menu open"
    );

    app.sampler_menu = None;
    let (_, closed) = rows_scroll(&app, &mut tree, &renderer, None);
    assert_eq!(closed, scrolled, "and once it closes");

    let _ = app.update(Message::KnobMenu {
        channel: last,
        knob: Knob::Volume,
        at: name.center(),
    });
    let (_, knob) = rows_scroll(&app, &mut tree, &renderer, None);
    assert_eq!(
        knob, scrolled,
        "the rows keep their scroll with the knob's menu open"
    );
}
