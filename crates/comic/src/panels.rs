//! Drawing a page one panel at a time. A long page prompt overwhelms a
//! small or distilled model: it copies its references and forgets the
//! scenes. One panel is a short prompt with only that panel's cast, drawn
//! at the panel's own shape; the crate then lays the panels into the page
//! grid, rules the borders, and letters the result.

use crate::video::panel_rects;
use image::{Rgba, RgbaImage, imageops::FilterType};
use std::io::Cursor;

/// The sizes the image API accepts; a panel takes the nearest shape.
const API_SIZES: [(u32, u32); 3] = [(1024, 1024), (1536, 1024), (1024, 1536)];

/// The pixel size to paint a panel at. `free` backends take any multiple of
/// 16 near `pixels` in area at the panel's aspect; otherwise the nearest of
/// the API's fixed sizes, to be cropped to fit.
pub fn panel_size(rect: (f64, f64), pixels: u32, free: bool) -> (u32, u32) {
    let aspect = rect.0 / rect.1;
    if !free {
        return *API_SIZES.iter().min_by(|a, b| {
            let d = |s: &(u32, u32)| ((s.0 as f64 / s.1 as f64).ln() - aspect.ln()).abs();
            d(a).partial_cmp(&d(b)).unwrap()
        }).unwrap();
    }
    let h = (pixels as f64 / aspect).sqrt();
    let snap = |v: f64| ((v / 16.0).round() as u32).max(16) * 16;
    (snap(h * aspect), snap(h))
}

/// Lay painted panels into the page grid: white page, each panel scaled to
/// fill its frame (cropping any overhang evenly), a black rule around each.
/// Returns the page as an image; a missing panel leaves its frame white.
pub fn compose(size: (u32, u32), rows: &[usize], panels: &[Option<Vec<u8>>]) -> Result<RgbaImage, String> {
    let mut page = RgbaImage::from_pixel(size.0, size.1, Rgba([255, 255, 255, 255]));
    let rule = ((size.0 as f64 / 1024.0) * 3.0).round().max(2.0) as i64;
    for (k, &(x, y, w, h)) in panel_rects(size, rows).iter().enumerate() {
        let (x, y, w, h) = (x.round() as i64, y.round() as i64, w.round() as u32, h.round() as u32);
        if let Some(Some(bytes)) = panels.get(k) {
            let art = image::load_from_memory(bytes).map_err(|e| format!("panel {}: {e}", k + 1))?;
            let fitted = art.resize_to_fill(w, h, FilterType::Lanczos3).to_rgba8();
            image::imageops::replace(&mut page, &fitted, x, y);
        }
        for py in y..y + h as i64 {
            for px in x..x + w as i64 {
                let edge = (px - x).min(py - y).min(x + w as i64 - 1 - px).min(y + h as i64 - 1 - py);
                if edge < rule && px >= 0 && py >= 0 && (px as u32) < size.0 && (py as u32) < size.1 { page.put_pixel(px as u32, py as u32, Rgba([10, 10, 10, 255])); }
            }
        }
    }
    Ok(page)
}

pub fn to_webp(img: RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::WebP).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, c: [u8; 3]) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(RgbaImage::from_pixel(w, h, Rgba([c[0], c[1], c[2], 255]))).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_panel_is_painted_at_its_own_shape() {
        let (w, h) = panel_size((992.0, 744.0), 1_048_576, true);
        assert!(w % 16 == 0 && h % 16 == 0);
        assert!(((w as f64 / h as f64) - 992.0 / 744.0).abs() < 0.03, "{w}x{h}");
        assert!((w * h) as f64 > 0.9e6 && ((w * h) as f64) < 1.2e6);
        assert_eq!(panel_size((992.0, 744.0), 0, false), (1536, 1024));
        assert_eq!(panel_size((488.0, 744.0), 0, false), (1024, 1536));
        assert_eq!(panel_size((500.0, 480.0), 0, false), (1024, 1024));
    }

    #[test]
    fn panels_land_in_their_frames_with_a_rule_and_white_gutters() {
        let rows = [1, 2];
        let panels = vec![Some(png(64, 48, [200, 0, 0])), Some(png(32, 48, [0, 200, 0])), None];
        let page = compose((1024, 1536), &rows, &panels).unwrap();
        let rects = panel_rects((1024, 1536), &rows);
        let mid = |r: (f64, f64, f64, f64)| page.get_pixel((r.0 + r.2 / 2.0) as u32, (r.1 + r.3 / 2.0) as u32).0;
        assert_eq!(mid(rects[0]), [200, 0, 0, 255]);
        assert_eq!(mid(rects[1]), [0, 200, 0, 255]);
        assert_eq!(mid(rects[2]), [255, 255, 255, 255], "a missing panel stays white");
        assert_eq!(page.get_pixel(rects[0].0 as u32 + 1, rects[0].1 as u32 + 1).0, [10, 10, 10, 255], "ruled");
        assert_eq!(page.get_pixel(4, 4).0, [255, 255, 255, 255], "gutter");
    }
}
