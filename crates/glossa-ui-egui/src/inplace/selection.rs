//! Selection follows OCR reading order. Galley cursors count characters,
//! not UTF-8 bytes, and already account for wrapping and variable advances.

use super::{rotate, Item, Layout};
use egui::{text::CCursor, text_selection::CCursorRange, Pos2, Rect, Response, Ui};
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Cursor {
    item: usize,
    offset: usize,
}

#[derive(Default)]
pub(super) struct Selection {
    ends: Option<(Cursor, Cursor)>,
    dragging: bool,
}

impl Selection {
    pub(super) fn active(&self) -> bool {
        self.ends.is_some_and(|(a, b)| a != b)
    }

    pub(super) fn all(&mut self, items: &[Item]) {
        self.dragging = false;
        self.ends = items.last().map(|last| {
            (Cursor { item: 0, offset: 0 }, Cursor { item: items.len() - 1, offset: last.text.chars().count() })
        });
    }

    fn range(&self, item: usize, len: usize) -> Option<Range<usize>> {
        let (a, b) = self.ends?;
        let (start, end) = (a.min(b), a.max(b));
        if item < start.item || item > end.item {
            return None;
        }
        let from = if item == start.item { start.offset } else { 0 };
        let to = if item == end.item { end.offset } else { len };
        (from < to).then_some(from..to)
    }

    pub(super) fn text(&self, items: &[Item]) -> String {
        let mut result = String::new();
        for (i, item) in items.iter().enumerate() {
            if let Some(range) = self.range(i, item.text.chars().count()) {
                if !result.is_empty() {
                    result.push('\n');
                }
                result.extend(item.text.chars().skip(range.start).take(range.len()));
            }
        }
        result
    }

    pub(super) fn highlight(&self, ui: &Ui, index: usize, galley: &mut Arc<egui::Galley>) {
        if let Some(r) = self.range(index, galley.end().index.0) {
            let cursors = CCursorRange::two(CCursor::new(r.start), CCursor::new(r.end));
            egui::text_selection::visuals::paint_text_selection(galley, ui.visuals(), &cursors, None);
        }
    }

    /// Return true while peeking at the picture. A press on text starts a
    /// selection instead, even if the drag later crosses an empty area.
    pub(super) fn interact(&mut self, ui: &Ui, picture: &Response, text: &[Option<Layout>], bar: Rect) -> bool {
        let (pos, pressed, down, secondary, extend) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.secondary_down(),
                i.modifiers.shift,
            )
        });
        let Some(pos) = pos else {
            self.dragging = false;
            return false;
        };
        let on_picture = picture.rect.contains(pos) && !bar.contains(pos);
        let hit = if on_picture || self.dragging { cursor(text, pos, self.dragging) } else { None };
        if hit.is_some() && on_picture {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        if pressed && on_picture {
            let previous = self.ends;
            self.ends = hit.map(|p| {
                let anchor = if extend { previous.map_or(p, |(a, _)| a) } else { p };
                (anchor, p)
            });
            self.dragging = hit.is_some();
        }
        if self.dragging {
            if let (Some((_, end)), Some(next)) = (&mut self.ends, hit) {
                *end = next;
            }
            if !down {
                self.dragging = false;
            }
        }
        if let Some(p) = hit.filter(|_| picture.clicked() && !extend && on_picture) {
            // A plain click selects the whole painted line or paragraph.
            if let Some(layout) = &text[p.item] {
                self.ends = Some((Cursor { offset: 0, ..p }, Cursor { offset: layout.galley.end().index.0, ..p }));
            }
        }
        on_picture && (secondary || (picture.is_pointer_button_down_on() && !self.dragging))
    }
}

fn cursor(text: &[Option<Layout>], pos: Pos2, dragging: bool) -> Option<Cursor> {
    let mut best = if dragging { f32::INFINITY } else { 4.0 };
    let mut result = None;
    for (item, layout) in text.iter().enumerate() {
        let Some(layout) = layout else { continue };
        let local = rotate(pos - layout.pos, -layout.angle);
        let distance = layout.galley.rect.distance_to_pos(local.to_pos2());
        if distance <= best {
            best = distance;
            result = Some(Cursor { item, offset: layout.galley.cursor_from_pos(local).index.0 });
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Color32, FontId};

    #[test]
    fn backwards_drag_across_unicode_blocks_copies_only_the_selected_characters() {
        let image = image::RgbaImage::new(1, 1);
        let items: Vec<_> = ["До окна", "空 白", "после него"]
            .into_iter()
            .map(|s| super::super::item(&image, Default::default(), 0.0, s, true))
            .collect();
        let mut selection =
            Selection { ends: Some((Cursor { item: 2, offset: 5 }, Cursor { item: 0, offset: 3 })), dragging: false };
        assert_eq!(selection.text(&items), "окна\n空 白\nпосле");
        selection.all(&items);
        assert_eq!(selection.text(&items), "До окна\n空 白\nпосле него");
    }

    #[test]
    fn hit_testing_uses_the_same_rotation_and_wrap_as_the_painted_text() {
        let ctx = egui::Context::default();
        let mut frame = ctx.run_ui(Default::default(), |ui| {
            let galley =
                ui.fonts_mut(|f| f.layout("first second".into(), FontId::proportional(16.0), Color32::WHITE, 62.0));
            let angle = 0.48;
            let pos = pos2(170.0, 130.0);
            let line = &galley.rows[1];
            let local = line.pos.to_vec2() + vec2(0.0, line.height() / 2.0);
            let expected = galley.rows[0].char_count_including_newline().0;
            let layouts = [Some(Layout { pos, angle, galley })];
            assert_eq!(cursor(&layouts, pos + rotate(local, angle), false).unwrap().offset, expected);
            assert!(cursor(&layouts, pos - vec2(200.0, 200.0), false).is_none());
        });
        frame.textures_delta.clear();
    }
}
