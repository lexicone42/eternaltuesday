//! A motion comic: every panel of a drawn book, panned across in reading
//! order, narrated from its own captions, the episode's track underneath,
//! out through ffmpeg. Deterministic, a minute to render, no video model.
//!
//! The panel rectangles come from the template grid the pages were drawn
//! over (16 px gutters), which the drawings follow closely enough to pan.

use crate::{Book, Script};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct VideoOptions {
    /// Output frame size, 16:9.
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Seconds a panel with no words gets; panels with words get their
    /// narration plus a breath.
    pub quiet_seconds: f64,
    pub breath_seconds: f64,
    /// Music under the narration, if any, and how loud.
    pub music: Option<PathBuf>,
    pub music_volume: f64,
    /// The speech voice, or None for a silent film.
    pub voice: Option<String>,
}

impl Default for VideoOptions {
    fn default() -> Self {
        VideoOptions { width: 1920, height: 1080, fps: 30, quiet_seconds: 3.0, breath_seconds: 0.9, music: None, music_volume: 0.14, voice: Some("ash".into()) }
    }
}

/// One shot: a page image, a window to pan across it, the words to say.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub page: usize,
    pub panel: Option<usize>,
    pub file: String,
    /// Window on the page in pixels: (x, y, w, h) at start and at end.
    pub from: (f64, f64, f64, f64),
    pub to: (f64, f64, f64, f64),
    pub words: String,
}

/// Panel rectangles (x, y, w, h) on a page of `size` laid out by `rows`,
/// the same arithmetic as the template.
pub fn panel_rects(size: (u32, u32), rows: &[usize]) -> Vec<(f64, f64, f64, f64)> {
    let (w, h) = (size.0 as f64, size.1 as f64);
    let g = 16.0;
    let mut out = vec![];
    if rows.is_empty() { return out; }
    let rh = (h - g * (rows.len() as f64 + 1.0)) / rows.len() as f64;
    let mut y = g;
    for &n in rows {
        let n = n.max(1);
        let pw = (w - g * (n as f64 + 1.0)) / n as f64;
        let mut x = g;
        for _ in 0..n { out.push((x, y, pw, rh)); x += pw + g; }
        y += rh + g;
    }
    out
}

/// A 16:9 window that covers `rect` as tightly as the page allows, and
/// where it ends: a slow pan down a tall panel, a slow drift across a wide
/// one.
fn windows(rect: (f64, f64, f64, f64), page: (f64, f64), aspect: f64) -> ((f64, f64, f64, f64), (f64, f64, f64, f64)) {
    let (x, y, w, h) = rect;
    let (pw, ph) = page;
    let margin = 10.0;
    let (x, y, w, h) = ((x - margin).max(0.0), (y - margin).max(0.0), (w + 2.0 * margin).min(pw), (h + 2.0 * margin).min(ph));
    if h / w > 1.0 / aspect {
        // Tall: window as wide as the panel, pan from its top to its bottom.
        let ww = w;
        let wh = (ww / aspect).min(ph);
        let x0 = x.min(pw - ww);
        let y_start = y.min(ph - wh);
        let y_end = (y + h - wh).max(0.0).min(ph - wh);
        ((x0, y_start, ww, wh), (x0, y_end, ww, wh))
    } else {
        // Wide or square: window as tall as the panel, drift from its left
        // to as far right as it goes (little or nothing on a square one).
        let wh = h;
        let ww = (wh * aspect).min(pw);
        let y0 = y.min(ph - wh);
        let x_start = x.min(pw - ww);
        let x_end = (x + w - ww).max(0.0).min(pw - ww).max(x_start);
        ((x_start, y0, ww, wh), (x_end, y0, ww, wh))
    }
}

fn clean(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

/// The shot list for a book: cover, every panel, back cover.
pub fn shots(script: &Script, book: &Book, page_size: (u32, u32), aspect: f64) -> Vec<Shot> {
    let (pw, ph) = (page_size.0 as f64, page_size.1 as f64);
    let mut out = vec![];
    for (i, (page, drawn)) in script.pages.iter().zip(book.pages.iter()).enumerate() {
        if !drawn.drawn { continue; }
        // Covers, and crowded pages like a cast grid, are one shot of the
        // whole page: a slow push down it, every caption read in turn.
        if page.cover || page.panels.is_empty() || page.panels.len() > 6 {
            let words = if page.cover {
                clean(&[page.title.clone(), page.subtitle.clone()].into_iter().flatten().collect::<Vec<_>>().join(". "))
            } else {
                clean(&page.panels.iter().filter_map(|p| p.caption.clone()).collect::<Vec<_>>().join(" "))
            };
            let ww = ph * aspect;
            let (ww, wh) = if ww <= pw { (ww, ph) } else { (pw, pw / aspect) };
            let x0 = (pw - ww) / 2.0;
            out.push(Shot { page: i + 1, panel: None, file: drawn.file.clone(), from: (x0, 0.0, ww, wh), to: (x0, (ph - wh).max(0.0), ww, wh), words });
            continue;
        }
        let rows = crate::page_rows(page);
        let rects = panel_rects(page_size, &rows);
        for (k, panel) in page.panels.iter().enumerate() {
            let Some(rect) = rects.get(k) else { continue };
            let mut words: Vec<String> = vec![];
            if let Some(c) = &panel.caption { words.push(clean(c)); }
            for l in &panel.say {
                let who = script.cast.get(&l.who).map(|m| m.name.clone()).unwrap_or(l.who.clone());
                words.push(format!("{who}: {}", clean(&l.text)));
            }
            let (from, to) = windows(*rect, (pw, ph), aspect);
            out.push(Shot { page: i + 1, panel: Some(k + 1), file: drawn.file.clone(), from, to, words: words.join(" ") });
        }
    }
    out
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).lines().rev().take(6).collect::<Vec<_>>().join(" | ")) }
}

fn duration_of(path: &Path) -> Result<f64, String> {
    let out = Command::new("ffprobe").args(["-v", "quiet", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(path).output().map_err(|e| e.to_string())?;
    String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().map_err(|e| format!("{}: {e}", path.display()))
}

/// Narration for one shot via the speech API, cached beside the book.
#[cfg(feature = "draw")]
pub async fn narrate(http: &reqwest::Client, words: &str, voice: &str, cache: &Path) -> Result<PathBuf, String> {
    if cache.exists() { return Ok(cache.to_path_buf()); }
    let key = std::env::var("OPENAI_API_KEY").map_err(|_| "OPENAI_API_KEY is not set".to_string())?;
    let body = serde_json::json!({
        "model": "gpt-4o-mini-tts", "voice": voice, "input": words, "response_format": "mp3",
        "instructions": "You are reading a dark fantasy comic aloud to friends at a table: unhurried, warm, a little dry. Let full stops land. Lines marked with a name and a colon are that character speaking; give them a touch of voice, never a cartoon.",
    });
    let resp = http.post("https://api.openai.com/v1/audio/speech").bearer_auth(key).json(&body).send().await.map_err(|e| e.without_url().to_string())?;
    if !resp.status().is_success() { return Err(format!("speech: HTTP {}", resp.status())); }
    let bytes = resp.bytes().await.map_err(|e| e.without_url().to_string())?;
    std::fs::write(cache, &bytes).map_err(|e| format!("{}: {e}", cache.display()))?;
    Ok(cache.to_path_buf())
}

/// Render the shots to `mp4`. `narration[i]` is the audio for shot i, if any.
pub fn render(dir: &Path, shots: &[Shot], narration: &[Option<PathBuf>], opts: &VideoOptions, mp4: &Path) -> Result<f64, String> {
    let work = dir.join("video-work");
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let mut list = String::new();
    let mut total = 0.0;
    for (i, shot) in shots.iter().enumerate() {
        let audio = narration.get(i).cloned().flatten();
        let secs = match &audio { Some(a) => duration_of(a)? + opts.breath_seconds, None => opts.quiet_seconds };
        let secs = secs.max(1.5);
        total += secs;
        let clip = work.join(format!("shot-{i:03}.mp4"));
        let (x0, y0, w, h) = shot.from;
        let (x1, y1, _, _) = shot.to;
        // Pan: crop a fixed window whose corner moves linearly over the clip.
        let vf = format!(
            "scale=iw*2:ih*2:flags=lanczos,crop={w}:{h}:x='{x0}+({x1}-{x0})*t/{secs}':y='{y0}+({y1}-{y0})*t/{secs}',scale={W}:{H}:flags=lanczos,fade=t=in:st=0:d=0.25,fade=t=out:st={fo}:d=0.25,format=yuv420p",
            w = (w * 2.0).round(), h = (h * 2.0).round(), x0 = x0 * 2.0, y0 = y0 * 2.0, x1 = x1 * 2.0, y1 = y1 * 2.0,
            W = opts.width, H = opts.height, fo = (secs - 0.25).max(0.0)
        );
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-loglevel", "error", "-loop", "1", "-t", &format!("{secs:.3}"), "-i"]).arg(dir.join(&shot.file));
        match &audio {
            Some(a) => { cmd.arg("-i").arg(a).args(["-filter_complex", &format!("[0:v]{vf}[v];[1:a]apad=whole_dur={secs:.3}[a]"), "-map", "[v]", "-map", "[a]"]); }
            None => { cmd.args(["-f", "lavfi", "-t", &format!("{secs:.3}"), "-i", "anullsrc=r=44100:cl=stereo", "-filter_complex", &format!("[0:v]{vf}[v]"), "-map", "[v]", "-map", "1:a"]); }
        }
        cmd.args(["-r", &opts.fps.to_string(), "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-c:a", "aac", "-b:a", "160k", "-ar", "44100", "-ac", "2", "-shortest"]).arg(&clip);
        run(&mut cmd).map_err(|e| format!("shot {i} (page {}): {e}", shot.page))?;
        list.push_str(&format!("file '{}'\n", clip.file_name().unwrap().to_string_lossy()));
    }
    let list_path = work.join("shots.txt");
    std::fs::write(&list_path, list).map_err(|e| e.to_string())?;
    let joined = work.join("joined.mp4");
    run(Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i"]).arg(&list_path).args(["-c", "copy"]).arg(&joined))?;
    match &opts.music {
        Some(music) => {
            let fade_out = (total - 4.0).max(0.0);
            run(Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-i"]).arg(&joined).args(["-stream_loop", "-1", "-i"]).arg(music)
                .args(["-filter_complex", &format!("[1:a]volume={vol},afade=t=in:st=0:d=2,afade=t=out:st={fade_out}:d=4[m];[0:a][m]amix=inputs=2:duration=first:dropout_transition=2:normalize=0[a]", vol = opts.music_volume),
                       "-map", "0:v", "-map", "[a]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest"]).arg(mp4))?;
        }
        None => { std::fs::copy(&joined, mp4).map_err(|e| e.to_string())?; }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_rects_follow_the_template_grid() {
        let r = panel_rects((1024, 1536), &[1, 2]);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0], (16.0, 16.0, 992.0, 744.0));
        assert_eq!(r[1].0, 16.0);
        assert_eq!(r[2].0, 16.0 + 488.0 + 16.0);
        assert_eq!(r[1].1, 16.0 + 744.0 + 16.0);
    }

    #[test]
    fn a_tall_panel_pans_down_and_a_wide_one_drifts_across() {
        let (from, to) = windows((16.0, 16.0, 488.0, 744.0), (1024.0, 1536.0), 16.0 / 9.0);
        assert_eq!(from.0, to.0, "no sideways motion on a tall panel");
        assert!(to.1 > from.1, "pans down");
        assert!((from.2 / from.3 - 16.0 / 9.0).abs() < 0.01, "window is 16:9");
        let (f, t) = windows((16.0, 16.0, 992.0, 300.0), (1024.0, 1536.0), 16.0 / 9.0);
        assert_eq!(f.1, t.1, "no vertical motion on a wide panel");
        assert!(t.0 >= f.0);
    }
}
