//! Place KDE's single portal image on the outputs it came from. KScreen
//! describes logical positions, while the PNG can use the largest scale.
use super::SelectorTile;
use glossa_core::ocr::Rect;
use image::{imageops, RgbaImage};
use serde_json::Value;

#[derive(Debug)]
struct Output {
    name: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    native: (u32, u32),
}

fn output(v: &Value) -> Option<Output> {
    let name = v["name"].as_str()?.to_owned();
    let x = i32::try_from(v["pos"]["x"].as_i64()?).ok()?;
    let y = i32::try_from(v["pos"]["y"].as_i64()?).ok()?;
    let scale = v["scale"].as_f64()?;
    if name.is_empty() || !(0.5..=8.0).contains(&scale) {
        return None;
    }
    let mode = v["modes"].as_array()?.iter().find(|m| m["id"] == v["currentModeId"])?;
    let mut w = u32::try_from(mode["size"]["width"].as_u64()?).ok()?;
    let mut h = u32::try_from(mode["size"]["height"].as_u64()?).ok()?;
    if matches!(v["rotation"].as_u64(), Some(2 | 8)) {
        std::mem::swap(&mut w, &mut h);
    }
    if w == 0 || h == 0 || w.max(h) > 32768 {
        return None;
    }
    Some(Output {
        name,
        x,
        y,
        width: (w as f64 / scale).round() as i32,
        height: (h as f64 / scale).round() as i32,
        native: (w, h),
    })
}

fn layout(config: &Value, size: (u32, u32)) -> Option<Vec<(Output, Rect)>> {
    let outputs = config["outputs"]
        .as_array()?
        .iter()
        .filter(|o| o["connected"] != false && o["enabled"] != false)
        .map(output)
        .collect::<Option<Vec<_>>>()?;
    if outputs.len() < 2 {
        return None;
    }
    let left = outputs.iter().map(|o| o.x).min()?;
    let top = outputs.iter().map(|o| o.y).min()?;
    let right = outputs.iter().map(|o| o.x.checked_add(o.width)).collect::<Option<Vec<_>>>()?.into_iter().max()?;
    let bottom = outputs.iter().map(|o| o.y.checked_add(o.height)).collect::<Option<Vec<_>>>()?.into_iter().max()?;
    let w = right.checked_sub(left)? as f64;
    let h = bottom.checked_sub(top)? as f64;
    let sx = size.0 as f64 / w;
    let sy = size.1 as f64 / h;
    // Allow rounding at a fractional edge, but never split a single-output
    // capture or a stale layout on the strength of the width alone.
    if !sx.is_finite() || !sy.is_finite() || (sx - sy).abs() * w.min(h) > 2.0 {
        return None;
    }
    let mut result = Vec::new();
    for o in outputs {
        let x = |p: i32| ((p - left) as f64 * sx).round() as f32;
        let y = |p: i32| ((p - top) as f64 * sy).round() as f32;
        let r = Rect::new(x(o.x), y(o.y), x(o.x + o.width) - x(o.x), y(o.y + o.height) - y(o.y));
        if r.is_empty()
            || result.iter().any(|(prev, b): &(Output, Rect)| prev.name == o.name || crate::screen::intersects(*b, r))
        {
            return None;
        }
        result.push((o, r));
    }
    Some(result)
}

pub(super) fn tiles(image: &RgbaImage) -> Option<Vec<SelectorTile>> {
    // This optional helper must not leave the selector waiting for a stalled KScreen service.
    let cmd = std::process::Command::new("timeout").args(["3s", "kscreen-doctor", "-j"]).output().ok()?;
    if !cmd.status.success() {
        return None;
    }
    let config = serde_json::from_slice(&cmd.stdout).ok()?;
    let layout = layout(&config, image.dimensions())?;
    Some(
        layout
            .into_iter()
            .map(|(o, bounds)| {
                let crop = imageops::crop_imm(
                    image,
                    bounds.x as u32,
                    bounds.y as u32,
                    bounds.width as u32,
                    bounds.height as u32,
                )
                .to_image();
                let preview = preview(crop, o.native);
                SelectorTile { connector: o.name, bounds, preview }
            })
            .collect(),
    )
}

// A 5:4 bilinear enlargement samples four original pixels at
// -0.1, 0.7, 1.5, 2.3 and 3.1. Invert the two edge pairs and the
// interior samples. The spare centre sample checks the filter assumption.
// Use this only for presentation, never for recognition or saved images.
fn restore_line(src: &[u8], dst: &mut [u8], stride: usize) {
    for (i, pixels) in dst.chunks_exact_mut(4 * stride).enumerate() {
        let j = i * 5 * stride;
        for c in 0..stride {
            let at = |k: usize| i32::from(src[k + c]);
            let a = at(j);
            let b = at(j + stride);
            let d = at(j + 3 * stride);
            let e = at(j + 4 * stride);
            let first = if j == 0 { a } else { (9 * a - at(j - stride) + 4) / 8 };
            let last = if j + 5 * stride == src.len() { e } else { (9 * e - at(j + 5 * stride) + 4) / 8 };
            let second = (10 * b - 3 * first + 3) / 7;
            let third = (10 * d - 3 * last + 3) / 7;
            let values = if (second + third - 2 * at(j + 2 * stride)).abs() <= 5 {
                [first, second, third, last]
            } else {
                [a, b, d, e]
            };
            for (p, v) in pixels.chunks_exact_mut(stride).zip(values) {
                p[c] = v.clamp(0, 255) as u8;
            }
        }
    }
}

fn preview(src: RgbaImage, (w, h): (u32, u32)) -> RgbaImage {
    if src.dimensions() == (w, h) || src.width() < w || src.height() < h {
        return src;
    }
    if w % 4 != 0 || h % 4 != 0 || src.dimensions() != (w / 4 * 5, h / 4 * 5) {
        return imageops::resize(&src, w, h, imageops::FilterType::CatmullRom);
    }
    let mut rows = RgbaImage::new(w, src.height());
    for (input, output) in
        src.as_raw().chunks_exact(src.width() as usize * 4).zip(rows.chunks_exact_mut(w as usize * 4))
    {
        restore_line(input, output, 4);
    }
    let mut out = RgbaImage::new(w, h);
    // Each vertical sample is an entire row rather than a single pixel.
    restore_line(&rows, &mut out, w as usize * 4);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn displays() -> Value {
        json!({"outputs":[
            {"name":"HDMI-A-2","priority":1,"scale":1,"pos":{"x":2048,"y":72},
             "currentModeId":"2","modes":[{"id":"2","size":{"width":1920,"height":1080}}]},
            {"name":"DP-6","priority":2,"scale":1.25,"pos":{"x":0,"y":0},
             "currentModeId":"1","modes":[{"id":"1","size":{"width":2560,"height":1440}}]},
            {"enabled":false}
        ]})
    }

    #[test]
    fn fractional_offset_and_reversed_priority() {
        let outputs = layout(&displays(), (4960, 1440)).unwrap();
        assert_eq!(outputs[0].1, Rect::new(2560., 90., 2400., 1350.));
        assert_eq!(outputs[1].1, Rect::new(0., 0., 2560., 1440.));
        assert!(layout(&displays(), (1920, 1080)).is_none());
    }

    #[test]
    fn negative_origin_and_logical_png() {
        let mut config = displays();
        config["outputs"][0]["pos"] = json!({"x":0,"y":0});
        config["outputs"][1]["pos"] = json!({"x":-2048,"y":-72});
        let outputs = layout(&config, (3968, 1152)).unwrap();
        assert_eq!(outputs[0].1, Rect::new(2048., 72., 1920., 1080.));
        config["outputs"][1]["pos"]["x"] = json!(-2000);
        assert!(layout(&config, (3920, 1152)).is_none());
    }

    #[test]
    fn thin_strokes_survive_fractional_portal_scaling() {
        let text = RgbaImage::from_fn(80, 48, |x, y| {
            let v = if x % 7 == 2 || y % 11 == 4 { 0 } else { 255 };
            image::Rgba([v, v, v, 255])
        });
        let png = imageops::resize(&text, 100, 60, imageops::FilterType::Triangle);
        let restored = preview(png, text.dimensions());
        let worst = text.iter().zip(restored.iter()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(worst <= 3, "worst error: {worst}");
        assert_eq!(preview(text.clone(), text.dimensions()), text);
    }
}
