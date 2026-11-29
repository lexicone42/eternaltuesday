//! comic: draw a campaign comic book from a script.
//!
//!   comic check  <script.yaml>
//!   comic draw   <script.yaml> --out DIR [--page N] [--quality Q] [--size WxH] [--compression 0-100] [--no-continuity] [--no-template] [--dry-run]
//!   comic reader <out DIR>
//!   comic print  <out DIR> [--pdf FILE] [--sheet tabloid|letter] [--reading [--bleed]] [--fill] [--quality 1-100]
//!   comic wardrobe <script.yaml> --only <slug> --variant <name> --outfit "<gear>" [--dry-run]
//!   comic video <script.yaml> --out DIR --mp4 FILE [--music FILE] [--voice ash|--silent] [--size 1920x1080]
//!
//! `draw` writes DIR/page-NN.webp, DIR/book.json and DIR/index.html. One
//! page at a time, in order, because each page rides the previous one along
//! as a reference. A page that fails is reported and the rest continue.
//! OPENAI_API_KEY comes from the environment and is never printed.

use comic::{Book, Script, draw, load_ref, page_file, page_rows, page_xmp, reader_html, template_png, utc_now_rfc3339, with_xmp};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn usage() -> ! {
    eprintln!("usage:\n  comic check  <script.yaml>\n  comic sheets <script.yaml> [--poses] [--only slug] [--dry-run]\n  comic draw   <script.yaml> --out DIR [--page N] [--quality Q] [--size WxH] [--compression 0-100] [--no-continuity] [--no-template] [--dry-run]\n  comic stamp  <script.yaml> --out DIR\n  comic reader <out DIR>\n  comic print  <out DIR> [--pdf FILE] [--sheet tabloid|letter] [--reading [--bleed]] [--fill] [--quality 1-100]\n  comic wardrobe <script.yaml> --only <slug> --variant <name> --outfit \"<gear>\" [--dry-run]");
    std::process::exit(2)
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(cmd), Some(target)) = (args.first(), args.get(1)) else { usage() };
    let code = match cmd.as_str() {
        "check" => check(Path::new(target)),
        "sheets" => sheets(Path::new(target), &args).await,
        "draw" => draw_book(Path::new(target), &args).await,
        "stamp" => stamp(Path::new(target), &args),
        "reader" => reader(Path::new(target)),
        "print" => print(Path::new(target), &args),
        "wardrobe" => wardrobe(Path::new(target), &args).await,
        "video" => video(Path::new(target), &args).await,
        _ => usage(),
    };
    std::process::exit(code);
}

fn load(path: &Path) -> Option<(Script, PathBuf)> {
    let base = path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    match Script::load(path) {
        Ok(s) => Some((s, base)),
        Err(e) => { eprintln!("{e}"); None }
    }
}

fn check(path: &Path) -> i32 {
    let Some((script, base)) = load(path) else { return 1 };
    let errs = script.check(&base);
    if errs.is_empty() {
        let panels: usize = script.pages.iter().map(|p| p.panels.len()).sum();
        println!("{}: {} pages, {} panels, {} cast, style {}, {} @ {}", script.title, script.pages.len(), panels, script.cast.len(), script.style, script.size, script.quality);
        0
    } else {
        for e in &errs { eprintln!("{e}"); }
        1
    }
}

fn read_book(out: &Path) -> Option<Book> {
    std::fs::read(out.join("book.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn write_book(out: &Path, book: &Book) {
    let _ = std::fs::write(out.join("book.json"), serde_json::to_vec_pretty(book).unwrap());
    let _ = std::fs::write(out.join("index.html"), reader_html(book));
}

async fn draw_book(path: &Path, args: &[String]) -> i32 {
    let Some((mut script, base)) = load(path) else { return 1 };
    let Some(out) = arg(args, "--out").map(PathBuf::from) else { eprintln!("--out DIR is required"); return 2 };
    if let Some(q) = arg(args, "--quality") { script.quality = q; }
    if let Some(s) = arg(args, "--size") { script.size = s; }
    if let Some(c) = arg(args, "--compression") { script.compression = c.parse().unwrap_or(101); }
    let errs = script.check(&base);
    if !errs.is_empty() { for e in &errs { eprintln!("{e}"); } return 1; }
    let only: Option<usize> = arg(args, "--page").map(|p| p.parse::<usize>().unwrap_or(0));
    if only == Some(0) { eprintln!("--page is 1-based"); return 2; }
    let continuity = !args.iter().any(|a| a == "--no-continuity");
    if args.iter().any(|a| a == "--no-template") { script.template = false; }
    let dry = args.iter().any(|a| a == "--dry-run");
    if let Err(e) = std::fs::create_dir_all(&out) { eprintln!("{}: {e}", out.display()); return 1; }
    let mut book = Book::from_script(&script, read_book(&out).as_ref());
    write_book(&out, &book);

    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(600)).build().unwrap();
    let range: Vec<usize> = match only { Some(n) => vec![n - 1], None => (0..script.pages.len()).collect() };
    let mut failed = 0;
    for i in range {
        if i >= script.pages.len() { eprintln!("no page {}", i + 1); failed += 1; continue; }
        // Earlier pages that ride along: the previous page, and the cover
        // (page 1) as a palette anchor once there is a page between them.
        let mut earlier: Vec<PathBuf> = vec![];
        if continuity && i > 0 {
            let cover = out.join(page_file(0));
            if i >= 2 && cover.exists() { earlier.push(cover); }
            let prev = out.join(page_file(i - 1));
            if prev.exists() { earlier.push(prev); } else { earlier.clear(); }
        }
        let templated = script.template && !script.pages[i].cover;
        let compiled = match script.compile(i, &base, earlier.len(), templated) { Ok(c) => c, Err(e) => { eprintln!("page {}: {e}", i + 1); failed += 1; continue; } };
        if dry {
            println!("=== page {} ({}{} refs + {} earlier pages)\n{}\n", i + 1, if templated { "template + " } else { "" }, compiled.refs.len(), earlier.len(), compiled.text);
            continue;
        }
        let mut refs = vec![];
        let mut ok = true;
        if templated {
            match template_png(&script.size, &page_rows(&script.pages[i])) {
                Ok(png) => refs.push(("template.png".to_string(), png)),
                Err(e) => { eprintln!("page {}: template: {e}", i + 1); ok = false; }
            }
        }
        for src in &compiled.refs {
            match load_ref(&http, src).await { Ok(r) => refs.push(r), Err(e) => { eprintln!("page {}: reference {src:?}: {e}", i + 1); ok = false; } }
        }
        if !ok { failed += 1; continue; }
        for (k, p) in earlier.iter().enumerate() { refs.push((format!("earlier-page-{k}.webp"), std::fs::read(p).unwrap_or_default())); }
        let t0 = Instant::now();
        match draw(&http, &compiled.text, &refs, &script.size, &script.quality, script.compression).await {
            Ok((bytes, usage)) => {
                let file = page_file(i);
                book.pages[i].drawn = true;
                book.pages[i].drawn_at = Some(utc_now_rfc3339());
                book.pages[i].references = refs.iter().map(|(n, _)| n.clone()).collect();
                book.pages[i].prompt = Some(compiled.text.clone());
                book.pages[i].usage = usage;
                let names = cast_names(&script, &book.pages[i].cast);
                let stamped = with_xmp(&bytes, &page_xmp(&book, &book.pages[i], i + 1, &names), &script.size).unwrap_or_else(|e| { eprintln!("{file}: not stamped: {e}"); bytes.clone() });
                if let Err(e) = std::fs::write(out.join(&file), &stamped) { eprintln!("{file}: {e}"); failed += 1; continue; }
                println!("page {}/{} -> {} ({} KB, {}s, {} in / {} out tokens)", i + 1, script.pages.len(), file, stamped.len() / 1024, t0.elapsed().as_secs(), book.pages[i].usage.input_tokens, book.pages[i].usage.output_tokens);
                write_book(&out, &book);
            }
            Err(e) => { eprintln!("page {}: {e}", i + 1); failed += 1; }
        }
    }
    if failed > 0 { eprintln!("{failed} page(s) failed"); 1 } else { 0 }
}

/// Draw a model sheet for every cast member without a portrait or sheet,
/// into sheets/<slug>.webp next to the script, where `compile` finds them.
async fn sheets(path: &Path, args: &[String]) -> i32 {
    let Some((script, base)) = load(path) else { return 1 };
    if let Err(e) = script.style_text() { eprintln!("{e}"); return 1; }
    let dry = args.iter().any(|a| a == "--dry-run");
    let poses = args.iter().any(|a| a == "--poses");
    let only = arg(args, "--only");
    let todo: Vec<String> = match only {
        Some(slug) => vec![slug],
        None if poses => script.unposed(&base),
        None => script.unsheeted(&base),
    };
    if todo.is_empty() {
        if poses { println!("every grounded cast member has a poses sheet"); } else { println!("every cast member has a portrait or a sheet (use --only <slug> to draw a sheet from a portrait)"); }
        return 0;
    }
    let dir = base.join("sheets");
    if !dry { if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("{}: {e}", dir.display()); return 1; } }
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(600)).build().unwrap();
    let mut failed = 0;
    for slug in todo {
        let built = if poses { script.poses_prompt(&slug, &base) } else { script.sheet_prompt(&slug, &base) };
        let (prompt, sources) = match built { Ok(p) => p, Err(e) => { eprintln!("{e}"); failed += 1; continue; } };
        if dry { println!("=== sheet {slug} ({} refs)\n{prompt}\n", sources.len()); continue; }
        let mut refs = vec![];
        let mut ok = true;
        for src in &sources {
            match load_ref(&http, src).await { Ok(r) => refs.push(r), Err(e) => { eprintln!("sheet {slug}: reference {src:?}: {e}"); ok = false; } }
        }
        if !ok { failed += 1; continue; }
        let t0 = Instant::now();
        match draw(&http, &prompt, &refs, "1536x1024", "high", script.compression).await {
            Ok((bytes, usage)) => {
                let file = dir.join(if poses { format!("{slug}-poses.webp") } else { format!("{slug}.webp") });
                if let Err(e) = std::fs::write(&file, &bytes) { eprintln!("{}: {e}", file.display()); failed += 1; continue; }
                println!("sheet {slug} -> {} ({} KB, {}s, {} in / {} out tokens)", file.display(), bytes.len() / 1024, t0.elapsed().as_secs(), usage.input_tokens, usage.output_tokens);
            }
            Err(e) => { eprintln!("sheet {slug}: {e}"); failed += 1; }
        }
    }
    if failed > 0 { 1 } else { 0 }
}

/// Display names for the campaign ids credited on a page.
fn cast_names(script: &Script, ids: &[String]) -> Vec<String> {
    ids.iter().map(|id| {
        script.cast.iter().find(|(k, m)| m.character.as_deref() == Some(id.as_str()) || *k == id)
            .map(|(_, m)| m.name.clone()).unwrap_or_else(|| id.clone())
    }).collect()
}

/// Stamp every drawn page in DIR with its XMP from book.json (and the
/// script, for cast names). For books drawn before stamping existed, and
/// after any edit to the manifest.
fn stamp(script_path: &Path, args: &[String]) -> i32 {
    let Some((script, _base)) = load(script_path) else { return 1 };
    let Some(out) = arg(args, "--out").map(PathBuf::from) else { eprintln!("--out DIR is required"); return 2 };
    let Some(mut book) = read_book(&out) else { eprintln!("no book.json in {}", out.display()); return 1 };
    // Refresh cast lists from the script in case they were never recorded.
    let fresh = Book::from_script(&script, Some(&book));
    for (p, f) in book.pages.iter_mut().zip(fresh.pages.iter()) { if p.cast.is_empty() { p.cast = f.cast.clone(); } p.back = f.back; }
    let mut done = 0;
    for (i, p) in book.pages.iter().enumerate() {
        if !p.drawn { continue; }
        let path = out.join(&p.file);
        let Ok(bytes) = std::fs::read(&path) else { eprintln!("{}: unreadable", path.display()); continue };
        let names = cast_names(&script, &p.cast);
        match with_xmp(&bytes, &page_xmp(&book, p, i + 1, &names), &book.size) {
            Ok(stamped) => { if std::fs::write(&path, stamped).is_ok() { done += 1; } }
            Err(e) => eprintln!("{}: {e}", path.display()),
        }
    }
    write_book(&out, &book);
    println!("stamped {done} page(s) in {}", out.display());
    0
}

/// An imposed PDF of the drawn book: saddle-stitch sheets for a duplex
/// printer and a booklet maker, or `--reading` for a print shop that
/// imposes its own.
fn print(out: &Path, args: &[String]) -> i32 {
    let Some(book) = read_book(out) else { eprintln!("no book.json in {}", out.display()); return 1 };
    let mut opts = comic::print::PrintOptions::default();
    if let Some(s) = arg(args, "--sheet") {
        match comic::print::Sheet::parse(&s) { Some(sheet) => opts.sheet = sheet, None => { eprintln!("--sheet is tabloid or letter"); return 2 } }
    }
    opts.reading = args.iter().any(|a| a == "--reading");
    opts.fill = args.iter().any(|a| a == "--fill");
    opts.bleed = args.iter().any(|a| a == "--bleed");
    if opts.bleed && !opts.reading { eprintln!("--bleed goes with --reading"); return 2 }
    if let Some(q) = arg(args, "--quality") {
        match q.parse::<u8>() { Ok(q) if (1..=100).contains(&q) => opts.jpeg_quality = q, _ => { eprintln!("--quality is 1-100"); return 2 } }
    }
    let pdf = arg(args, "--pdf").map(PathBuf::from).unwrap_or_else(|| out.join(if opts.reading { "book-reading.pdf" } else { "book.pdf" }));
    match comic::print::print_book(out, &book, &opts) {
        Ok((bytes, summary)) => {
            if let Err(e) = std::fs::write(&pdf, &bytes) { eprintln!("{}: {e}", pdf.display()); return 1 }
            println!("{} ({} KB): {summary}", pdf.display(), bytes.len() / 1024);
            0
        }
        Err(e) => { eprintln!("{e}"); 1 }
    }
}

/// An outfit variant of a cast member's design sheet:
/// sheets/<slug>--<variant>.webp, drawn from the design reference.
async fn wardrobe(path: &Path, args: &[String]) -> i32 {
    let Some((script, base)) = load(path) else { return 1 };
    let (Some(slug), Some(variant), Some(outfit)) = (arg(args, "--only"), arg(args, "--variant"), arg(args, "--outfit")) else {
        eprintln!("--only <slug>, --variant <name> and --outfit \"<gear>\" are all required"); return 2
    };
    let variant = variant.trim().to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    if variant.is_empty() { eprintln!("--variant needs letters or digits"); return 2 }
    let (prompt, sources) = match script.variant_prompt(&slug, &base, &outfit) { Ok(p) => p, Err(e) => { eprintln!("{e}"); return 1 } };
    if args.iter().any(|a| a == "--dry-run") { println!("=== wardrobe {slug}--{variant} ({} refs)\n{prompt}", sources.len()); return 0 }
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(600)).build().unwrap();
    let mut refs = vec![];
    for src in &sources {
        match load_ref(&http, src).await { Ok(r) => refs.push(r), Err(e) => { eprintln!("wardrobe {slug}: reference {src:?}: {e}"); return 1 } }
    }
    let dir = base.join("sheets");
    if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("{}: {e}", dir.display()); return 1 }
    let t0 = Instant::now();
    match draw(&http, &prompt, &refs, "1536x1024", "high", script.compression).await {
        Ok((bytes, usage)) => {
            let file = dir.join(format!("{slug}--{variant}.webp"));
            if let Err(e) = std::fs::write(&file, &bytes) { eprintln!("{}: {e}", file.display()); return 1 }
            println!("wardrobe {slug}--{variant} -> {} ({} KB, {}s, {} in / {} out tokens)", file.display(), bytes.len() / 1024, t0.elapsed().as_secs(), usage.input_tokens, usage.output_tokens);
            0
        }
        Err(e) => { eprintln!("wardrobe {slug}: {e}"); 1 }
    }
}

/// A motion comic of the drawn book: panels panned in reading order,
/// narrated from their captions, the track underneath.
async fn video(path: &Path, args: &[String]) -> i32 {
    use comic::video::{VideoOptions, narrate, render, shots};
    let Some((script, _base)) = load(path) else { return 1 };
    let Some(out) = arg(args, "--out").map(PathBuf::from) else { eprintln!("--out DIR is required"); return 2 };
    let Some(mp4) = arg(args, "--mp4").map(PathBuf::from) else { eprintln!("--mp4 FILE is required"); return 2 };
    let Some(book) = read_book(&out) else { eprintln!("no book.json in {}", out.display()); return 1 };
    let mut opts = VideoOptions::default();
    if let Some(m) = arg(args, "--music") { opts.music = Some(PathBuf::from(m)); }
    if let Some(v) = arg(args, "--voice") { opts.voice = Some(v); }
    if args.iter().any(|a| a == "--silent") { opts.voice = None; }
    if let Some(s) = arg(args, "--size") {
        match s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) { Some((w, h)) => { opts.width = w; opts.height = h; } None => { eprintln!("--size is WxH"); return 2 } }
    }
    let page_size = book.size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1024, 1536));
    let list = shots(&script, &book, page_size, opts.width as f64 / opts.height as f64);
    if list.is_empty() { eprintln!("nothing drawn to film"); return 1 }
    let mut narration: Vec<Option<PathBuf>> = vec![None; list.len()];
    if let Some(voice) = &opts.voice {
        let dir = out.join("narration");
        if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("{}: {e}", dir.display()); return 1 }
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(120)).build().unwrap();
        let mut made = 0;
        for (i, shot) in list.iter().enumerate() {
            if shot.words.is_empty() { continue; }
            let cache = dir.join(format!("p{:02}-{}-{voice}.mp3", shot.page, shot.panel.unwrap_or(0)));
            let fresh = !cache.exists();
            match narrate(&http, &shot.words, voice, &cache).await {
                Ok(p) => { narration[i] = Some(p); if fresh { made += 1; } }
                Err(e) => { eprintln!("shot {i}: {e}"); return 1 }
            }
        }
        eprintln!("narration: {} shots spoken, {made} newly recorded", narration.iter().flatten().count());
    }
    let t0 = Instant::now();
    match render(&out, &list, &narration, &opts, &mp4) {
        Ok(total) => { println!("{} ({} shots, {:.0}s of film, rendered in {}s)", mp4.display(), list.len(), total, t0.elapsed().as_secs()); 0 }
        Err(e) => { eprintln!("{e}"); 1 }
    }
}

fn reader(out: &Path) -> i32 {
    match read_book(out) {
        Some(book) => { write_book(out, &book); println!("{}", out.join("index.html").display()); 0 }
        None => { eprintln!("no book.json in {}", out.display()); 1 }
    }
}
