//! Shared, deterministic popup contents. No network, clipboard reads or settings.
pub const WIDTH: f32 = 536.;
pub const HEIGHT: f32 = 222.;
pub const BG: u32 = 0x17202b;
pub const LINE: u32 = 0x334354;
pub const FG: u32 = 0xf2f6fb;
pub const MUTED: u32 = 0xb6c4d2;
pub const ACCENT: u32 = 0x8dd3ff;
pub const HEAD: &str = "Glossa    /    English  /  Русский";
pub const COPY: &str = "Копировать";
pub const CLOSE: &str = "Закрыть";
pub const SOURCE: &str = "The quick brown fox jumps over the lazy dog.";
pub const RESULT: &str = "Шустрая лиса перепрыгнула через ленивого пса.";
pub const RTL: &str = "Glossa 2.0   /   مرحبا بالعالم   /   1234";
pub const CJK: &str = "日本語の翻訳   /   屏幕翻译   /   café, naïve, 1Il0O";
pub fn lines() -> Vec<(f32, f32, u32, String)> {
    let mut args = std::env::args().skip(1);
    vec![
        (12., 13., ACCENT, HEAD.into()),
        (46., 15., MUTED, args.next().unwrap_or_else(|| SOURCE.into())),
        (72., 18., FG, args.next().unwrap_or_else(|| RESULT.into())),
        (108., 16., FG, RTL.into()),
        (137., 16., FG, CJK.into()),
    ]
}
