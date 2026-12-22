//! A new language replaces only the painted text. A request owns its
//! receiver, so a late reply cannot replace a newer translation or reach
//! another capture of the same size.

use super::{items_with_colours, GlossaApp, InPlace, Item};
use glossa_core::{Error, LangId, Result};
use glossa_engine::OcrOutcome;
use glossa_modules::CancelToken;
use std::sync::{mpsc, Arc};

struct Translated {
    outcome: Arc<OcrOutcome>,
    items: Vec<Item>,
}

pub(super) struct Pending {
    target: LangId,
    cancel: CancelToken,
    result: mpsc::Receiver<Result<Translated>>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

pub(super) fn picker(app: &mut GlossaApp, ui: &mut egui::Ui, st: &mut InPlace) {
    const PICKER: &str = "in-place-target";
    let current = st.pending.as_ref().map_or(st.target, |p| p.target);
    let width = (ui.available_width() - 70.0).clamp(82.0, 155.0);
    let picked = crate::widgets::lang_combo(
        ui,
        PICKER,
        current,
        false,
        "",
        &app.t("lang.search"),
        &app.cfg.languages.disabled,
        width,
    );
    if picked.is_some() {
        st.refocus = true;
        ui.ctx().request_repaint();
    }
    if let Some(target) = picked.filter(|&target| target != current) {
        st.pending = None;
        if target != st.target {
            match start(app, st, target) {
                Ok(task) => st.pending = Some(task),
                Err(e) => app.report(&e),
            }
        }
    }
    let id = ui.make_persistent_id(("lang-combo", PICKER));
    st.picker_open = crate::dropdown::is_open(ui.ctx(), id);
    if st.pending.is_some() {
        ui.add(egui::Spinner::new().size(14.0)).on_hover_text(app.t("msg.translating"));
    }
}

fn start(app: &GlossaApp, st: &InPlace, target: LangId) -> Result<Pending> {
    let engine = app.engine.clone();
    let source = st.outcome.clone();
    let colours: Vec<_> = st.items.iter().map(|i| (i.centre, i.size, i.background, i.text_color)).collect();
    let ctx = app.ctx.clone();
    let cancel = CancelToken::new();
    let token = cancel.clone();
    let (sender, result) = mpsc::channel();
    std::thread::Builder::new()
        .name("glossa-inplace".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let reply = glossa_core::error::catch_panic("in-place translation", || {
                let outcome = Arc::new(engine.retranslate_in_place(&source, target, &token)?);
                if token.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                let items = items_with_colours(&colours, &outcome);
                Ok(Translated { outcome, items })
            });
            if sender.send(reply).is_ok() {
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
        })
        .map_err(|e| Error::Internal(format!("starting in-place translation: {e}")))?;
    Ok(Pending { target, cancel, result })
}

pub(super) fn poll(app: &mut GlossaApp, st: &mut InPlace) {
    let Some(pending) = &st.pending else { return };
    let reply = match pending.result.try_recv() {
        Ok(reply) => reply,
        Err(mpsc::TryRecvError::Empty) => return,
        Err(mpsc::TryRecvError::Disconnected) => Err(Error::Internal("in-place translation worker stopped".into())),
    };
    match reply {
        Ok(Translated { items, outcome }) => {
            for item in &items {
                app.fonts.ensure(&app.ctx, &item.text);
            }
            st.target = pending.target;
            st.outcome = outcome;
            st.items = items;
            st.selection = Default::default();
            st.show_original = false;
        }
        Err(e) => app.report(&e),
    }
    st.pending = None;
}
