//! Print: an imposed PDF of a drawn book, ready for a duplex printer and a
//! booklet maker, or a reading-order PDF for a print shop that imposes its
//! own. Hand-written PDF: each page is one JPEG XObject, so the only image
//! work is decoding the WebP pages and re-encoding them.

use crate::Book;
use std::path::Path;

/// Paper sheet, always landscape, two book pages side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet { Tabloid, Letter }

impl Sheet {
    pub fn parse(s: &str) -> Option<Sheet> {
        match s.to_ascii_lowercase().as_str() {
            "tabloid" | "11x17" | "ledger" => Some(Sheet::Tabloid),
            "letter" | "8.5x11" => Some(Sheet::Letter),
            _ => None,
        }
    }
    /// Sheet size in points, landscape.
    pub fn size(self) -> (f64, f64) {
        match self { Sheet::Tabloid => (17.0 * 72.0, 11.0 * 72.0), Sheet::Letter => (11.0 * 72.0, 8.5 * 72.0) }
    }
    /// One book page's trim box in points: the standard US comic on
    /// tabloid; on letter, a digest page a quarter inch inside the half
    /// sheet all round, so a home printer's unprintable edge clips nothing
    /// and the fold has a little room.
    pub fn trim(self) -> (f64, f64) {
        match self { Sheet::Tabloid => (6.625 * 72.0, 10.25 * 72.0), Sheet::Letter => (5.25 * 72.0, 8.0 * 72.0) }
    }
    /// Crop marks only make sense when the trim is smaller than half the sheet.
    pub fn marks(self) -> bool { matches!(self, Sheet::Tabloid) }
    pub fn name(self) -> &'static str { match self { Sheet::Tabloid => "tabloid", Sheet::Letter => "letter" } }
}

#[derive(Debug, Clone)]
pub struct PrintOptions {
    pub sheet: Sheet,
    /// Reading order, one trim-size page per PDF page (what a print shop
    /// wants), instead of saddle-stitch sheets.
    pub reading: bool,
    /// Scale the art to cover the trim box (cropping the long edges)
    /// instead of fitting inside it with a hairline of white.
    pub fill: bool,
    /// Reading order only: add an eighth of an inch of bleed on every
    /// side, the art scaled to cover it, and a TrimBox at the trim. What
    /// a print shop asks for.
    pub bleed: bool,
    pub jpeg_quality: u8,
}

impl Default for PrintOptions {
    fn default() -> Self { PrintOptions { sheet: Sheet::Tabloid, reading: false, fill: false, bleed: false, jpeg_quality: 90 } }
}

/// An eighth of an inch, in points.
const BLEED: f64 = 9.0;

/// Saddle-stitch imposition for `n` pages (1-based page numbers, padded to
/// a multiple of four with `None`). Each entry is one side of one sheet:
/// `(left, right)`; sides alternate front, back, front, back. Printed
/// duplex with a short-edge flip, folded in the middle, the pages read
/// in order. With `back_cover`, the blanks go before the last page so it
/// stays on the outside.
pub fn saddle_order(n: usize, back_cover: bool) -> Vec<(Option<usize>, Option<usize>)> {
    let total = (n + 3) / 4 * 4;
    let page = |p: usize| -> Option<usize> {
        if back_cover && total > n {
            if p == n { return None; }
            if p == total { return Some(n); }
        }
        (p <= n).then_some(p)
    };
    let mut sides = Vec::with_capacity(total / 2);
    for i in 0..total / 4 {
        sides.push((page(total - 2 * i), page(1 + 2 * i)));
        sides.push((page(2 + 2 * i), page(total - 1 - 2 * i)));
    }
    sides
}

/// Decode a WebP (or PNG, or JPEG) page and re-encode it as a baseline
/// JPEG for a DCTDecode stream.
fn page_jpeg(bytes: &[u8], quality: u8) -> Result<(u32, u32, Vec<u8>), String> {
    use image::ImageEncoder;
    let img = image::load_from_memory(bytes).map_err(|e| format!("decode: {e}"))?.to_rgb8();
    let (w, h) = img.dimensions();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("encode: {e}"))?;
    Ok((w, h, out))
}

fn esc(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii() && !c.is_ascii_control()).map(|c| match c { '(' | ')' | '\\' => format!("\\{c}"), _ => c.to_string() }).collect()
}

struct Pdf { objects: Vec<Vec<u8>> }

impl Pdf {
    fn add(&mut self, body: Vec<u8>) -> usize { self.objects.push(body); self.objects.len() }
    fn add_str(&mut self, body: String) -> usize { self.add(body.into_bytes()) }
    fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut b = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        b.extend_from_slice(data);
        b.extend_from_slice(b"\nendstream");
        self.add(b)
    }
    fn finish(self, root: usize, info: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(self.objects.len());
        for (i, body) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1).as_bytes());
        for o in offsets { out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes()); }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n", self.objects.len() + 1).as_bytes());
        out
    }
}

/// Content-stream operators that draw image `name` (w×h pixels) into the
/// trim box at (x, y), fitted or filled.
fn place(name: &str, (iw, ih): (u32, u32), (tw, th): (f64, f64), x: f64, y: f64, fill: bool) -> String {
    let ratio = iw as f64 / ih as f64;
    let (w, h) = if (tw / th > ratio) == fill { (tw, tw / ratio) } else { (th * ratio, th) };
    let (dx, dy) = ((tw - w) / 2.0, (th - h) / 2.0);
    format!("q {x:.2} {y:.2} {tw:.2} {th:.2} re W n {w:.2} 0 0 {h:.2} {:.2} {:.2} cm /{name} Do Q\n", x + dx, y + dy)
}

/// Crop marks around a trim box: 0.125in gap, 0.2in long, hairline.
fn crop_marks((tw, th): (f64, f64), x: f64, y: f64) -> String {
    let (gap, len) = (9.0, 14.4);
    let mut s = String::from("q 0 G 0.25 w\n");
    for (cx, cy, sx, sy) in [(x, y, -1.0, -1.0), (x + tw, y, 1.0, -1.0), (x, y + th, -1.0, 1.0), (x + tw, y + th, 1.0, 1.0)] {
        s += &format!("{:.2} {cy:.2} m {:.2} {cy:.2} l S\n", cx + sx * gap, cx + sx * (gap + len));
        s += &format!("{cx:.2} {:.2} m {cx:.2} {:.2} l S\n", cy + sy * gap, cy + sy * (gap + len));
    }
    s + "Q\n"
}

/// Build the PDF for `book`, whose pages live in `dir`. Returns the bytes
/// and a one-line description of what was imposed.
pub fn print_book(dir: &Path, book: &Book, opts: &PrintOptions) -> Result<(Vec<u8>, String), String> {
    let missing: Vec<String> = book.pages.iter().filter(|p| !p.drawn).map(|p| p.file.clone()).collect();
    if !missing.is_empty() { return Err(format!("{} page(s) not drawn yet: {}", missing.len(), missing.join(", "))); }
    if book.pages.is_empty() { return Err("the book has no pages".into()); }

    let mut pdf = Pdf { objects: vec![] };
    // Images first: one XObject per book page.
    let mut images = Vec::with_capacity(book.pages.len());
    for p in &book.pages {
        let bytes = std::fs::read(dir.join(&p.file)).map_err(|e| format!("{}: {e}", p.file))?;
        let (w, h, jpeg) = page_jpeg(&bytes, opts.jpeg_quality).map_err(|e| format!("{}: {e}", p.file))?;
        let id = pdf.stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"), &jpeg);
        images.push((id, (w, h)));
    }
    let font = pdf.add_str("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    let title = match book.issue { Some(i) => format!("{} #{i}", book.title), None => book.title.clone() };
    let trim = opts.sheet.trim();

    // Each PDF page: a media box, a content stream, the images it uses.
    let mut page_specs: Vec<((f64, f64), String, Vec<usize>, Option<[f64; 4]>)> = vec![];
    let summary;
    if opts.reading {
        let b = if opts.bleed { BLEED } else { 0.0 };
        let page = (trim.0 + 2.0 * b, trim.1 + 2.0 * b);
        for (i, (_, dims)) in images.iter().enumerate() {
            let content = place(&format!("Im{}", i + 1), *dims, page, 0.0, 0.0, opts.fill || opts.bleed);
            let trimbox = opts.bleed.then(|| [b, b, b + trim.0, b + trim.1]);
            page_specs.push((page, content, vec![i], trimbox));
        }
        summary = format!("{} pages in reading order at {:.3}x{:.2} in{}", images.len(), trim.0 / 72.0, trim.1 / 72.0,
            if opts.bleed { " plus 0.125 in bleed" } else { "" });
    } else {
        let back_cover = book.pages.last().is_some_and(|p| p.back);
        let sides = saddle_order(images.len(), back_cover);
        let (sw, sh) = opts.sheet.size();
        let x0 = (sw - 2.0 * trim.0) / 2.0;
        let y0 = (sh - trim.1) / 2.0;
        for (s, (left, right)) in sides.iter().enumerate() {
            let mut content = String::new();
            let mut used = vec![];
            for (slot, page) in [(0, left), (1, right)] {
                let x = x0 + slot as f64 * trim.0;
                if let Some(p) = page {
                    content += &place(&format!("Im{p}"), images[p - 1].1, trim, x, y0, opts.fill);
                    used.push(p - 1);
                }
                if opts.sheet.marks() { content += &crop_marks(trim, x, y0); }
            }
            let side = if s % 2 == 0 { "front" } else { "back" };
            let num = |p: &Option<usize>| p.map(|p| p.to_string()).unwrap_or_else(|| "blank".into());
            let slug = format!("{} - sheet {} {} - {} | {}", esc(&title), s / 2 + 1, side, num(left), num(right));
            content += &format!("BT /F1 7 Tf {:.2} {:.2} Td ({slug}) Tj ET\n", x0, (y0 - 7.0).max(4.0) / 2.0);
            page_specs.push(((sw, sh), content, used, None));
        }
        let blanks = sides.len() * 2 - images.len();
        summary = format!("{} pages on {} {} sheets ({} sides, {} blank), duplex short-edge flip, fold in the middle",
            images.len(), sides.len() / 2, opts.sheet.name(), sides.len(), blanks);
    }

    let pages_id = pdf.objects.len() + 1 + page_specs.len() * 2;
    let mut kids = vec![];
    for ((w, h), content, used, trimbox) in &page_specs {
        let c = pdf.stream("", content.as_bytes());
        let xo: String = used.iter().map(|i| format!("/Im{} {} 0 R ", i + 1, images[*i].0)).collect();
        let tb = trimbox.map(|t| format!(" /TrimBox [{:.2} {:.2} {:.2} {:.2}] /BleedBox [0 0 {w:.2} {h:.2}]", t[0], t[1], t[2], t[3])).unwrap_or_default();
        let p = pdf.add_str(format!("<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {w:.2} {h:.2}]{tb} /Resources << /XObject << {xo}>> /Font << /F1 {font} 0 R >> >> /Contents {c} 0 R >>"));
        kids.push(format!("{p} 0 R"));
    }
    let pages = pdf.add_str(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), kids.len()));
    debug_assert_eq!(pages, pages_id);
    let duplex = if opts.reading { "/Simplex" } else { "/DuplexFlipShortEdge" };
    let root = pdf.add_str(format!("<< /Type /Catalog /Pages {pages} 0 R /ViewerPreferences << /Duplex {duplex} /PickTrayByPDFSize true >> >>"));
    let info = pdf.add_str(format!("<< /Title ({}) /Producer (comic) >>", esc(&title)));
    Ok((pdf.finish(root, info), summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saddle_order_reads_in_sequence_after_folding() {
        assert_eq!(saddle_order(8, false), vec![(Some(8), Some(1)), (Some(2), Some(7)), (Some(6), Some(3)), (Some(4), Some(5))]);
        // A back cover keeps the outside: 7 pages pad to 8 with the blank
        // inside, before page 7.
        assert_eq!(saddle_order(7, true), vec![(Some(7), Some(1)), (Some(2), None), (Some(6), Some(3)), (Some(4), Some(5))]);
        assert_eq!(saddle_order(8, true), saddle_order(8, false), "nothing to pad, nothing moves");
        // 26 pages pad to 28: the last two slots are blank.
        let s = saddle_order(26, false);
        assert_eq!(s.len(), 14);
        assert_eq!(s[0], (None, Some(1)));
        assert_eq!(s[1], (Some(2), None));
        assert_eq!(s[2], (Some(26), Some(3)));
        let mut seen: Vec<usize> = s.iter().flat_map(|(a, b)| [*a, *b]).flatten().collect();
        seen.sort();
        assert_eq!(seen, (1..=26).collect::<Vec<_>>());
    }

    #[test]
    fn fit_and_fill_keep_the_aspect_ratio() {
        let trim = (477.0, 738.0);
        let fit = place("Im1", (1024, 1536), trim, 0.0, 0.0, false);
        assert!(fit.contains("477.00 0 0 715.50 0.00 11.25 cm"), "{fit}");
        let fill = place("Im1", (1024, 1536), trim, 0.0, 0.0, true);
        assert!(fill.contains("492.00 0 0 738.00 -7.50 0.00 cm"), "{fill}");
    }

    #[test]
    fn a_book_prints_to_a_pdf_with_sheets_and_a_reading_copy() {
        use crate::{Book, BookPage, page_file};
        let dir = std::env::temp_dir().join(format!("comic-print-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut book = Book { title: "Test".into(), issue: Some(4), ..Default::default() };
        for i in 0..6 {
            let img = image::RgbImage::from_fn(8, 12, |x, y| image::Rgb([x as u8 * 30, y as u8 * 20, i as u8 * 40]));
            img.save(dir.join(page_file(i)).with_extension("png")).unwrap();
            book.pages.push(BookPage { file: format!("page-{:02}.png", i + 1), drawn: true, ..Default::default() });
        }
        let (pdf, summary) = print_book(&dir, &book, &PrintOptions::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        assert_eq!(summary, "6 pages on 2 tabloid sheets (4 sides, 2 blank), duplex short-edge flip, fold in the middle");
        let text = String::from_utf8_lossy(&pdf);
        assert_eq!(text.matches("/Type /Page ").count(), 4);
        assert!(text.contains("/Duplex /DuplexFlipShortEdge"));
        assert!(text.contains("(Test #4 - sheet 1 front - blank | 1)"));
        let (reading, summary) = print_book(&dir, &book, &PrintOptions { reading: true, ..Default::default() }).unwrap();
        assert!(summary.starts_with("6 pages in reading order"));
        assert_eq!(String::from_utf8_lossy(&reading).matches("/Type /Page ").count(), 6);
        let (bled, summary) = print_book(&dir, &book, &PrintOptions { reading: true, bleed: true, ..Default::default() }).unwrap();
        assert!(summary.ends_with("plus 0.125 in bleed"), "{summary}");
        let text = String::from_utf8_lossy(&bled);
        assert!(text.contains("/MediaBox [0 0 495.00 756.00] /TrimBox [9.00 9.00 486.00 747.00]"), "{text}");
        book.pages[2].drawn = false;
        assert!(print_book(&dir, &book, &PrintOptions::default()).unwrap_err().contains("page-03.png"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
