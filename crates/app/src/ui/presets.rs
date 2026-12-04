//! The parameter window's Presets page: one plugin's presets as a list under a filter box, a
//! category's title (styled as the parameter groups' are) over its presets, each row the
//! preset's name and its maker dimmed at the right, the one loaded last marked in the accent; a
//! footer with the list's count (or the last word about a load), Rescan and Close. A click on a
//! row loads it, one undo step; Up and Down load the next and the one before (the app's keys).
//! The list builds only the items near the view, as the parameter list does, so Surge XT's 637
//! scroll as lightly as 12. What the page shows is made in `app/presets.rs`
//! ([`crate::app::App::preset_view`]), which `--dump-presets` writes out too.

use dawsome_engine::project::ProcessorOwner;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{
    button, column, container, keyed_column, row, scrollable, space, text, text_input,
};
use iced::{Center, Element, Fill, Padding, Size};

use crate::app::presets::PluginPresetMessage;
use crate::app::Message;
use crate::ui::fonts::size;
use crate::ui::instrument_window::{HINT_HEIGHT, PADDING};
use crate::ui::param_window::{group_title, ParamMessage, HEADING_HEIGHT, ROW_HEIGHT, SCROLLER};
use crate::ui::style;
use crate::ui::text_fit;

/// The id the filter box goes by, so it can take the keys when the page opens.
pub const FILTER_INPUT: &str = "preset-filter";
/// The id the list's scrollable goes by.
pub const LIST: &str = "preset-list";
/// The filter box's band.
pub const FILTER_HEIGHT: f32 = 36.0;
/// The footer's band: its line, Rescan and Close.
pub const FOOTER_HEIGHT: f32 = 34.0;
/// The mark's bar at a row's left, and the room it keeps on every row.
const MARK_WIDTH: f32 = 3.0;
/// Inside a row, either side.
const ROW_PADDING: f32 = 6.0;
/// Between a row's parts.
const ROW_GAP: f32 = 8.0;
/// The room the footer's buttons take beside its line.
const FOOTER_BUTTONS: f32 = 150.0;

/// What the page shows of `owner`'s presets.
pub struct PresetView<'a> {
    pub owner: ProcessorOwner,
    pub list: PresetList<'a>,
    /// The index's footer ("12 presets", files not read, why a list stopped); empty while
    /// there is no list.
    pub footer: String,
    /// The last word about a load of this plugin's (refused, not loaded, a problem), which
    /// the footer says in place of the count.
    pub note: Option<String>,
    pub filter: &'a str,
    /// How far the list is scrolled up, in pixels, as it last said.
    pub scroll: f32,
}

/// The page's list, or what it says in place of one.
pub enum PresetList<'a> {
    /// "Finding presets… 250 found", "No presets for …", "No preset matches …", a format not
    /// listed.
    Said(String),
    Lines(Vec<PresetLine<'a>>),
}

/// An item of the list, one [`ROW_HEIGHT`] tall.
pub enum PresetLine<'a> {
    /// A category's title: its folders a " › " apart.
    Heading(String),
    /// A preset: `row` is its place in the plugin's whole list, which a load names.
    Row {
        row: usize,
        name: &'a str,
        maker: &'a str,
        marked: bool,
    },
}

/// The page under the window's heading, in a window `size` big: the filter box, the list (or
/// what it says), the footer.
pub fn body<'a>(view: PresetView<'a>, size: Size) -> Element<'a, Message> {
    let PresetView {
        owner,
        list,
        footer,
        note,
        filter,
        scroll,
    } = view;
    let filter = text_input("Filter presets", filter)
        .id(FILTER_INPUT)
        .on_input(|words| Message::Params(ParamMessage::Filter(words)))
        .size(size::BODY)
        .padding([4, 8])
        .style(style::search_box);
    let filter = container(filter)
        .padding([0.0, PADDING])
        .width(Fill)
        .height(FILTER_HEIGHT)
        .align_y(Center);
    let listed: Element<'a, Message> = match list {
        PresetList::Said(words) => container(
            text(words)
                .size(size::LABEL)
                .color(style::palette().text_secondary),
        )
        .padding([6.0, PADDING])
        .width(Fill)
        .height(Fill)
        .into(),
        PresetList::Lines(lines) => scrollable(rows(owner, lines, scroll, size))
            .id(LIST)
            .on_scroll(|viewport| {
                Message::Params(ParamMessage::PresetsScrolled(viewport.absolute_offset().y))
            })
            .direction(Direction::Vertical(
                Scrollbar::new().width(SCROLLER).scroller_width(SCROLLER),
            ))
            .width(Fill)
            .height(Fill)
            .into(),
    };
    column![filter, listed, foot(owner, note, footer, size)].into()
}

/// The list's height in a window `height` tall: what the window's heading, the filter box, the
/// footer and the foot line leave.
pub fn list_height(height: f32) -> f32 {
    (height - HEADING_HEIGHT - FILTER_HEIGHT - FOOTER_HEIGHT - HINT_HEIGHT).max(ROW_HEIGHT)
}

/// The items of `count` built with the list scrolled `scroll` pixels up and `height` tall:
/// from the one at the top to the last whose foot is in view. Why none past the view, as the
/// parameter list builds: the footer's text lies under this list, and a row laid out under it
/// is text over text, though the scrollable hides it; the next row is built as it scrolls in.
pub fn in_view(count: usize, scroll: f32, height: f32) -> std::ops::Range<usize> {
    let scroll = scroll.max(0.0);
    let first = (scroll / ROW_HEIGHT).floor() as usize;
    let end = (((scroll + height.max(0.0)) / ROW_HEIGHT).floor() as usize).min(count);
    first.min(end)..end
}

/// The list's items in view, spacers above and below standing for the rest.
fn rows<'a>(
    owner: ProcessorOwner,
    lines: Vec<PresetLine<'a>>,
    scroll: f32,
    size: Size,
) -> Element<'a, Message> {
    let count = lines.len();
    let range = in_view(count, scroll, list_height(size.height));
    let room = (size.width - 2.0 * PADDING - SCROLLER).max(0.0);
    let built = lines
        .into_iter()
        .enumerate()
        .skip(range.start)
        .take(range.len())
        .map(|(at, line)| (at, line_view(owner, line, room)));
    container(column![
        space().height(range.start as f32 * ROW_HEIGHT),
        keyed_column(built),
        space().height((count - range.end) as f32 * ROW_HEIGHT)
    ])
    .padding(Padding::ZERO.left(PADDING).right(PADDING + SCROLLER))
    .width(Fill)
    .into()
}

/// One item `room` pixels wide: a category's title, or a preset's row, which a press loads.
fn line_view<'a>(owner: ProcessorOwner, line: PresetLine<'a>, room: f32) -> Element<'a, Message> {
    let (row_index, name, maker, marked) = match line {
        PresetLine::Heading(label) => return group_title(&label),
        PresetLine::Row {
            row,
            name,
            maker,
            marked,
        } => (row, name, maker, marked),
    };
    let fitted = |words: &str, width: f32| {
        text_fit::fit_width(words, width.max(0.0), size::LABEL)
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_default()
    };
    // The maker keeps at most a third of the row; the name the rest.
    let inside = room - 2.0 * ROW_PADDING - MARK_WIDTH - 2.0 * ROW_GAP;
    let maker = fitted(maker, inside / 3.0);
    let maker_width = text_fit::text_width(&maker, size::LABEL);
    let name = fitted(name, inside - maker_width);
    let bar = container(space())
        .width(MARK_WIDTH)
        .height(ROW_HEIGHT - 8.0)
        .style(move |_theme| container::Style {
            background: marked.then(|| style::accent().into()),
            ..container::Style::default()
        });
    let name = text(name)
        .size(size::LABEL)
        .color(if marked {
            style::accent()
        } else {
            style::palette().text
        })
        .wrapping(text::Wrapping::None);
    let maker = text(maker)
        .size(size::LABEL)
        .color(style::palette().text_secondary)
        .wrapping(text::Wrapping::None);
    let content = row![bar, name, space().width(Fill), maker]
        .spacing(ROW_GAP)
        .height(ROW_HEIGHT)
        .align_y(Center);
    button(content)
        .width(Fill)
        .height(ROW_HEIGHT)
        .padding([0.0, ROW_PADDING])
        .style(style::menu_item(false))
        .on_press(Message::PluginPreset(PluginPresetMessage::Load {
            owner,
            row: row_index,
        }))
        .into()
}

/// The footer: the last word about a load (else the list's count), Rescan, Close.
fn foot<'a>(
    owner: ProcessorOwner,
    note: Option<String>,
    footer: String,
    size: Size,
) -> Element<'a, Message> {
    let (words, color) = match note {
        Some(note) => (note, style::palette().text),
        None => (footer, style::palette().text_secondary),
    };
    let room = (size.width - 2.0 * PADDING - FOOTER_BUTTONS).max(0.0);
    let words = text_fit::fit_width(&words, room, size::LABEL)
        .map(std::borrow::Cow::into_owned)
        .unwrap_or_default();
    let rescan = button(text("Rescan").size(size::LABEL))
        .padding([2, 8])
        .style(style::tool_button(false))
        .on_press(Message::PluginPreset(PluginPresetMessage::Rescan(owner)));
    let close = button(text("Close").size(size::LABEL))
        .padding([2, 8])
        .style(style::tool_button(false))
        .on_press(Message::Params(ParamMessage::Close));
    container(
        row![
            text(words)
                .size(size::LABEL)
                .color(color)
                .wrapping(text::Wrapping::None),
            space().width(Fill),
            rescan,
            close
        ]
        .spacing(4)
        .align_y(Center),
    )
    .padding([0.0, PADDING])
    .width(Fill)
    .height(FOOTER_HEIGHT)
    .align_y(Center)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    // By hand, 24 px rows: a 108 px list (the least window, 240 tall, less 40 + 36 + 34 + 22)
    // from the top holds rows 0..4 whole (96 px; row 4 would end at 120); scrolled 30 px up,
    // row 1 (24..48) is the top one and row 5 (120..144) ends past 138, so 1..5; 3 rows all fit;
    // scrolled past the end none.
    #[test]
    fn the_list_builds_the_rows_in_view() {
        assert_eq!(list_height(240.0), 108.0);
        assert_eq!(in_view(40, 0.0, 108.0), 0..4);
        assert_eq!(in_view(40, 30.0, 108.0), 1..5);
        assert_eq!(in_view(3, 0.0, 108.0), 0..3);
        assert_eq!(in_view(3, 500.0, 108.0), 3..3);
    }
}
