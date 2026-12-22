//! Shortcut composition uses the typing keyboard's keys and theme. It never
//! calls the typing path, sends an input event, or changes the live binding.

use egui::{vec2, Align2, Button, FontId, Id, Rect, RichText, Sense, Ui};
use glossa_core::{hotkey::Modifiers, Hotkey};

use super::{paint_case, paint_key, rows, Cap, Colors, Kind, CASE, COLS, ENGLISH, ROWS, UNIT};
use crate::{app::GlossaApp, widgets};

#[derive(Default, Clone)]
struct Draft {
    mods: Modifiers,
    key: String,
    /// When recording a replacement, ignore the old shortcut's modifiers
    /// unless they were explicitly chosen on the on-screen keyboard.
    latched: Modifiers,
}

impl Draft {
    fn record(&mut self, hk: Hotkey) {
        self.mods = self.latched;
        self.mods.ctrl |= hk.mods.ctrl;
        self.mods.alt |= hk.mods.alt;
        self.mods.shift |= hk.mods.shift;
        self.mods.meta |= hk.mods.meta;
        self.key = hk.key.0;
    }

    fn binding(&self) -> Option<Hotkey> {
        (!self.key.is_empty()).then(|| Hotkey::new(self.mods, &self.key))
    }
}

/// A private draft per action (or module panel). Only Assign and Clear
/// return a change to the options draft. Escape and outside clicks discard it.
pub(crate) fn show(
    app: &GlossaApp,
    ui: &Ui,
    field: Id,
    title: &str,
    current: Option<&Hotkey>,
    open: bool,
) -> Option<Option<Hotkey>> {
    let id = field.with("keyboard");
    let mut draft = if open {
        current.map(|hk| Draft { mods: hk.mods, key: hk.key.0.clone(), ..Default::default() }).unwrap_or_default()
    } else {
        ui.data(|d| d.get_temp::<Draft>(id))?
    };
    let ctx = ui.ctx();
    let area = ctx.content_rect().size();
    let width = (area.x - 56.0).clamp(280.0, UNIT * (COLS + 2.0 * CASE));
    let frame = egui::Frame::popup(ui.style()).fill(app.look.in_window_overlay_fill()).inner_margin(14);
    let mut result = None;
    let mut cancel = false;
    let modal = egui::Modal::new(id).frame(frame).show(ctx, |ui| {
        ui.set_width(width);
        if !open && !egui::Popup::is_any_open(ctx) && ui.input(|i| i.focused) {
            let capture = id.with("record");
            ui.data_mut(|d| d.insert_temp(capture, true));
            match widgets::hotkey_capture(ui, capture) {
                Some(Some(hk)) => {
                    draft.record(hk);
                    // Enter and Space are valid shortcuts. They must not
                    // also press a focused keycap or confirmation button.
                    ui.input_mut(|input| {
                        input.events.retain(|event| {
                            !matches!(
                                event,
                                egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, .. }
                            )
                        });
                    });
                }
                Some(None) => draft = Draft::default(),
                None => {}
            }
        }
        ui.add(egui::Label::new(RichText::new(title).heading().strong()).truncate()).on_hover_text(title);
        ui.label(RichText::new(app.t("options.hotkeys.keyboard_hint")).weak());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let key = if draft.key.is_empty() { app.t("options.hotkeys.choose") } else { draft.key.clone() };
            let preview = widgets::hotkey_parts(&Hotkey::new(draft.mods, key)).join(" + ");
            ui.add(egui::Label::new(RichText::new(&preview).strong().color(app.look.accent())).truncate())
                .on_hover_text(preview);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::dropdown::ComboBox::from_id_salt(id.with("extra"))
                    .selected_text(app.t("options.hotkeys.more_keys"))
                    .height(180.0)
                    .show_ui(ui, |ui| {
                        for key in Hotkey::key_names().filter(|name| extra_key(name)) {
                            if ui.selectable_label(draft.key == key, key).clicked() {
                                draft.key = key.to_owned();
                            }
                        }
                    });
            });
        });
        ui.add_space(6.0);
        let unit = (width / (COLS + 2.0 * CASE)).min(((area.y - 180.0) / (ROWS + 1.0 + 2.0 * CASE)).max(18.0));
        keyboard(app, ui, &mut draft, unit);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(app.t("editor.clear")).clicked() {
                result = Some(None);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let assign = Button::new(app.t("options.hotkeys.assign")).selected(true);
                if ui.add_enabled(!draft.key.is_empty(), assign).clicked() {
                    result = Some(draft.binding());
                }
                cancel = ui.button(app.t("options.cancel")).clicked();
            });
        });
    });
    if cancel || result.is_some() || modal.should_close() || ui.input(|i| i.viewport().close_requested()) {
        ui.data_mut(|d| d.remove::<Draft>(id));
        ctx.request_repaint();
    } else {
        ui.data_mut(|d| d.insert_temp(id, draft));
    }
    result
}

// The extra list is derived from the canonical names, so numpad and
// navigation keys remain available even on a compact physical keyboard.
fn extra_key(name: &str) -> bool {
    name.len() > 1
        && !matches!(name, "Escape" | "Tab" | "Backspace" | "CapsLock" | "Space" | "Enter" | "Delete")
        && name.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_none_or(|n| n > 12)
}

fn keyboard(app: &GlossaApp, ui: &mut Ui, draft: &mut Draft, unit: f32) {
    let colors = Colors::new(&app.look);
    let size = vec2(COLS + 2.0 * CASE, ROWS + 1.0 + 2.0 * CASE) * unit;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
    let board = Rect::from_center_size(area.center(), size);
    paint_case(ui.painter(), board, unit, &colors);
    let origin = board.min + vec2(CASE, CASE) * unit;
    let names = glossa_platform::shell::SHELL.keyboard;
    let mut toggled = false;
    let mut draw = |row: usize, x: f32, width: f32, label: String, key: &str, modifier: Option<&mut bool>| {
        let slot = Rect::from_min_size(origin + vec2(x, row as f32) * unit, vec2(width, 1.0) * unit);
        let live = modifier.is_some() || !key.is_empty();
        let id = ui.make_persistent_id(("shortcut-key", row, x.to_bits()));
        let resp = ui.interact(slot, id, if live { Sense::click() } else { Sense::hover() });
        let lit = if let Some(value) = modifier {
            if resp.clicked() {
                *value = !*value;
                toggled = true;
            }
            *value
        } else {
            if live && resp.clicked() {
                draft.key = key.to_owned();
            }
            live && draft.key == key
        };
        let cap = Cap {
            pressed: resp.is_pointer_button_down_on(),
            hovered: live && resp.hovered(),
            lit,
            modifier: key.len() != 1 && key != "Space",
        };
        paint_key(ui.painter(), slot, unit, &colors, &cap, |painter, face, text| {
            if label.is_empty() {
                super::menu_glyph(painter, face, unit, colors.weak);
                return;
            }
            let text = if live { text } else { colors.weak };
            let size = if label.len() == 1 {
                0.43
            } else if label.len() <= 3 {
                0.32
            } else {
                0.26
            };
            painter.text(face.center(), Align2::CENTER_CENTER, label, FontId::proportional(size * unit), text);
        });
    };
    draw(0, 0.0, 1.5, egui::Key::Escape.name().into(), "Escape", None);
    for n in 1..=12 {
        let key = format!("F{n}");
        draw(0, n as f32 + 0.5, 1.0, key.clone(), &key, None);
    }
    draw(0, 13.5, 1.5, egui::Key::Delete.name().into(), "Delete", None);
    for (r, row) in rows().iter().enumerate() {
        let mut x = 0.0;
        for key in row {
            let mut slot = |label, name: &str, modifier| draw(r + 1, x, key.width, label, name, modifier);
            match key.kind {
                Kind::Char(row, col) => {
                    let name = ENGLISH.chars(row, col).0.to_ascii_uppercase().to_string();
                    slot(name.clone(), &name, None);
                }
                Kind::Space => slot(app.t("options.hotkeys.space"), "Space", None),
                Kind::Backspace => slot(app.t(names.backspace), "Backspace", None),
                Kind::Enter => slot(app.t(names.enter), "Enter", None),
                Kind::Tab => slot(app.t(names.tab), "Tab", None),
                Kind::Caps => slot(app.t(names.caps), "CapsLock", None),
                Kind::Shift => slot(app.t(names.shift), "", Some(&mut draft.mods.shift)),
                Kind::Inert(name) => {
                    let modifier = match name {
                        "keyboard.ctrl" | "keyboard.mac.control" => Some(&mut draft.mods.ctrl),
                        "keyboard.alt" | "keyboard.mac.option" => Some(&mut draft.mods.alt),
                        "keyboard.win" | "keyboard.super" | "keyboard.mac.cmd" => Some(&mut draft.mods.meta),
                        _ => None,
                    };
                    slot(app.t(name), "", modifier);
                }
                Kind::Menu => slot(String::new(), "", None),
            }
            x += key.width;
        }
    }
    if toggled {
        draft.latched = draft.mods;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_printable_key_has_the_same_name_on_both_keyboards() {
        let mut keys = Vec::new();
        for row in super::super::PHYSICAL {
            for &key in row {
                keys.push(super::super::shortcut_key(key).unwrap());
            }
        }
        for name in Hotkey::key_names().filter(|name| name.len() == 1) {
            assert!(keys.iter().any(|key| key == name), "{name}");
        }
        for name in ["PageDown", "NumpadAdd", "F13", "F24", "Right", "PrintScreen"] {
            assert!(extra_key(name), "{name}");
        }
    }

    #[test]
    fn gui_modifiers_and_a_physical_key_form_one_shortcut() {
        let mut draft =
            Draft { latched: Modifiers { alt: true, meta: true, ..Default::default() }, ..Default::default() };
        draft.record("Shift+F8".parse().unwrap());
        assert_eq!(draft.binding(), Some("Alt+Shift+Win+F8".parse().unwrap()));
        draft.record("S".parse().unwrap());
        assert_eq!(draft.binding(), Some("Alt+Win+S".parse().unwrap()));
    }

    #[test]
    fn replacement_drops_unselected_modifiers() {
        let mut draft = Draft { mods: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() };
        assert_eq!(draft.binding(), None);
        draft.record("Shift+F8".parse().unwrap());
        assert_eq!(draft.binding(), Some("Shift+F8".parse().unwrap()));
    }
}
