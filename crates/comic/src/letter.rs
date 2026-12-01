//! Lettering set by the crate, not the painter. An open model garbles
//! words; here every caption, bubble and cover title is typeset exactly as
//! the script wrote it, onto art that was painted with no text at all.
//!
//! Captions sit top-left in their panel, pale yellow with a black rule.
//! Bubbles alternate right and left down the panel, or go where the script
//! says (`at: [x, y]`, the bubble's centre as fractions of the panel).
//! Covers get the title across the top, the subtitle under it and the badge
//! bottom-right. The fonts are bundled and openly licensed (SIL OFL):
//! Comic Neue Bold Italic for words, Bangers for titles.

use crate::{Page, page_rows, video::panel_rects};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use image::RgbaImage;
use std::io::Cursor;

const WORDS: &[u8] = include_bytes!("../fonts/ComicNeue-BoldItalic.ttf");
const TITLES: &[u8] = include_bytes!("../fonts/Bangers-Regular.ttf");

const BLACK: [u8; 3] = [12, 12, 12];
const WHITE: [u8; 3] = [255, 255, 255];
const CAPTION: [u8; 3] = [247, 232, 148];
const CREAM: [u8; 3] = [246, 236, 208];
const BADGE: [u8; 3] = [156, 42, 42];
const GOLD: [u8; 3] = [214, 170, 60];

fn blend(img: &mut RgbaImage, x: i32, y: i32, c: [u8; 3], a: f32) {
    if a <= 0.0 || x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 { return; }
    let p = img.get_pixel_mut(x as u32, y as u32);
    let a = a.min(1.0);
    for k in 0..3 { p.0[k] = (p.0[k] as f32 * (1.0 - a) + c[k] as f32 * a).round() as u8; }
    p.0[3] = 255;
}

/// Fill a shape given by a signed distance (negative inside), with a rule
/// of `border` pixels just inside its edge. Antialiased at both edges.
fn shape(img: &mut RgbaImage, bbox: (f32, f32, f32, f32), sdf: &dyn Fn(f32, f32) -> f32, border: f32, fill: [u8; 3], line: [u8; 3]) {
    let (x0, y0, x1, y1) = (bbox.0.floor() as i32 - 1, bbox.1.floor() as i32 - 1, bbox.2.ceil() as i32 + 1, bbox.3.ceil() as i32 + 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = sdf(x as f32 + 0.5, y as f32 + 0.5);
            let outer = (0.5 - d).clamp(0.0, 1.0);
            if outer <= 0.0 { continue; }
            let inner = (0.5 - (d + border)).clamp(0.0, 1.0);
            let c = [0, 1, 2].map(|k| (line[k] as f32 * (1.0 - inner) + fill[k] as f32 * inner).round() as u8);
            blend(img, x, y, c, outer);
        }
    }
}

fn sd_round_rect(px: f32, py: f32, r: (f32, f32, f32, f32), radius: f32) -> f32 {
    let (cx, cy) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    let (qx, qy) = ((px - cx).abs() - (r.2 / 2.0 - radius), (py - cy).abs() - (r.3 / 2.0 - radius));
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius
}

fn sd_triangle(px: f32, py: f32, t: [(f32, f32); 3]) -> f32 {
    let s = { let (e0, e2) = ((t[1].0 - t[0].0, t[1].1 - t[0].1), (t[0].0 - t[2].0, t[0].1 - t[2].1)); (e0.0 * e2.1 - e0.1 * e2.0).signum() };
    let (mut d2, mut side) = (f32::MAX, f32::MAX);
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let (ex, ey, vx, vy) = (b.0 - a.0, b.1 - a.1, px - a.0, py - a.1);
        let h = ((vx * ex + vy * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        let (qx, qy) = (vx - ex * h, vy - ey * h);
        d2 = d2.min(qx * qx + qy * qy);
        side = side.min(s * (vx * ey - vy * ex));
    }
    -d2.sqrt() * side.signum()
}

/// How busy the art is under a rectangle: mean luminance gradient. Faces,
/// hands and props are busy; sky, wall and shadow are quiet.
fn busyness(img: &RgbaImage, r: (f32, f32, f32, f32)) -> f32 {
    let luma = |x: u32, y: u32| { let p = img.get_pixel(x.min(img.width() - 1), y.min(img.height() - 1)).0; 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32 };
    let (x0, y0, x1, y1) = (r.0.max(0.0) as u32, r.1.max(0.0) as u32, (r.0 + r.2) as u32, (r.1 + r.3) as u32);
    let (mut sum, mut n) = (0.0, 0u32);
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let c = luma(x, y);
            sum += (luma(x + 2, y) - c).abs() + (luma(x, y + 2) - c).abs();
            n += 1;
            x += 2;
        }
        y += 2;
    }
    if n == 0 { 0.0 } else { sum / n as f32 }
}

struct Type<'a> { font: FontRef<'a>, px: f32 }

impl Type<'_> {
    fn width(&self, s: &str) -> f32 {
        let sf = self.font.as_scaled(PxScale::from(self.px));
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let id = self.font.glyph_id(ch);
            if let Some(p) = prev { w += sf.kern(p, id); }
            w += sf.h_advance(id);
            prev = Some(id);
        }
        w
    }
    fn line_height(&self) -> f32 { self.px * 1.08 }
    /// Greedy wrap to `max` pixels; a word longer than the line stands alone.
    fn wrap(&self, s: &str, max: f32) -> Vec<String> {
        let mut lines: Vec<String> = vec![];
        let mut cur = String::new();
        for word in s.split_whitespace() {
            let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if cur.is_empty() || self.width(&trial) <= max { cur = trial; } else { lines.push(std::mem::replace(&mut cur, word.to_string())); }
        }
        if !cur.is_empty() { lines.push(cur); }
        lines
    }
    fn block(&self, lines: &[String]) -> (f32, f32) {
        (lines.iter().map(|l| self.width(l)).fold(0.0, f32::max), lines.len() as f32 * self.line_height())
    }
    /// Draw one line with its left edge at `x` and the top of its line box at `y`.
    fn draw(&self, img: &mut RgbaImage, s: &str, x: f32, y: f32, colour: [u8; 3]) {
        let sf = self.font.as_scaled(PxScale::from(self.px));
        // Uppercase lettering: centre the capitals in the line box.
        let baseline = y + (self.line_height() + sf.ascent() * 0.72) / 2.0;
        let mut cx = x;
        let mut prev = None;
        for ch in s.chars() {
            let id = self.font.glyph_id(ch);
            if let Some(p) = prev { cx += sf.kern(p, id); }
            if let Some(o) = self.font.outline_glyph(id.with_scale_and_position(self.px, point(cx, baseline))) {
                let b = o.px_bounds();
                o.draw(|gx, gy, c| blend(img, b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, colour, c));
            }
            cx += sf.h_advance(id);
            prev = Some(id);
        }
    }
    /// Lines with a dark stroke behind them, for lettering over art.
    fn draw_stroked(&self, img: &mut RgbaImage, s: &str, x: f32, y: f32, colour: [u8; 3], stroke: f32) {
        let steps = 20;
        for k in 0..steps {
            let a = k as f32 / steps as f32 * std::f32::consts::TAU;
            self.draw(img, s, x + a.cos() * stroke, y + a.sin() * stroke, BLACK);
        }
        self.draw(img, s, x + stroke * 0.9, y + stroke * 1.3, BLACK);
        self.draw(img, s, x, y, colour);
    }
}

/// The largest size, from `start` down to `floor`, at which `text` wrapped
/// to `max_w` is no taller than `max_h`.
fn fit<'a>(font: &FontRef<'a>, text: &str, start: f32, floor: f32, max_w: f32, max_h: f32) -> (Type<'a>, Vec<String>) {
    let mut px = start;
    loop {
        let t = Type { font: font.clone(), px };
        let lines = t.wrap(text, max_w);
        let (w, h) = t.block(&lines);
        if (h <= max_h && w <= max_w) || px <= floor { return (t, lines); }
        px = (px - 1.0).max(floor);
    }
}

/// Where everything on a page went: for tests, and for anyone who wants to
/// check a face is not under a box.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed { pub kind: &'static str, pub panel: usize, pub rect: (f32, f32, f32, f32), pub lines: Vec<String> }

/// Typeset a page's words onto its art.
pub fn letter_image(img: &mut RgbaImage, page: &Page) -> Result<Vec<Placed>, String> {
    let words = FontRef::try_from_slice(WORDS).map_err(|e| e.to_string())?;
    let titles = FontRef::try_from_slice(TITLES).map_err(|e| e.to_string())?;
    let (pw, ph) = (img.width() as f32, img.height() as f32);
    let u = pw / 1024.0;
    let mut placed = vec![];
    if page.cover {
        let mut y = ph * 0.045;
        if let Some(title) = page.title.as_deref().filter(|t| !t.trim().is_empty()) {
            let (t, lines) = fit(&titles, &title.to_uppercase(), 150.0 * u, 60.0 * u, pw * 0.88, ph * 0.26);
            let top = y;
            for l in &lines {
                t.draw_stroked(img, l, (pw - t.width(l)) / 2.0, y, CREAM, 7.0 * u);
                y += t.line_height();
            }
            placed.push(Placed { kind: "title", panel: 0, rect: (pw * 0.06, top, pw * 0.88, y - top), lines });
            y += 10.0 * u;
        }
        if let Some(sub) = page.subtitle.as_deref().filter(|t| !t.trim().is_empty()) {
            let (t, lines) = fit(&words, &sub.to_uppercase(), 40.0 * u, 18.0 * u, pw * 0.8, ph * 0.1);
            let top = y;
            for l in &lines {
                t.draw_stroked(img, l, (pw - t.width(l)) / 2.0, y, WHITE, 3.5 * u);
                y += t.line_height();
            }
            placed.push(Placed { kind: "subtitle", panel: 0, rect: (pw * 0.1, top, pw * 0.8, y - top), lines });
        }
        if let Some(badge) = page.badge.as_deref().filter(|t| !t.trim().is_empty()) {
            let r = 92.0 * u;
            let (cx, cy) = (pw - r - 34.0 * u, ph - r - 34.0 * u);
            shape(img, (cx - r, cy - r, cx + r, cy + r), &|x, y| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r, 4.0 * u, GOLD, BLACK);
            let inner = r - 9.0 * u;
            shape(img, (cx - inner, cy - inner, cx + inner, cy + inner), &|x, y| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - inner, 3.0 * u, BADGE, BLACK);
            let (t, lines) = fit(&words, &badge.to_uppercase(), 30.0 * u, 13.0 * u, inner * 1.5, inner * 1.3);
            let (_, bh) = t.block(&lines);
            let mut ty = cy - bh / 2.0;
            for l in &lines { t.draw(img, l, cx - t.width(l) / 2.0, ty, WHITE); ty += t.line_height(); }
            placed.push(Placed { kind: "badge", panel: 0, rect: (cx - r, cy - r, 2.0 * r, 2.0 * r), lines });
        }
        return Ok(placed);
    }
    let rects = panel_rects((img.width(), img.height()), &page_rows(page));
    let (margin, pad, rule, gap) = (11.0 * u, 9.0 * u, 3.0 * u, 10.0 * u);
    for (k, panel) in page.panels.iter().enumerate() {
        let Some(&(x, y, w, h)) = rects.get(k) else { break };
        let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
        let mut caption_box: Option<(f32, f32, f32, f32)> = None;
        if let Some(cap) = panel.caption.as_deref().filter(|c| !c.trim().is_empty()) {
            let max_w = (if w > pw * 0.6 { w * 0.64 } else { w * 0.9 }) - 2.0 * pad;
            let (t, lines) = fit(&words, &cap.to_uppercase(), 24.0 * u, 13.0 * u, max_w, h * 0.36 - 2.0 * pad);
            let (tw, th) = t.block(&lines);
            // The quietest corner wins; top-left is home, so it wins ties and near-ties.
            let (bw, bh) = (tw + 2.0 * pad, th + 2.0 * pad);
            let corners = [(x + margin, y + margin, 1.0), (x + w - margin - bw, y + margin, 1.15), (x + margin, y + h - margin - bh, 1.25), (x + w - margin - bw, y + h - margin - bh, 1.3)];
            let (cx, cy, _) = corners.iter().map(|&(cx, cy, bias)| (cx, cy, (busyness(img, (cx, cy, bw, bh)) + 1.0) * bias)).min_by(|a, b| a.2.partial_cmp(&b.2).unwrap()).unwrap();
            let r = (cx, cy, bw, bh);
            shape(img, (r.0, r.1, r.0 + r.2, r.1 + r.3), &|px, py| sd_round_rect(px, py, r, 1.5 * u), rule, CAPTION, BLACK);
            let mut ty = r.1 + pad;
            for l in &lines { t.draw(img, l, r.0 + pad, ty, BLACK); ty += t.line_height(); }
            placed.push(Placed { kind: "caption", panel: k, rect: r, lines });
            caption_box = Some(r);
        }
        let start = y + margin;
        let (mut left_y, mut right_y) = (start, start);
        // A bubble that would land on the caption drops below it.
        let clear = |bx: f32, by: f32, bw: f32, bh: f32| match caption_box {
            Some(c) if bx < c.0 + c.2 + gap && c.0 < bx + bw + gap && by < c.1 + c.3 + gap && c.1 < by + bh + gap && c.1 + c.3 + gap + bh < y + h - margin => c.1 + c.3 + gap,
            _ => by,
        };
        for (i, line) in panel.say.iter().enumerate() {
            if line.text.trim().is_empty() { continue; }
            let max_w = (w * 0.5).min(340.0 * u).max(150.0 * u).min(w - 2.0 * margin) - 2.0 * pad * 1.6;
            let (t, lines) = fit(&words, &line.text.to_uppercase(), 23.0 * u, 13.0 * u, max_w, h * 0.3);
            let (tw, th) = t.block(&lines);
            let (bw, bh) = ((tw + 2.0 * pad * 1.6).max(th + 2.0 * pad).max(84.0 * u), (th + 2.0 * pad * 1.2).max(52.0 * u));
            let tail = 24.0 * u;
            let on_right = i % 2 == 0;
            let (bx, by) = match line.at {
                Some([fx, fy]) => ((x + fx.clamp(0.0, 1.0) * w - bw / 2.0).clamp(x + margin, x + w - margin - bw), (y + fy.clamp(0.0, 1.0) * h - bh / 2.0).clamp(y + margin, y + h - margin - bh - tail)),
                None if on_right => {
                    let bx = x + w - margin - bw;
                    let by = clear(bx, right_y, bw, bh + tail);
                    right_y = by + bh + tail + gap;
                    (bx, by)
                }
                None => { let by = clear(x + margin, left_y, bw, bh + tail); left_y = by + bh + tail + gap; (x + margin, by) }
            };
            let by = by.min(y + h - margin - bh - tail).max(y + margin);
            let r = (bx, by, bw, bh);
            let radius = (bh / 2.0).min(30.0 * u);
            // The tail leaves the bottom edge and leans toward the middle of the panel.
            let toward = if bx + bw / 2.0 > x + w / 2.0 { -1.0 } else { 1.0 };
            let root = bx + bw / 2.0 + toward * bw * 0.12;
            let tri = [(root - 9.0 * u, by + bh - rule * 1.5), (root + 9.0 * u, by + bh - rule * 1.5), (root + toward * 16.0 * u, by + bh + tail)];
            shape(img, (bx, by, bx + bw, by + bh + tail), &|px, py| sd_round_rect(px, py, r, radius).min(sd_triangle(px, py, tri)), rule, WHITE, BLACK);
            let mut ty = by + (bh - th) / 2.0;
            for l in &lines { t.draw(img, l, bx + (bw - t.width(l)) / 2.0, ty, BLACK); ty += t.line_height(); }
            placed.push(Placed { kind: "bubble", panel: k, rect: r, lines });
        }
    }
    Ok(placed)
}

/// Typeset onto an encoded image (WebP, PNG or JPEG); returns lossless WebP.
pub fn letter(art: &[u8], page: &Page) -> Result<Vec<u8>, String> {
    let mut img = image::load_from_memory(art).map_err(|e| format!("art: {e}"))?.to_rgba8();
    letter_image(&mut img, page)?;
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::WebP).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, Panel};

    fn panel(caption: Option<&str>, say: &[(&str, Option<[f32; 2]>)]) -> Panel {
        Panel { scene: "x".into(), cast: vec![], caption: caption.map(String::from), say: say.iter().map(|(t, at)| Line { who: "a".into(), text: t.to_string(), at: *at }).collect() }
    }
    fn page(panels: Vec<Panel>) -> Page {
        Page { cover: false, back: false, title: None, subtitle: None, badge: None, scene: None, cast: vec![], rows: vec![], panels, continuity: None }
    }
    fn inside(a: (f32, f32, f32, f32), b: (f64, f64, f64, f64)) -> bool {
        a.0 >= b.0 as f32 && a.1 >= b.1 as f32 && a.0 + a.2 <= (b.0 + b.2) as f32 + 0.5 && a.1 + a.3 <= (b.1 + b.3) as f32 + 0.5
    }
    fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    #[test]
    fn every_word_is_set_uppercase_inside_its_own_panel() {
        let p = page(vec![
            panel(Some("Beyond the bridge stood Shellthorn Hollow, a riotous village built into a colossal hollow stump."), &[]),
            panel(Some("At a shrine you met Sparkly."), &[("Three riddles, or no passage!", None), ("...", None)]),
            panel(None, &[("Fine.", None)]),
        ]);
        let mut img = RgbaImage::from_pixel(1024, 1536, image::Rgba([90, 60, 120, 255]));
        let placed = letter_image(&mut img, &p).unwrap();
        let rects = panel_rects((1024, 1536), &page_rows(&p));
        assert_eq!(placed.len(), 5);
        for pl in &placed { assert!(inside(pl.rect, rects[pl.panel]), "{pl:?} leaves its panel"); }
        let set: String = placed[0].lines.join(" ");
        assert_eq!(set, "BEYOND THE BRIDGE STOOD SHELLTHORN HOLLOW, A RIOTOUS VILLAGE BUILT INTO A COLOSSAL HOLLOW STUMP.");
        // The caption box really is on the page: pale yellow just inside its rule.
        let c = placed[0].rect;
        let px = img.get_pixel((c.0 + 5.0) as u32, (c.1 + 5.0) as u32).0;
        assert_eq!([px[0], px[1], px[2]], CAPTION);
    }

    #[test]
    fn a_caption_moves_off_a_busy_corner_to_a_quiet_one() {
        let p = page(vec![panel(Some("At a shrine you met Sparkly."), &[])]);
        let mut img = RgbaImage::from_pixel(1024, 1536, image::Rgba([40, 40, 80, 255]));
        // A "face" of hard detail in the top-left; the rest is flat.
        for y in 0..400 { for x in 0..600 { if (x / 3 + y / 3) % 2 == 0 { img.put_pixel(x, y, image::Rgba([230, 200, 180, 255])); } } }
        let placed = letter_image(&mut img, &p).unwrap();
        assert!(placed[0].rect.0 > 512.0 && placed[0].rect.1 < 100.0, "expected top-right, got {:?}", placed[0].rect);
    }

    #[test]
    fn bubbles_avoid_the_caption_and_each_other() {
        let p = page(vec![panel(Some("A long caption that runs most of the way across this narrow panel for certain."), &[("One!", None), ("Two, and a few more words here.", None), ("Three?", None)]), panel(None, &[])]);
        let mut img = RgbaImage::from_pixel(1024, 1536, image::Rgba([0, 0, 0, 255]));
        let placed = letter_image(&mut img, &page(vec![p.panels[0].clone(), p.panels[1].clone(), p.panels[1].clone(), p.panels[1].clone()])).unwrap();
        for (i, a) in placed.iter().enumerate() { for b in &placed[i + 1..] { assert!(!overlap(a.rect, b.rect), "{a:?} overlaps {b:?}"); } }
    }

    #[test]
    fn a_bubble_goes_where_the_script_says() {
        let p = page(vec![panel(None, &[("Here.", Some([0.5, 0.5]))])]);
        let mut img = RgbaImage::from_pixel(1024, 1536, image::Rgba([0, 0, 0, 255]));
        let placed = letter_image(&mut img, &p).unwrap();
        let r = placed[0].rect;
        assert!(((r.0 + r.2 / 2.0) - 512.0).abs() < 2.0 && ((r.1 + r.3 / 2.0) - 768.0).abs() < 2.0, "{r:?}");
    }

    #[test]
    fn a_cover_gets_its_title_subtitle_and_badge() {
        let cover = Page { cover: true, title: Some("The Afterdark".into()), subtitle: Some("Episode II: The Grand Slime".into()), badge: Some("No. 2".into()), ..page(vec![]) };
        let mut img = RgbaImage::from_pixel(1024, 1536, image::Rgba([30, 30, 60, 255]));
        let placed = letter_image(&mut img, &cover).unwrap();
        assert_eq!(placed.iter().map(|p| p.kind).collect::<Vec<_>>(), ["title", "subtitle", "badge"]);
        assert_eq!(placed[0].lines.join(" "), "THE AFTERDARK");
        assert!(placed[0].rect.1 + placed[0].rect.3 < 1536.0 * 0.4);
    }

    #[test]
    fn a_long_caption_shrinks_rather_than_swallowing_the_panel() {
        let long = "word ".repeat(120);
        let p = page(vec![panel(Some(&long), &[]), panel(None, &[]), panel(None, &[])]);
        let mut img = RgbaImage::from_pixel(1024, 1536, image::Rgba([0, 0, 0, 255]));
        let placed = letter_image(&mut img, &p).unwrap();
        let rects = panel_rects((1024, 1536), &page_rows(&p));
        assert!(inside(placed[0].rect, rects[0]));
    }
}
