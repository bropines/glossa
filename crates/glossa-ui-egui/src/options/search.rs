//! Search localised setting labels and the service catalogue. A match opens
//! the owning section without touching the values in the options draft.

use super::{Capabilities, GlossaApp, OptionsState, Page, SHELL};
use egui::{Key, Modifiers, RichText};

#[derive(Default)]
pub(super) struct Search {
    pub query: String,
    pub target: Option<String>,
    previous: String,
    submit: bool,
    indexed_query: String,
    hits: Vec<Hit>,
}

impl Search {
    pub fn field(&mut self, app: &GlossaApp, ui: &mut egui::Ui) {
        // Ctrl+F is itself a valid shortcut in either recording mode.
        let find = !crate::widgets::recording_hotkey(ui)
            && ui.memory(|m| m.top_modal_layer().is_none())
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F));
        if !self.query.is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.query.clear();
        }
        if self.query.is_empty() {
            self.indexed_query.clear();
            self.hits.clear();
        }
        let id = egui::Id::unique("opt-search");
        if find {
            ui.memory_mut(|m| m.request_focus(id));
        }
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 34.0).max(80.0);
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .id(id)
                    .hint_text(app.t("options.find"))
                    .desired_width(width),
            );
            self.submit = search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if self.query.is_empty() {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                crate::icons::paint(ui.painter(), r, crate::icons::Icon::Search, app.look.weak_text());
            } else if crate::icons::sized_button(
                ui,
                &app.look,
                crate::icons::Icon::Clear,
                &app.t("options.find.clear"),
                18.0,
                true,
            )
            .clicked()
            {
                self.query.clear();
                search.request_focus();
            }
        });
    }

    pub fn back(&mut self, app: &GlossaApp, ui: &mut egui::Ui) {
        if !self.previous.is_empty() && ui.link(app.t("options.edit.back")).clicked() {
            self.query = std::mem::take(&mut self.previous);
        }
    }
}

struct Hit {
    page: Page,
    section: &'static str,
    label: String,
    detail: String,
    provider: Option<String>,
}

fn matches(words: &[&str], text: &str) -> bool {
    let text = text.to_lowercase().replace('ё', "е");
    words.iter().all(|word| text.contains(word))
}

fn results(app: &GlossaApp, query: &str, draft: &glossa_core::Config) -> Vec<Hit> {
    let mut hits = Vec::new();
    let query = query.to_lowercase().replace('ё', "е");
    let words: Vec<_> = query.split_whitespace().collect();
    let english = glossa_core::Locale::english();
    let names = |key: &str| {
        format!(
            "{} {} {}",
            app.locale.get(key),
            english.get(key),
            key.trim_start_matches("options.").replace(['.', '_'], " ")
        )
    };
    let tray = if SHELL.app_menu { "options.advanced.tray_group_menu_bar" } else { "options.advanced.tray_group" };
    // Index section titles and field labels, never their values or credentials.
    let mut add = |page: Page, section: &'static str, keys: &[&str]| {
        if !page.shown() {
            return;
        }
        let path = format!("{} {}", names(page.key()), names(section));
        let mut detail = String::new();
        if !matches(&words, &path) {
            let Some(key) = keys.iter().find(|k| matches(&words, &format!("{path} {}", names(k)))) else { return };
            detail = app.t(key).trim_end_matches(':').to_owned();
        }
        hits.push(Hit { page, section, label: app.t(section), detail, provider: None });
    };
    add(Page::Basics, "options.edit.startup", &[SHELL.autostart_label]);
    add(Page::Basics, "options.basics.notifications", &["options.extra.hide_empty"]);
    add(
        Page::Basics,
        "options.extra.translation",
        &["options.extra.delay", "options.extra.instant", "options.extra.back_translation"],
    );
    add(
        Page::Basics,
        "options.edit.interface",
        &[
            "options.basics.ui_language",
            "options.basics.font",
            "options.basics.text_size",
            "options.basics.ui_language_folder",
        ],
    );
    add(
        Page::Basics,
        "options.basics.auto_detect_group",
        &[
            "options.basics.first_language",
            "options.basics.second_language",
            "options.basics.smart_direction",
            "options.basics.detect_offline_then_service",
        ],
    );
    add(
        Page::Basics,
        "options.basics.privacy_group",
        &["options.basics.secret_storage", "options.basics.secrets_file", "options.basics.show_welcome"],
    );
    add(
        Page::Basics,
        "options.basics.history_group",
        &[
            "options.basics.enable_history",
            "options.basics.clear_history_on_exit",
            "options.basics.expand_items",
            "options.extra.history",
        ],
    );
    add(
        Page::Appearance,
        "options.view.theme",
        &[
            "options.appearance.window_style",
            "options.appearance.theme",
            "options.appearance.follow_system",
            "options.appearance.theme_dark",
            "options.appearance.theme_light",
            "options.appearance.edit_theme",
            "options.appearance.reload_themes",
            "options.appearance.preview",
        ],
    );
    add(
        Page::Appearance,
        "options.view.scale",
        &["options.appearance.ui_scale", "options.appearance.icon_scale", "options.view.text", "options.view.keyboard"],
    );
    add(
        Page::Appearance,
        "options.view.material",
        &[
            "options.appearance.window_transparency",
            "options.appearance.backdrop",
            "options.appearance.backdrop_opacity",
            SHELL.backdrop_names.mica,
            SHELL.backdrop_names.acrylic,
            SHELL.backdrop_names.blur,
        ],
    );
    add(
        Page::Appearance,
        "options.appearance.popup_group",
        &[
            "options.appearance.auto_size",
            "options.appearance.auto_position",
            "options.appearance.activate",
            "options.appearance.pin_when_dragging",
            "options.appearance.open_main_too",
            "options.appearance.auto_hide",
            "options.appearance.popup_width",
            "options.extra.popup_height",
            "options.appearance.close_on_outside_click",
        ],
    );
    add(
        Page::Appearance,
        "options.view.popup_style",
        &[
            "options.appearance.show_border",
            "options.appearance.popup_backdrop",
            "options.appearance.popup_icon_scale",
            "options.appearance.popup_shade",
            "options.appearance.transparency",
            "options.appearance.frame_thickness",
            "options.appearance.icons",
            "options.appearance.back_color",
            "options.appearance.text_color",
            "options.appearance.frame_color",
            "options.appearance.icon_replace",
            "options.appearance.icon_copy",
            "options.appearance.icon_listen",
            "options.appearance.icon_dictionary",
            SHELL.backdrop_names.mica,
            SHELL.backdrop_names.acrylic,
            SHELL.backdrop_names.blur,
        ],
    );
    add(
        Page::Appearance,
        "options.view.performance",
        &[
            "options.appearance.renderer",
            "options.appearance.renderer_opengl",
            "options.appearance.renderer_gpu",
            "options.appearance.renderer_software",
            "options.appearance.unload_after",
        ],
    );
    add(
        Page::Appearance,
        "options.extra.reader",
        &[
            "options.extra.custom",
            "options.appearance.text_color",
            "options.appearance.back_color",
            "options.basics.text_size",
        ],
    );
    add(
        Page::Internet,
        "options.internet.connection",
        &[
            "options.internet.offline_only",
            "options.internet.timeout",
            "options.internet.retries",
            "options.extra.user_agent",
        ],
    );
    add(
        Page::Internet,
        "options.internet.proxy",
        &[
            "options.internet.proxy_system",
            "options.internet.proxy_none",
            "options.internet.proxy_manual",
            "options.internet.host",
            "options.internet.username",
            "options.internet.password",
        ],
    );
    add(Page::Languages, "options.languages.available", &["options.languages.toggle_all"]);
    add(
        Page::Ocr,
        "options.ocr",
        &["options.ocr.provider", "ocr.language", "options.ocr.ai_settings", "options.extra.mark"],
    );
    add(
        Page::Ocr,
        "options.ocr.output",
        &[
            "options.ocr.translate_after",
            "options.ocr.keep_line_breaks",
            "options.ocr.copy_joined",
            "options.ocr.after_select",
            "options.ocr.after_copy",
            "options.ocr.after_in_place",
            "options.ocr.after_ask",
            "options.ocr.translate_with",
            "options.ocr.translate_with_engine",
            "options.ocr.translate_with_translator",
        ],
    );
    add(Page::Ocr, "options.ocr.capture", &["options.ocr.watch_interval", "options.ocr.save_dir"]);
    add(
        Page::Ocr,
        "options.ocr.lens",
        &[
            "options.ocr.lens_endpoint",
            "options.ocr.lens_cli_path",
            "options.ocr.lens_native",
            "options.ocr.lens_daemon",
            "options.server.token",
        ],
    );
    add(
        Page::Ocr,
        "options.ocr.tesseract_title",
        &[
            "options.ocr.tesseract_path",
            "options.ocr.tesseract_tessdata",
            "options.ocr.tesseract_psm",
            "options.ocr.tesseract_oem",
            "options.ocr.tesseract_extra",
            "options.ocr.auto_langs",
        ],
    );
    add(
        Page::Exceptions,
        "options.edit.exceptions",
        &[
            "options.exceptions.program",
            "options.exceptions.window_class",
            "options.exceptions.from_active",
            "options.exceptions.smart",
        ],
    );
    add(Page::Advanced, "diagnostics.title", &["diagnostics.hint", "diagnostics.start", "diagnostics.folder"]);
    add(
        Page::Advanced,
        "options.advanced.group",
        &[
            "options.advanced.browser",
            "options.advanced.copy_action",
            "options.advanced.preferred_domain",
            "options.advanced.copy_wait",
            "options.advanced.slower_listen",
            "options.advanced.remove_line_breaks",
            "options.extra.clipboard",
            "options.extra.zoom",
        ],
    );
    add(
        Page::Advanced,
        "options.advanced.mouse_mode_group",
        &["options.advanced.mouse_ctrl_only", "options.advanced.mouse_fallback_copy"],
    );
    add(Page::Advanced, tray, &["options.tray.click", "options.tray.double_click", "options.tray.middle_click"]);
    add(
        Page::Modules,
        "options.modules.runtimes",
        &[
            "options.modules.legacy_scripts",
            "options.modules.native",
            "options.modules.python",
            "options.modules.java",
            "options.modules.call_timeout",
            "options.modules.auto_download",
            "options.modules.trust.title",
        ],
    );
    add(
        Page::Modules,
        "options.modules.classic",
        &[
            "options.modules.use_services",
            "options.modules.use_themes",
            "options.modules.use_locales",
            "options.modules.import",
        ],
    );
    add(
        Page::Modules,
        "options.modules.folders",
        &[
            "options.modules.open_folder",
            "options.modules.install",
            "options.modules.reload",
            "options.modules.add_folder",
        ],
    );
    add(
        Page::Modules,
        "options.modules.editor",
        &["options.modules.new", "options.modules.create", "options.modules.edit", "options.modules.copy_edit"],
    );
    add(
        Page::Api,
        "options.edit.credentials",
        &[
            "options.server.enable",
            "options.server.listen_on",
            "options.server.token",
            "options.server.show_token",
            "options.server.regenerate",
        ],
    );
    add(
        Page::Api,
        "options.edit.commands",
        &["options.server.cmd_popup", "options.server.cmd_ocr", "options.server.cmd_main"],
    );
    add(
        Page::Hotkeys,
        "options.hotkeys",
        &["options.hotkeys.enable", "options.hotkeys.action", "options.hotkeys.panels"],
    );
    add(Page::Updates, "options.updates", &["options.updates.auto", "options.updates.check_now"]);
    add(
        Page::Permissions,
        "options.permissions",
        &["options.permissions.screen", "options.permissions.input", "options.permissions.accessibility"],
    );
    add(
        Page::Services,
        "options.services.translation",
        &["options.services.fail_over", "options.services.show_keys", "options.services.needs_key"],
    );
    add(
        Page::Services,
        "options.services.dictionaries",
        &["options.services.add_dictionary", "options.services.remove_dictionary"],
    );
    add(Page::Services, "options.services.speech", &[]);
    add(Page::Services, "options.services.ocr", &[]);
    add(Page::Services, "options.services.presets", &[]);
    add(Page::Services, "options.ai.title", &["options.ai.add", "options.ai.test", "options.ai.models"]);
    if cfg!(windows) {
        add(Page::Ocr, "options.ocr.windows_title", &[]);
        add(Page::Ocr, "options.ocr.oneocr_title", &["options.ocr.oneocr_folder"]);
    }
    if SHELL.app_menu {
        add(Page::Ocr, "options.ocr.vision_title", &["options.ocr.vision_correction", "options.ocr.auto_langs"]);
    }
    if glossa_engine::dbus::SUPPORTED {
        add(Page::Api, "options.extra.dbus", &[]);
    }

    for action in glossa_core::Action::ALL {
        if action == glossa_core::Action::Quit || !action.offered() {
            continue;
        }
        let key = format!("action.{}", action.id());
        let detail = draft.hotkeys.bindings.get(&action).map(crate::widgets::hotkey_label).unwrap_or_default();
        if matches(&words, &format!("{} {}", names(&key), detail)) {
            hits.push(Hit {
                page: Page::Hotkeys,
                section: "options.hotkeys",
                label: app.t(&key),
                detail,
                provider: None,
            });
        }
    }

    for entry in app.engine.registry().entries() {
        let info = entry.info();
        if !matches(&words, &format!("{} {}", info.name, info.id)) {
            continue;
        }
        if let Some((_, section)) = [
            (Capabilities::TRANSLATE, "options.services.translation"),
            (Capabilities::DICTIONARY, "options.services.dictionaries"),
            (Capabilities::LISTEN, "options.services.speech"),
            (Capabilities::OCR, "options.services.ocr"),
        ]
        .into_iter()
        .find(|(cap, _)| info.capabilities.contains(*cap))
        {
            hits.push(Hit {
                page: Page::Services,
                section,
                label: info.name.clone(),
                detail: app.t(section),
                provider: Some(info.id.clone()),
            });
        }
    }
    hits.sort_by_key(|h| !matches(&words, &h.label));
    hits
}

pub(super) fn show(app: &GlossaApp, ui: &mut egui::Ui, st: &mut OptionsState) {
    let changed = st.search.query != st.search.indexed_query;
    if changed {
        st.search.hits = results(app, &st.search.query, &st.draft);
        st.search.indexed_query.clone_from(&st.search.query);
    }
    let hits = &st.search.hits;
    ui.heading(app.t("options.find.results"));
    ui.add_space(6.0);
    if hits.is_empty() {
        ui.label(app.t("options.find.empty"));
        return;
    }
    let mut scroll = egui::ScrollArea::vertical().id_salt("opt-find");
    if changed {
        scroll = scroll.vertical_scroll_offset(0.0);
    }
    scroll.show(ui, |ui| {
        ui.set_width(ui.available_width() - super::SCROLL_GUTTER);
        for (i, hit) in hits.iter().enumerate() {
            let label =
                if hit.detail.is_empty() { hit.label.clone() } else { format!("{}  /  {}", hit.label, hit.detail) };
            let page_name = app.t(hit.page.key());
            let clicked = ui
                .horizontal(|ui| {
                    super::page_icon(ui, hit.page, 22.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(page_name).small().color(app.look.weak_text()));
                        ui.selectable_label(i == 0, label).clicked()
                    })
                    .inner
                })
                .inner;
            if clicked || (i == 0 && st.search.submit) {
                st.page = hit.page;
                st.search.previous = st.search.query.clone();
                st.search.target = Some(hit.label.clone());
                if hit.page == Page::Services {
                    st.presets_tab = hit.section == "options.services.presets";
                    st.selected_service = hit.provider.clone();
                    st.service_group = match hit.section {
                        "options.services.dictionaries" => Capabilities::DICTIONARY,
                        "options.services.speech" => Capabilities::LISTEN,
                        "options.services.ocr" => Capabilities::OCR,
                        _ => Capabilities::TRANSLATE,
                    };
                    st.ai_open = hit.section == "options.ai.title";
                }
                ui.ctx().request_repaint();
                break;
            }
            ui.separator();
        }
    });
    if st.search.target.is_some() {
        st.search.query.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_combines_fragments_in_any_order() {
        assert!(matches(&["фон", "окн"], "Окно и фон"));
        assert!(matches(&["еще"], "Ещё"));
        assert!(!matches(&["copy", "proxy"], "Copy selection"));
    }
}
