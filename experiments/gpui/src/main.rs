//! GPUI popup. Closing the window also stops the standalone process.
#![windows_subsystem = "windows"]
mod sample;
use gpui::{prelude::*, *};
use sample::*;
struct Popup(Vec<(f32, f32, u32, String)>);
impl Render for Popup {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel = div().size_full().relative().bg(rgb(BG)).overflow_hidden().font_family(if cfg!(windows) {
            "Segoe UI"
        } else {
            "DejaVu Sans"
        });
        for (top, sz, colour, label) in &self.0 {
            panel = panel.child(
                div()
                    .absolute()
                    .left(px(18.))
                    .top(px(*top))
                    .w(px(WIDTH - 36.))
                    .truncate()
                    .text_size(px(*sz))
                    .line_height(px(*sz + 5.))
                    .text_color(rgb(*colour))
                    .child(label.clone()),
            );
        }
        for y in [38., 174.] {
            panel = panel.child(div().absolute().left(px(18.)).top(px(y)).w(px(WIDTH - 36.)).h(px(1.)).bg(rgb(LINE)));
        }
        let translated = self.0[2].3.clone();
        for (x, w, label) in [(18., 112., COPY), (428., 90., CLOSE)] {
            let value = translated.clone();
            panel = panel.child(
                div()
                    .id(label)
                    .absolute()
                    .left(px(x))
                    .top(px(183.))
                    .w(px(w))
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(ACCENT))
                    .text_size(px(14.))
                    .bg(rgb(LINE))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(0x465b72)))
                    .on_click(move |_, win, cx| {
                        if label == CLOSE {
                            win.remove_window()
                        } else {
                            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()))
                        }
                    })
                    .child(label),
            );
        }
        panel
    }
}
fn main() {
    #[cfg(windows)]
    let app = Application::with_platform(std::rc::Rc::new(gpui_windows::WindowsPlatform::new(false).unwrap()));
    #[cfg(target_os = "linux")]
    let app = gpui_platform::application();
    app.run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                kind: WindowKind::PopUp,
                focus: false,
                is_resizable: false,
                ..Default::default()
            },
            |win, cx| {
                win.set_window_title("Glossa Lab GPUI");
                cx.new(|_| Popup(lines()))
            },
        )
        .unwrap();
    });
}
