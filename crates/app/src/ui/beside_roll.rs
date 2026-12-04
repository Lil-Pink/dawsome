//! A helper window (Quantize, Chord, Arpeggiate) over the piano roll, in the window that holds
//! the roll (the main one, or the roll's own when it is popped out). It stands at the roll's
//! right, its top under the roll's strip, so the notes it previews at the pattern's start stay in
//! view; a roll too small to hold it there has it centred in the window, as every dialog is.
//! Why an overlay and not a layer of the app's stack: only the roll's own layout knows where the
//! roll lies, and a popped-out roll is in another window. While it is open it takes every press
//! in its window, as the centred dialog did (`opaque`): nothing under it can be clicked or
//! scrolled; the keys still reach the app (Esc closes it).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

use crate::app::Message;
use crate::ui::piano_layout::STRIP_HEIGHT;

/// The room a helper window keeps from the roll's right edge and from the strip above it.
pub const MARGIN: f32 = 8.0;

/// Where a helper window `size` big goes over a roll whose bounds are `roll` (window
/// coordinates) in a window `window` big: its right edge [`MARGIN`] in from the roll's, its top
/// [`MARGIN`] under the roll's strip, when it fits there (inside the roll, `MARGIN` clear of its
/// left and foot, and inside the window); else centred in the window.
pub fn place(roll: Rectangle, size: Size, window: Size) -> Point {
    let x = roll.x + roll.width - size.width - MARGIN;
    let y = roll.y + STRIP_HEIGHT + MARGIN;
    let foot = (roll.y + roll.height).min(window.height) - MARGIN;
    let fits = x >= roll.x + MARGIN
        && x >= 0.0
        && y >= 0.0
        && x + size.width <= window.width
        && y + size.height <= foot;
    if fits {
        Point::new(x, y)
    } else {
        Point::new(
            ((window.width - size.width) / 2.0).max(0.0),
            ((window.height - size.height) / 2.0).max(0.0),
        )
    }
}

/// `window` (a dialog's box) over the roll this fills, as the module says.
pub fn view(window: Element<'_, Message>) -> Element<'_, Message> {
    Element::new(BesideRoll { window })
}

/// The roll's place in the view: its whole area, drawing nothing, its window an overlay.
struct BesideRoll<'a> {
    window: Element<'a, Message>,
}

impl Widget<Message, Theme, Renderer> for BesideRoll<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.window)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.window));
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let tree = tree.children.first_mut()?;
        Some(overlay::Element::new(Box::new(Over {
            window: &mut self.window,
            tree,
            roll: layout.bounds() + translation,
        })))
    }
}

/// The window on the top layer: the whole window its node, the helper window its one child.
struct Over<'a, 'b> {
    window: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    roll: Rectangle,
}

impl overlay::Overlay<Message, Theme, Renderer> for Over<'_, '_> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        let node = self
            .window
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let at = place(self.roll, node.size(), bounds);
        layout::Node::with_children(bounds, vec![node.move_to(at)])
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        if let Some(child) = layout.children().next() {
            self.window.as_widget().draw(
                self.tree,
                renderer,
                theme,
                style,
                child,
                cursor,
                &layout.bounds(),
            );
        }
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        if let Some(child) = layout.children().next() {
            self.window
                .as_widget_mut()
                .operate(self.tree, child, renderer, operation);
        }
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        if let Some(child) = layout.children().next() {
            self.window.as_widget_mut().update(
                self.tree,
                event,
                child,
                cursor,
                renderer,
                clipboard,
                shell,
                &layout.bounds(),
            );
        }
    }

    /// Never none anywhere in the window, so what lies under it takes no cursor: the window is
    /// modal, as the centred dialog was.
    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let over = layout.children().next().map(|child| {
            self.window.as_widget().mouse_interaction(
                self.tree,
                child,
                cursor,
                &layout.bounds(),
                renderer,
            )
        });
        over.unwrap_or_default().max(mouse::Interaction::Idle)
    }

    /// The helper window's own overlays: its lists' menus.
    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, Renderer>> {
        let bounds = layout.bounds();
        let child = layout.children().next()?;
        self.window
            .as_widget_mut()
            .overlay(self.tree, child, renderer, &bounds, Vector::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // By hand: a roll at (0, 300) 1000 x 260 in a 1000 x 560 window holds a 460 x 200 window
    // at its right under its strip: x 1000 - 460 - 8 = 532, y 300 + 28 + 8 = 336 (foot 536 <=
    // 552). A 460 x 220 one would end at 556, past the roll's foot less the margin (552): centred,
    // (270, 170). A roll 470 wide (532 < 8 + its left) centres it too; so does a roll whose top
    // has scrolled above the window.
    #[test]
    fn a_helper_window_stands_at_the_rolls_right_under_its_strip_or_centred() {
        let window = Size::new(1000.0, 560.0);
        let roll = Rectangle::new(Point::new(0.0, 300.0), Size::new(1000.0, 260.0));
        assert_eq!(
            place(roll, Size::new(460.0, 200.0), window),
            Point::new(532.0, 336.0)
        );
        assert_eq!(
            place(roll, Size::new(460.0, 220.0), window),
            Point::new(270.0, 170.0)
        );
        let narrow = Rectangle::new(Point::new(0.0, 0.0), Size::new(470.0, 560.0));
        assert_eq!(
            place(narrow, Size::new(460.0, 200.0), window),
            Point::new(270.0, 180.0)
        );
        let scrolled = Rectangle::new(Point::new(0.0, -40.0), Size::new(1000.0, 600.0));
        assert_eq!(
            place(scrolled, Size::new(460.0, 100.0), window),
            Point::new(270.0, 230.0)
        );
    }
}
