//! comic — a campaign comic book from a script.
//!
//! The script is the whole contract: a cast (looks and portraits), named
//! styles, and pages of panels whose captions and bubbles are set exactly as
//! written. Nothing in here knows about a site, a bot, or a bucket, so the
//! same crate draws any campaign's book: point it at a script and an output
//! directory.
//!
//! What the experiments established (2026-11-18, gpt-image-2.6-sunburst):
//! the model letters text perfectly when handed the exact words and garbles
//! it when left to invent them. So every word the reader sees is in the
//! script, quoted into the prompt with "says exactly:", and the prompt
//! forbids any other text. Reference portraits ride along on the edits
//! endpoint; the previous page rides along too, so a book keeps its look.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DEFAULT_MODEL: &str = "gpt-image-2.6-sunburst";

const ACTING_RULES: &str = "Acting: each character has a distinct pose, gesture and expression in every panel, suited to what is happening; vary camera angles between panels; hands hold only what the scene names, and every figure has exactly two arms and two hands.";
const LETTERING_RULES: &str = "Lettering rules: every word of text must appear exactly as written here, spelled correctly. Caption boxes are pale yellow rectangles with black, bold, uppercase comic-book lettering; speech bubbles are white with black, bold, uppercase comic-book lettering. No other words, signs, logos, or stray letters anywhere in the image.";
/// The edits endpoint takes at most sixteen input images.
const MAX_REFERENCE_IMAGES: usize = 16;
const CONTINUITY: &str = "The LAST reference image is the previous page of this same comic: keep the same character designs, costumes, colour palette, panel-border style, caption-box style and lettering style, so the pages read as one book.";
const PANEL_DIRECTION: &str = "Direction: stage this like a film still caught mid-action, never a line-up of people standing and facing the viewer. Pick a dramatic camera for the moment (low angle, over the shoulder, wide establishing shot or tight close-up), with clear foreground, middle ground and background. Every character is doing something: moving, gesturing, reacting, looking at each other or at what matters, with a strong expression. Fill the setting with the specific things the scene names, lit with strong directional light and deep shadow.";
const NO_LETTERING: &str = "No lettering: the image contains no words, letters, numbers, captions, caption boxes, speech bubbles, signs or logos anywhere. The text is added afterwards.";
const TEMPLATE_NOTE: &str = "The FIRST image is a blank comic page template: empty panels with black borders on a white page. Paint the panels exactly where they are, keeping every border, gutter and panel size unchanged; the artwork must stay inside the frames.";
const CONTINUITY2: &str = "The LAST TWO reference images are earlier pages of this same comic, the cover and then the previous page: keep the same character designs, costumes, colour palette, panel-border style, caption-box style and lettering style, so the pages read as one book.";

/// A whole book. Field names are the YAML keys.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub title: String,
    #[serde(default)]
    pub issue: Option<u32>,
    #[serde(default)]
    pub subtitle: Option<String>,
    /// Which of `styles` to draw in.
    pub style: String,
    #[serde(default)]
    pub styles: BTreeMap<String, String>,
    /// Page size as WIDTHxHEIGHT; multiples of 16, ratio within 1:3..3:1.
    #[serde(default = "default_size")]
    pub size: String,
    /// low | medium | high | xhigh | max.
    #[serde(default = "default_quality")]
    pub quality: String,
    /// WebP compression 0-100 (the API's output_compression). 85 keeps a
    /// page near half a megabyte with no visible loss; 100 is ~2.3 MB.
    #[serde(default = "default_compression")]
    pub compression: u8,
    /// Hand the model a blank page with the panel borders already drawn, so
    /// every page shares one exact grid (default true; covers never do).
    #[serde(default = "default_true")]
    pub template: bool,
    #[serde(default)]
    pub cast: BTreeMap<String, Member>,
    /// May be empty for a cast-only file, which `comic sheets` accepts;
    /// `check` (and so `draw`) still requires at least one page.
    #[serde(default)]
    pub pages: Vec<Page>,
}

fn default_size() -> String { "1024x1536".into() }
fn default_quality() -> String { "high".into() }
fn default_compression() -> u8 { 85 }
fn default_true() -> bool { true }

/// Someone who can appear in a panel. `look` is the full appearance line
/// (age, build, hair, clothes): the model drifts on anything left unsaid,
/// portrait or not. `portrait` is a path relative to the script or a URL.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub name: String,
    pub look: String,
    #[serde(default)]
    pub portrait: Option<String>,
    /// A character model sheet (turnaround) drawn by `comic sheets`, path
    /// relative to the script. When unset, `sheets/<slug>.webp` next to the
    /// script is used if it exists. A portrait wins when both exist.
    #[serde(default)]
    pub sheet: Option<String>,
    /// An expressions-and-poses sheet drawn by `comic sheets --poses`. When
    /// unset, `sheets/<slug>-poses.webp` is used if it exists. It rides
    /// along beside the design reference so the model has a range to draw
    /// from instead of one standing pose.
    #[serde(default)]
    pub poses: Option<String>,
    /// The campaign's own id for this member when it differs from the cast
    /// key (the Afterdark site keys Sparkly as `rhylfryn`). Not used by the
    /// drawing; a site reading the script uses it to credit appearances.
    #[serde(default)]
    pub character: Option<String>,
}

/// One page: a cover (title lettering over one illustration) or a grid of
/// panels laid out by `rows` (panels per row, top to bottom).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    #[serde(default)]
    pub cover: bool,
    /// The back cover: an ordinary panel page that must end the book, so
    /// the printer pads blanks before it, not after.
    #[serde(default)]
    pub back: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    /// Cover illustration (covers only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// Cover cast (covers only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cast: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    /// Ride the previous page along as a reference (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuity: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// Art direction: what is drawn. Never lettered.
    pub scene: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cast: Vec<String>,
    /// Narration, set in a caption box exactly as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Speech, set in bubbles exactly as written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub say: Vec<Line>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub who: String,
    pub text: String,
    /// Where the crate sets this bubble when it does the lettering: the
    /// bubble's centre as fractions of the panel, `[0.5, 0.2]` for top
    /// middle. Unset, bubbles alternate right and left down the panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 2]>,
}

/// Where a reference image comes from, in the order the prompt expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefSource {
    Path(PathBuf),
    Url(String),
}

#[derive(Debug, Clone)]
pub struct Compiled {
    pub text: String,
    pub refs: Vec<RefSource>,
}

/// Who puts the words on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lettering {
    /// The painter draws captions and bubbles from the exact text.
    Painted,
    /// The painter leaves the art clean and the crate typesets the words.
    Set,
}

/// How a cast member is grounded in a prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grounding {
    Portrait(RefSource),
    Sheet(RefSource),
    LookOnly,
}

fn to_source(p: &str, base: &Path) -> RefSource {
    if p.starts_with("http://") || p.starts_with("https://") { RefSource::Url(p.to_string()) } else { RefSource::Path(base.join(p)) }
}

impl Member {
    /// The poses sheet, if there is one.
    pub fn poses_sheet(&self, slug: &str, base: &Path) -> Option<RefSource> {
        if let Some(p) = &self.poses { return Some(to_source(p, base)); }
        let conventional = base.join("sheets").join(format!("{slug}-poses.webp"));
        conventional.exists().then_some(RefSource::Path(conventional))
    }

    pub fn grounding(&self, slug: &str, base: &Path) -> Grounding {
        if let Some(p) = &self.portrait { return Grounding::Portrait(to_source(p, base)); }
        if let Some(p) = &self.sheet { return Grounding::Sheet(to_source(p, base)); }
        let conventional = base.join("sheets").join(format!("{slug}.webp"));
        if conventional.exists() { return Grounding::Sheet(RefSource::Path(conventional)); }
        Grounding::LookOnly
    }
}

impl Script {
    /// The prompt for a character model sheet: a turnaround the pages can
    /// match. When the member has a portrait it rides along as the
    /// reference (a figurine or painted portrait becomes the canonical
    /// design); otherwise the look alone is the design.
    pub fn sheet_prompt(&self, slug: &str, base: &Path) -> Result<(String, Vec<RefSource>), String> {
        let m = self.cast.get(slug).ok_or_else(|| format!("cast '{slug}' is not in the cast list"))?;
        let style = self.style_text()?;
        let (grounding, refs) = match m.grounding(slug, base) {
            Grounding::Portrait(src) => (
                "Match the character in the reference image exactly: same face, hair, ears, skin, costume, gear and proportions, redrawn in the style below. ",
                vec![src],
            ),
            _ => ("", vec![]),
        };
        Ok((format!("{grounding}Scene: a character model sheet for an animated series, on a plain flat light-grey background: {}. Full-body front view, three-quarter view and back view standing side by side in a neutral pose, plus two head close-ups with different expressions. Design: {}. Same character in every view, same costume, same proportions. No text, labels, or lettering anywhere.\nStyle: {style}", m.name, m.look.trim_end_matches('.')), refs))
    }

    /// The prompt for an expressions-and-poses sheet, grounded on the
    /// member's design reference (portrait or turnaround).
    pub fn poses_prompt(&self, slug: &str, base: &Path) -> Result<(String, Vec<RefSource>), String> {
        let m = self.cast.get(slug).ok_or_else(|| format!("cast '{slug}' is not in the cast list"))?;
        let style = self.style_text()?;
        let refs = match m.grounding(slug, base) {
            Grounding::Portrait(src) | Grounding::Sheet(src) => vec![src],
            Grounding::LookOnly => vec![],
        };
        let ground = if refs.is_empty() { String::new() } else { "Match the character in the reference image exactly: same face, hair, costume and gear. ".to_string() };
        Ok((format!("{ground}Scene: an expression and action sheet for an animated series, on a plain flat light-grey background: {}. Top row: six head-and-shoulders studies with clearly different expressions, each a different angle: calm, furious, laughing, afraid, grieving, sly. Bottom row: five full-body action poses, each a different attitude and camera angle: sprinting, striking a blow, crouching low, reaching out, and thrown backward. Design: {}. Same character in every study, same costume and gear, nothing added. No text, labels, or lettering anywhere.\nStyle: {style}", m.name, m.look.trim_end_matches('.')), refs))
    }

    /// The prompt for an outfit variant of the design sheet: the same person,
    /// matched to the design reference, in different gear.
    pub fn variant_prompt(&self, slug: &str, base: &Path, outfit: &str) -> Result<(String, Vec<RefSource>), String> {
        let m = self.cast.get(slug).ok_or_else(|| format!("cast '{slug}' is not in the cast list"))?;
        let style = self.style_text()?;
        let refs = match m.grounding(slug, base) {
            Grounding::Portrait(src) | Grounding::Sheet(src) => vec![src],
            Grounding::LookOnly => vec![],
        };
        Ok((wardrobe_prompt(&m.name, &m.look, outfit, style, !refs.is_empty()), refs))
    }

    /// Cast members with a design reference but no poses sheet, in script order.
    pub fn unposed(&self, base: &Path) -> Vec<String> {
        self.cast.iter()
            .filter(|(slug, m)| m.grounding(slug, base) != Grounding::LookOnly && m.poses_sheet(slug, base).is_none())
            .map(|(s, _)| s.clone()).collect()
    }

    /// Cast members with neither portrait nor sheet, in script order.
    pub fn unsheeted(&self, base: &Path) -> Vec<String> {
        self.cast.iter().filter(|(slug, m)| m.grounding(slug, base) == Grounding::LookOnly).map(|(s, _)| s.clone()).collect()
    }

    pub fn load(path: &Path) -> Result<Script, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let s: Script = yaml_serde::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(s)
    }

    pub fn style_text(&self) -> Result<&str, String> {
        self.styles.get(&self.style).map(|s| s.as_str())
            .ok_or_else(|| format!("style '{}' is not in styles ({})", self.style, self.styles.keys().cloned().collect::<Vec<_>>().join(", ")))
    }

    /// Everything that can be wrong before a cent is spent. `base` is the
    /// script's directory, for portrait paths.
    pub fn check(&self, base: &Path) -> Vec<String> {
        let mut errs = vec![];
        if let Err(e) = self.style_text() { errs.push(e); }
        if self.pages.is_empty() { errs.push("no pages".into()); }
        if !valid_size(&self.size) { errs.push(format!("size '{}' must be WxH, multiples of 16, ratio within 1:3..3:1", self.size)); }
        if !["low", "medium", "high", "xhigh", "max"].contains(&self.quality.as_str()) { errs.push(format!("quality '{}' unknown", self.quality)); }
        if self.compression > 100 { errs.push(format!("compression {} must be 0-100", self.compression)); }
        for (slug, m) in &self.cast {
            if m.name.trim().is_empty() || m.look.trim().is_empty() { errs.push(format!("cast {slug}: name and look are required")); }
            for (kind, p) in [("portrait", &m.portrait), ("sheet", &m.sheet)] {
                if let Some(p) = p
                    && !p.starts_with("http://") && !p.starts_with("https://") && !base.join(p).exists() {
                        errs.push(format!("cast {slug}: {kind} {p} not found (relative to {})", base.display()));
                    }
            }
        }
        for (i, p) in self.pages.iter().enumerate() {
            let n = i + 1;
            if p.cover {
                if p.title.as_deref().is_none_or(|t| t.trim().is_empty()) { errs.push(format!("page {n}: a cover needs a title")); }
                if p.scene.as_deref().is_none_or(|t| t.trim().is_empty()) { errs.push(format!("page {n}: a cover needs a scene")); }
                if !p.panels.is_empty() { errs.push(format!("page {n}: a cover has no panels")); }
            } else {
                if p.panels.is_empty() { errs.push(format!("page {n}: no panels")); }
                if p.title.is_some() || p.scene.is_some() || p.badge.is_some() { errs.push(format!("page {n}: title/scene/badge are for covers")); }
                if !p.rows.is_empty() && p.rows.iter().sum::<usize>() != p.panels.len() {
                    errs.push(format!("page {n}: rows {:?} sum to {}, but there are {} panels", p.rows, p.rows.iter().sum::<usize>(), p.panels.len()));
                }
                if p.rows.iter().any(|&r| r == 0 || r > 4) { errs.push(format!("page {n}: a row holds 1 to 4 panels")); }
            }
            for c in &p.cast {
                if !self.cast.contains_key(c) { errs.push(format!("page {n}: cast '{c}' is not in the cast list")); }
            }
            for (j, panel) in p.panels.iter().enumerate() {
                let k = j + 1;
                if panel.scene.trim().is_empty() { errs.push(format!("page {n} panel {k}: blank scene")); }
                for c in &panel.cast {
                    if !self.cast.contains_key(c) { errs.push(format!("page {n} panel {k}: cast '{c}' is not in the cast list")); }
                }
                for l in &panel.say {
                    if !self.cast.contains_key(&l.who) { errs.push(format!("page {n} panel {k}: speaker '{}' is not in the cast list", l.who)); }
                    if l.text.trim().is_empty() { errs.push(format!("page {n} panel {k}: empty line")); }
                    if l.text.contains('"') { errs.push(format!("page {n} panel {k}: a line may not contain a double quote (it is quoted into the prompt)")); }
                }
                if panel.caption.as_deref().is_some_and(|c| c.contains('"')) { errs.push(format!("page {n} panel {k}: a caption may not contain a double quote")); }
            }
        }
        if let Some(k) = self.pages.iter().position(|p| p.back)
            && k + 1 != self.pages.len() { errs.push(format!("page {}: a back cover must be the last page", k + 1)); }
        errs
    }

    /// The prompt and reference order for one page. `earlier` is how many
    /// earlier pages ride along after the portraits: 0, 1 (the previous
    /// page) or 2 (the cover, then the previous page). Riding the cover too
    /// anchors the palette: with only the previous page, colours wander a
    /// little further every page.
    ///
    /// `templated` means a blank page grid rides along as the FIRST image
    /// (the caller generates it with `template_png`); never for a cover.
    pub fn compile(&self, index: usize, base: &Path, earlier: usize, templated: bool) -> Result<Compiled, String> {
        self.compile_with(index, base, earlier, templated, Lettering::Painted)
    }

    /// One panel as its own picture: a short prompt with only that panel's
    /// cast and scene, and no words to draw. The caller composes the panels
    /// into the page (`panels::compose`) and letters it. With `style_ref`
    /// the caller appends one more image, a sample of the book's art.
    pub fn compile_panel(&self, index: usize, panel: usize, base: &Path, style_ref: bool) -> Result<Compiled, String> {
        let page = self.pages.get(index).ok_or_else(|| format!("no page {}", index + 1))?;
        let p = page.panels.get(panel).ok_or_else(|| format!("page {} has no panel {}", index + 1, panel + 1))?;
        let style = self.style_text()?;
        let rows = page_rows(page);
        let (mut k, mut wide) = (0, false);
        for &count in &rows { if panel < k + count { wide = count == 1; break; } k += count; }
        let mut order: Vec<&str> = vec![];
        for c in p.cast.iter().chain(p.say.iter().map(|l| &l.who)) { if !order.contains(&c.as_str()) { order.push(c); } }
        let mut text = format!("One panel of a comic book: a single {} illustration that fills the whole image edge to edge. No panel borders, no frames, no page layout, one scene only.\n", if wide { "wide" } else { "tall" });
        let mut refs = vec![];
        for slug in &order {
            let m = self.cast.get(*slug).ok_or_else(|| format!("cast '{slug}' is not in the cast list"))?;
            // A poses sheet is the best reference a painter that copies its
            // inputs can have: the character already in the book's style,
            // acting. A portrait may be another artist's picture entirely.
            if let Some(src) = m.poses_sheet(slug, base) {
                text.push_str(&format!("{} ({}): their reference image is a model sheet showing them in several poses and expressions. Draw this same person once, same face, hair, costume and drawing style, in a new pose that suits the scene; never copy the sheet's layout or its grey background.\n", m.name, m.look));
                refs.push(src);
                continue;
            }
            match m.grounding(slug, base) {
                Grounding::Portrait(src) | Grounding::Sheet(src) => {
                    text.push_str(&format!("{} ({}): the same person as in their reference image, same face, hair, costume and gear, in a new pose.\n", m.name, m.look));
                    refs.push(src);
                }
                Grounding::LookOnly => text.push_str(&format!("{}: {}.\n", m.name, m.look.trim_end_matches('.'))),
            }
        }
        if style_ref { text.push_str("The LAST reference image is a panel from this same comic: match its rendering, line weight and palette, not its content.\n"); }
        text.push_str(&format!("Scene: {}", p.scene.trim()));
        if !order.is_empty() {
            let names: Vec<&str> = order.iter().map(|c| self.cast.get(*c).map(|m| m.name.as_str()).unwrap_or(c)).collect();
            text.push_str(&format!("  Only {} {} here; no other named character does.", names.join(", "), if names.len() == 1 { "appears" } else { "appear" }));
        }
        if p.caption.is_some() { text.push_str("  Compose with headroom: the top fifth of the frame is only sky, ceiling or background, with every head and face below it."); }
        for l in &p.say {
            let who = self.cast.get(&l.who).map(|m| m.name.as_str()).unwrap_or(&l.who);
            text.push_str(&format!("  {who} is speaking, mouth open; leave open space above their head."));
        }
        text.push('\n');
        text.push_str(PANEL_DIRECTION);
        text.push('\n');
        text.push_str(NO_LETTERING);
        text.push_str("\nStyle: ");
        text.push_str(style);
        Ok(Compiled { text, refs })
    }

    /// `compile`, choosing who letters. With [`Lettering::Set`] the prompt
    /// carries no words to draw: it asks for clean art with room left for
    /// the boxes, and the crate typesets them afterwards.
    pub fn compile_with(&self, index: usize, base: &Path, earlier: usize, templated: bool, lettering: Lettering) -> Result<Compiled, String> {
        let set = lettering == Lettering::Set;
        let page = self.pages.get(index).ok_or_else(|| format!("no page {}", index + 1))?;
        let style = self.style_text()?;
        let earlier = if page.continuity.unwrap_or(true) && index > 0 { earlier.min(2) } else { 0 };
        let templated = templated && !page.cover;

        // Cast lines in order of first appearance, each once.
        let mut order: Vec<String> = vec![];
        let mut push = |s: &str| { if !order.iter().any(|o| o == s) { order.push(s.to_string()); } };
        for c in &page.cast { push(c); }
        for p in &page.panels { for c in &p.cast { push(c); } for l in &p.say { push(&l.who); } }

        let mut text = String::new();
        let mut refs: Vec<RefSource> = vec![];
        if templated { text.push_str(TEMPLATE_NOTE); text.push('\n'); }
        // Design references first, then poses sheets, so when the API's
        // sixteen-image limit bites it is range that is lost, never identity.
        let mut poses: Vec<(String, RefSource)> = vec![];
        for slug in &order {
            let m = self.cast.get(slug).ok_or_else(|| format!("cast '{slug}' is not in the cast list"))?;
            match m.grounding(slug, base) {
                Grounding::Portrait(src) => {
                    text.push_str(&format!("{} ({}): match the reference image.\n", m.name, m.look));
                    refs.push(src);
                }
                Grounding::Sheet(src) => {
                    text.push_str(&format!("{} ({}): match the character model sheet provided as a reference image exactly: same face, hair, costume and gear.\n", m.name, m.look));
                    refs.push(src);
                }
                Grounding::LookOnly => text.push_str(&format!("{}: {}.\n", m.name, m.look.trim_end_matches('.'))),
            }
            if let Some(p) = m.poses_sheet(slug, base) { poses.push((m.name.clone(), p)); }
        }
        let room = MAX_REFERENCE_IMAGES.saturating_sub(refs.len() + earlier + usize::from(templated));
        poses.truncate(room);
        if !poses.is_empty() {
            let names: Vec<&str> = poses.iter().map(|(n, _)| n.as_str()).collect();
            text.push_str(&format!("Expression and pose sheets are also provided for {}: draw them with that range, a different attitude and expression in every panel, never a stock standing pose.\n", names.join(", ")));
            refs.extend(poses.into_iter().map(|(_, p)| p));
        }
        match earlier { 1 => { text.push_str(CONTINUITY); text.push('\n'); } 2 => { text.push_str(CONTINUITY2); text.push('\n'); } _ => {} }

        if page.cover {
            text.push_str(&format!("Scene: the front cover of a comic book. {}", page.scene.as_deref().unwrap_or("").trim()));
            if set {
                text.push_str("  Keep the top third of the image as open sky or background with no faces in it: the title is added there afterwards.");
            } else {
                text.push_str(&format!("  Across the top, large stylized title lettering that says exactly: \"{}\"", page.title.as_deref().unwrap_or("")));
                if let Some(s) = &page.subtitle { text.push_str(&format!("  Beneath it, smaller lettering that says exactly: \"{s}\"")); }
                if let Some(b) = &page.badge { text.push_str(&format!("  In the bottom-right corner, a small circular badge that says exactly: \"{b}\"")); }
                text.push_str("  A cover carries no speech bubbles and no caption boxes: the title, subtitle and badge are the only text.");
            }
            text.push('\n');
        } else {
            let rows: Vec<usize> = if page.rows.is_empty() { default_rows(page.panels.len()) } else { page.rows.clone() };
            text.push_str(&format!("Scene: a complete comic-book page of {} panels, read left to right, top to bottom. {} White gutters, thin black panel borders.\n", page.panels.len(), layout_sentence(&rows)));
            let mut k = 0;
            for (r, &count) in rows.iter().enumerate() {
                for c in 0..count {
                    let panel = &page.panels[k];
                    k += 1;
                    let pos = if count == 1 { format!("row {}, full width", r + 1) } else { format!("row {}, {}", r + 1, ordinal(c, count)) };
                    text.push_str(&format!("Panel {k} ({pos}): {}", panel.scene.trim()));
                    // The previous page rides along as a reference, and its
                    // cast otherwise wanders into panels they are not in.
                    if !panel.cast.is_empty() {
                        let names: Vec<&str> = panel.cast.iter().map(|c| self.cast.get(c).map(|m| m.name.as_str()).unwrap_or(c)).collect();
                        let verb = if names.len() == 1 { "appears" } else { "appear" };
                        text.push_str(&format!("  Only {} {verb} in this panel; no other named character does.", names.join(", ")));
                    }
                    if set {
                        if panel.caption.is_some() { text.push_str("  Keep faces and hands out of the top-left of this panel."); }
                        for l in &panel.say {
                            let who = self.cast.get(&l.who).map(|m| m.name.as_str()).unwrap_or(&l.who);
                            text.push_str(&format!("  {who} is speaking, mouth open; leave open space above their head."));
                        }
                    } else {
                        if let Some(cap) = &panel.caption { text.push_str(&format!("  A yellow caption box says exactly: \"{}\"", cap.trim())); }
                        for l in &panel.say {
                            let who = self.cast.get(&l.who).map(|m| m.name.as_str()).unwrap_or(&l.who);
                            text.push_str(&format!("  {who} has a speech bubble that says exactly: \"{}\"", l.text.trim()));
                        }
                    }
                    text.push('\n');
                }
            }
        }
        text.push_str(ACTING_RULES);
        text.push('\n');
        text.push_str(if set { NO_LETTERING } else { LETTERING_RULES });
        text.push('\n');
        text.push_str("Style: ");
        text.push_str(style);
        Ok(Compiled { text, refs })
    }
}

fn default_rows(n: usize) -> Vec<usize> {
    match n { 0 => vec![], 1 => vec![1], 2 => vec![1, 1], 3 => vec![1, 2], 4 => vec![2, 2], 5 => vec![2, 1, 2], 6 => vec![2, 2, 2], 7 => vec![3, 1, 3], 8 => vec![2, 3, 3], _ => { let mut v = vec![3; n / 3]; if !n.is_multiple_of(3) { v.push(n % 3); } v } }
}

fn layout_sentence(rows: &[usize]) -> String {
    let parts: Vec<String> = rows.iter().enumerate().map(|(i, &c)| match c {
        1 => format!("row {} is one panel spanning the full width", i + 1),
        c => format!("row {} has {} equal panels side by side", i + 1, words(c)),
    }).collect();
    format!("Layout, top to bottom: {}.", parts.join("; "))
}

fn words(n: usize) -> &'static str { ["zero", "one", "two", "three", "four"].get(n).copied().unwrap_or("several") }
fn ordinal(c: usize, count: usize) -> &'static str {
    match (c, count) { (0, _) => "left", (1, 2) => "right", (1, _) => "middle", (2, 3) => "right", (2, 4) => "middle-right", (3, _) => "right", _ => "" }
}

/// The panel rows a page is drawn with (explicit `rows`, or the default
/// for its panel count).
pub fn page_rows(page: &Page) -> Vec<usize> {
    if page.rows.is_empty() { default_rows(page.panels.len()) } else { page.rows.clone() }
}

/// A blank comic page as an 8-bit greyscale PNG: white page, black panel
/// borders laid out by `rows`, 16 px gutters, 6 px lines. Written by hand
/// (stored deflate blocks) so the crate needs no image dependency.
pub fn template_png(size: &str, rows: &[usize]) -> Result<Vec<u8>, String> {
    let (w, h) = size.split_once('x').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))).ok_or("bad size")?;
    let mut px = vec![255u8; w * h];
    let (g, line) = (16usize, 6usize);
    let mut rect = |x0: usize, y0: usize, x1: usize, y1: usize| {
        for y in y0..y1.min(h) { for x in x0..x1.min(w) {
            let edge = x < x0 + line || x + line >= x1 || y < y0 + line || y + line >= y1;
            if edge { px[y * w + x] = 0; }
        } }
    };
    if !rows.is_empty() {
        let rh = (h - g * (rows.len() + 1)) / rows.len();
        let mut y = g;
        for &n in rows {
            let pw = (w - g * (n + 1)) / n.max(1);
            let mut x = g;
            for _ in 0..n { rect(x, y, x + pw, y + rh); x += pw + g; }
            y += rh + g;
        }
    }
    // Raw scanlines: filter byte 0 + row.
    let mut raw = Vec::with_capacity((w + 1) * h);
    for y in 0..h { raw.push(0); raw.extend_from_slice(&px[y * w..(y + 1) * w]); }
    // zlib with stored blocks.
    let mut z = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65535).peekable();
    while let Some(c) = chunks.next() {
        z.push(u8::from(chunks.peek().is_none()));
        let len = c.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw { a = (a + byte as u32) % 65521; b = (b + a) % 65521; }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &z);
    png_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc_input = kind.to_vec();
    crc_input.extend_from_slice(data);
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 { crc = if crc & 1 != 0 { 0xEDB8_8320 ^ (crc >> 1) } else { crc >> 1 }; }
    }
    !crc
}

pub fn valid_size(s: &str) -> bool {
    let Some((w, h)) = s.split_once('x') else { return false };
    let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) else { return false };
    w % 16 == 0 && h % 16 == 0 && w * 3 >= h && h * 3 >= w && w <= 3840 && h <= 3840
}

pub fn image_mime(name: &str) -> &'static str {
    match name.rsplit('.').next().map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        _ => "image/webp",
    }
}

/// Token usage the API reports, kept in the manifest so a book's cost is on
/// record.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Usage {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
}

/// One drawing call: generations when there are no references, edits when
/// there are. Returns the WebP bytes. The key is read from the environment
/// here and nowhere else.
#[cfg(feature = "draw")]
pub async fn draw(http: &reqwest::Client, prompt: &str, refs: &[(String, Vec<u8>)], size: &str, quality: &str, compression: u8) -> Result<(Vec<u8>, Usage), String> {
    let key = std::env::var("OPENAI_API_KEY").map_err(|_| "OPENAI_API_KEY is not set".to_string())?;
    let model = std::env::var("COMIC_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.into());
    let resp: serde_json::Value = if refs.is_empty() {
        http.post("https://api.openai.com/v1/images/generations").bearer_auth(&key)
            .json(&serde_json::json!({"model": model, "prompt": prompt, "size": size, "quality": quality, "output_format": "webp", "output_compression": compression}))
            .send().await.map_err(|e| e.without_url().to_string())?
            .json().await.map_err(|e| e.without_url().to_string())?
    } else {
        let mut form = reqwest::multipart::Form::new()
            .text("model", model).text("prompt", prompt.to_string())
            .text("size", size.to_string()).text("quality", quality.to_string()).text("output_format", "webp").text("output_compression", compression.to_string());
        for (name, bytes) in refs {
            form = form.part("image[]", reqwest::multipart::Part::bytes(bytes.clone()).file_name(name.clone()).mime_str(image_mime(name)).unwrap());
        }
        http.post("https://api.openai.com/v1/images/edits").bearer_auth(&key).multipart(form)
            .send().await.map_err(|e| e.without_url().to_string())?
            .json().await.map_err(|e| e.without_url().to_string())?
    };
    if let Some(err) = resp.get("error") {
        return Err(err["message"].as_str().unwrap_or("image API error").to_string());
    }
    let b64 = resp["data"][0]["b64_json"].as_str().ok_or("no image in the response")?;
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    let usage: Usage = serde_json::from_value(resp["usage"].clone()).unwrap_or_default();
    Ok((bytes, usage))
}

/// Load a reference image from disk or over HTTP.
#[cfg(feature = "draw")]
pub async fn load_ref(http: &reqwest::Client, src: &RefSource) -> Result<(String, Vec<u8>), String> {
    match src {
        RefSource::Path(p) => {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("ref.webp").to_string();
            Ok((name, std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?))
        }
        RefSource::Url(u) => {
            let name = u.rsplit('/').next().unwrap_or("ref.webp").to_string();
            let b = http.get(u).send().await.map_err(|e| e.without_url().to_string())?.bytes().await.map_err(|e| e.without_url().to_string())?;
            Ok((name, b.to_vec()))
        }
    }
}

/// The manifest written next to the pages: enough for any site to render
/// the book (file per page, the lettering as text for alt/captions, cost).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Book {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub style: String,
    pub size: String,
    pub quality: String,
    pub model: String,
    pub pages: Vec<BookPage>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BookPage {
    pub file: String,
    #[serde(default)]
    pub cover: bool,
    #[serde(default)]
    pub back: bool,
    /// Every word lettered on the page, in reading order (alt text).
    pub text: Vec<String>,
    /// Who is drawn on the page: the campaign's ids (`character:` when set,
    /// else the cast key), in order of first appearance.
    #[serde(default)]
    pub cast: Vec<String>,
    #[serde(default)]
    pub drawn: bool,
    /// When the current drawing was made, UTC, RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_at: Option<String>,
    /// The reference images that rode along, in the order sent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    /// The exact prompt the current drawing was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default)]
    pub usage: Usage,
}

impl Book {
    /// The manifest the script implies, before anything is drawn; `drawn`
    /// and `usage` are carried over from `existing` page by page.
    pub fn from_script(s: &Script, existing: Option<&Book>) -> Book {
        let pages = s.pages.iter().enumerate().map(|(i, p)| {
            let file = page_file(i);
            let mut text = vec![];
            if p.cover {
                text.extend(p.title.clone());
                text.extend(p.subtitle.clone());
                text.extend(p.badge.clone());
            }
            for panel in &p.panels {
                text.extend(panel.caption.clone());
                for l in &panel.say { text.push(format!("{}: {}", s.cast.get(&l.who).map(|m| m.name.clone()).unwrap_or(l.who.clone()), l.text)); }
            }
            let mut cast: Vec<String> = vec![];
            let mut credit = |k: &str| {
                let id = s.cast.get(k).and_then(|m| m.character.clone()).unwrap_or_else(|| k.to_string());
                if !cast.contains(&id) { cast.push(id); }
            };
            for k in &p.cast { credit(k); }
            for panel in &p.panels { for k in &panel.cast { credit(k); } for l in &panel.say { credit(&l.who); } }
            let old = existing.and_then(|b| b.pages.iter().find(|q| q.file == file));
            BookPage {
                file, cover: p.cover, back: p.back, text, cast,
                drawn: old.is_some_and(|o| o.drawn),
                drawn_at: old.and_then(|o| o.drawn_at.clone()),
                references: old.map(|o| o.references.clone()).unwrap_or_default(),
                prompt: old.and_then(|o| o.prompt.clone()),
                usage: old.map(|o| o.usage.clone()).unwrap_or_default(),
            }
        }).collect();
        Book { title: s.title.clone(), issue: s.issue, subtitle: s.subtitle.clone(), style: s.style.clone(), size: s.size.clone(), quality: s.quality.clone(),
            model: std::env::var("COMIC_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.into()), pages }
    }
}

pub mod print;
pub mod video;
pub mod panels;
#[cfg(feature = "draw")]
pub mod comfy;
#[cfg(feature = "letter")]
pub mod letter;

/// A model sheet of a known character in different gear: the face, hair,
/// build and bearing are the reference's; only what they wear and carry
/// changes to `outfit`. Shared by `comic wardrobe` and the bot's /wardrobe.
pub fn wardrobe_prompt(name: &str, look: &str, outfit: &str, style: &str, has_ref: bool) -> String {
    wardrobe_prompt_with(name, look, outfit, style, has_ref, &[])
}

/// The same sheet with company: `also` is anyone the request names beside
/// the subject (a companion at their feet), as (name, look, the number of
/// their reference image if one rides along). Each is drawn once, from
/// their own design, and never restyled into the subject's outfit.
pub fn wardrobe_prompt_with(name: &str, look: &str, outfit: &str, style: &str, has_ref: bool, also: &[(String, String, Option<usize>)]) -> String {
    let ground = if has_ref { "Match the character in the first reference image exactly: same face, hair, ears, skin, build, age and bearing (for a creature or a machine: the same body, materials and markings). Change ONLY the clothing, armour and gear as described. " } else { "" };
    let company = if also.is_empty() {
        "No other figures or creatures unless the description of the outfit asks for one. ".to_string()
    } else {
        let each: Vec<String> = also.iter().map(|(n, l, pic)| {
            let pictured = pic.map(|i| format!(", drawn exactly as in reference image {i} (that image is a model sheet: use its design, not its layout)")).unwrap_or_default();
            format!("{n}{pictured}: {}", l.trim_end_matches('.'))
        }).collect();
        format!("Also in the picture, once each, at true scale beside the full-body views, as the outfit description places them: {}. They keep their own design and are not dressed in the outfit. Nobody else appears. ", each.join("; "))
    };
    format!("{ground}Scene: a character model sheet for an animated series, on a plain flat light-grey background: {name}. Full-body front view, three-quarter view and back view standing side by side in a neutral pose, plus two head close-ups with different expressions. The character: {}. Dressed and equipped for this sheet as: {}. {company}Same character in every view, same new outfit in every view, same proportions. No text, labels, or lettering anywhere.\nStyle: {style}", look.trim_end_matches('.'), outfit.trim().trim_end_matches('.'))
}

pub fn page_file(index: usize) -> String { format!("page-{:02}.webp", index + 1) }

/// Now, as an RFC 3339 UTC timestamp, without a date dependency.
pub fn utc_now_rfc3339() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The XMP packet stamped into a page: title, the lettering as the
/// description, the cast as subjects, the drawing date and tool, and the
/// book, issue and page under a `comic` namespace. Standard enough that
/// Finder, Lightroom and exiftool all read it.
pub fn page_xmp(book: &Book, page: &BookPage, page_no: usize, cast_names: &[String]) -> String {
    let title = match book.issue { Some(n) => format!("{} No. {n}, {}", book.title, if page.cover { "cover".to_string() } else { format!("page {page_no}") }), None => book.title.clone() };
    let subjects: String = cast_names.iter().map(|n| format!("<rdf:li>{}</rdf:li>", xml_escape(n))).collect();
    format!(r#"<?xpacket begin="{}" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:comic="https://ondergang.eternaltuesday.com/ns/comic/1.0/"
 xmp:CreateDate="{}" xmp:CreatorTool="comic ({})" comic:book="{}" comic:issue="{}" comic:page="{}" comic:cover="{}" comic:style="{}">
<dc:title><rdf:Alt><rdf:li xml:lang="x-default">{}</rdf:li></rdf:Alt></dc:title>
<dc:description><rdf:Alt><rdf:li xml:lang="x-default">{}</rdf:li></rdf:Alt></dc:description>
<dc:subject><rdf:Bag>{}</rdf:Bag></dc:subject>
</rdf:Description></rdf:RDF></x:xmpmeta>
<?xpacket end="w"?>"#,
        "\u{feff}",
        page.drawn_at.as_deref().unwrap_or(""), xml_escape(&book.model), xml_escape(&book.title),
        book.issue.map(|n| n.to_string()).unwrap_or_default(), page_no, page.cover, xml_escape(&book.style),
        xml_escape(&title), xml_escape(&page.text.join(" / ")), subjects)
}

/// A WebP with an XMP chunk set (replacing any existing one). WebP is a
/// RIFF container: a simple `VP8 `/`VP8L` file needs a `VP8X` header added
/// with the XMP flag and the canvas size; an extended file just gets the
/// flag and the chunk. `size` is WIDTHxHEIGHT for the header.
pub fn with_xmp(webp: &[u8], xmp: &str, size: &str) -> Result<Vec<u8>, String> {
    if webp.len() < 12 || &webp[0..4] != b"RIFF" || &webp[8..12] != b"WEBP" { return Err("not a WebP".into()); }
    let (w, h) = size.split_once('x').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))).ok_or("bad size")?;
    // Walk the chunks, dropping any old XMP.
    let mut chunks: Vec<(&[u8], &[u8])> = vec![];
    let mut i = 12;
    while i + 8 <= webp.len() {
        let id = &webp[i..i + 4];
        let len = u32::from_le_bytes([webp[i + 4], webp[i + 5], webp[i + 6], webp[i + 7]]) as usize;
        let end = (i + 8 + len).min(webp.len());
        if id != b"XMP " { chunks.push((id, &webp[i + 8..end])); }
        i = i + 8 + len + (len & 1);
    }
    let mut vp8x: Vec<u8> = match chunks.iter().find(|(id, _)| *id == b"VP8X") {
        Some((_, data)) => data.to_vec(),
        None => {
            let mut d = vec![0u8; 10];
            d[4..7].copy_from_slice(&(w - 1).to_le_bytes()[..3]);
            d[7..10].copy_from_slice(&(h - 1).to_le_bytes()[..3]);
            d
        }
    };
    vp8x[0] |= 0x04; // XMP present
    let mut out: Vec<u8> = Vec::with_capacity(webp.len() + xmp.len() + 64);
    out.extend_from_slice(b"RIFF\0\0\0\0WEBP");
    let put = |out: &mut Vec<u8>, id: &[u8], data: &[u8]| {
        out.extend_from_slice(id);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        if data.len() & 1 == 1 { out.push(0); }
    };
    put(&mut out, b"VP8X", &vp8x);
    for (id, data) in &chunks { if *id != b"VP8X" { put(&mut out, id, data); } }
    put(&mut out, b"XMP ", xmp.as_bytes());
    let riff_len = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff_len.to_le_bytes());
    Ok(out)
}

/// The XMP packet already in a WebP, if any.
pub fn read_xmp(webp: &[u8]) -> Option<String> {
    let mut i = 12;
    while i + 8 <= webp.len() {
        let id = &webp[i..i + 4];
        let len = u32::from_le_bytes([webp[i + 4], webp[i + 5], webp[i + 6], webp[i + 7]]) as usize;
        if id == b"XMP " { return String::from_utf8(webp[i + 8..(i + 8 + len).min(webp.len())].to_vec()).ok(); }
        i = i + 8 + len + (len & 1);
    }
    None
}

/// A self-contained reader: the pages stacked, the lettering as alt text,
/// arrow keys to turn. Dark, quiet, no external assets, so it can be dropped
/// into any static site as-is.
pub fn reader_html(book: &Book) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let mut pages = String::new();
    for (i, p) in book.pages.iter().enumerate() {
        if !p.drawn { continue; }
        pages.push_str(&format!(
            "<figure class=\"page\" id=\"p{}\"><img src=\"{}\" alt=\"{}\" loading=\"{}\" decoding=\"async\"><figcaption>{}</figcaption></figure>\n",
            i + 1, esc(&p.file), esc(&p.text.join(" / ")), if i < 2 { "eager" } else { "lazy" }, if p.cover { "cover".to_string() } else { format!("page {}", i + 1) }));
    }
    let title = esc(&book.title);
    let sub = book.subtitle.as_deref().map(esc).unwrap_or_default();
    format!(r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}{}</title>
<style>
:root {{ color-scheme: dark; }}
body {{ margin: 0; background: #0b0a10; color: #cfc9bf; font: 15px/1.4 Georgia, serif; }}
header {{ max-width: 56rem; margin: 0 auto; padding: 1.5rem 1rem .5rem; }}
h1 {{ font-size: 1.4rem; margin: 0; letter-spacing: .02em; }} h1 small {{ display: block; font-size: .9rem; color: #8d8578; font-weight: normal; }}
main {{ max-width: 56rem; margin: 0 auto; padding: 0 1rem 3rem; }}
.page {{ margin: 0 0 1.25rem; }}
.page img {{ width: 100%; height: auto; display: block; border-radius: 4px; box-shadow: 0 8px 30px rgba(0,0,0,.6); }}
figcaption {{ font-size: .75rem; color: #6f6860; text-align: right; padding: .25rem .1rem 0; }}
p.note {{ color: #8d8578; font-style: italic; }}
</style></head>
<body><header><h1>{title}<small>{sub}</small></h1></header>
<main>
{}
</main>
<script>
(function(){{var ps=[].slice.call(document.querySelectorAll('.page'));function cur(){{var y=window.scrollY+8;var i=0;ps.forEach(function(p,k){{if(p.offsetTop<=y)i=k;}});return i;}}
addEventListener('keydown',function(e){{if(e.key==='ArrowRight'||e.key==='PageDown'){{var n=ps[Math.min(cur()+1,ps.length-1)];if(n){{n.scrollIntoView({{behavior:'smooth'}});e.preventDefault();}}}}
if(e.key==='ArrowLeft'||e.key==='PageUp'){{var n=ps[Math.max(cur()-1,0)];if(n){{n.scrollIntoView({{behavior:'smooth'}});e.preventDefault();}}}}}});}})();
</script></body></html>
"#, book.subtitle.as_deref().map(|s| format!(" · {}", esc(s))).unwrap_or_default(),
        if pages.is_empty() { "<p class=\"note\">Nothing drawn yet.</p>".to_string() } else { pages })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wardrobe_prompt_keeps_the_person_and_changes_the_gear() {
        let p = wardrobe_prompt("Doom McGloomface", "drow paladin, long white hair.", "full plate with a wolf-head helm", "ink", true);
        assert!(p.starts_with("Match the character in the first reference image exactly"));
        assert!(p.contains("No other figures or creatures unless"));
        assert!(p.contains("Dressed and equipped for this sheet as: full plate with a wolf-head helm."), "{p}");
        assert!(p.contains("The character: drow paladin, long white hair."));
        assert!(!wardrobe_prompt("X", "y", "z", "s", false).contains("reference image"));
    }

    #[test]
    fn a_companion_on_a_wardrobe_sheet_keeps_their_own_design() {
        let also = [("Ohm".to_string(), "a copper sphere on four crab legs.".to_string(), Some(2)), ("Pi".to_string(), "a spoon".to_string(), None)];
        let p = wardrobe_prompt_with("Ruby", "half-elf artificer", "a winter coat, Ohm at her feet", "ink", true, &also);
        assert!(p.contains("Ohm, drawn exactly as in reference image 2"), "{p}");
        assert!(p.contains("a copper sphere on four crab legs; Pi: a spoon."), "{p}");
        assert!(p.contains("not dressed in the outfit"));
        assert!(!p.contains("No other figures or creatures unless"));
    }

    fn script() -> Script {
        yaml_serde::from_str(r#"
title: The Afterdark
issue: 3
subtitle: "Episode III"
style: eclipse
styles: { eclipse: "1990s anime cel." }
cast:
  radek: { name: Radek, look: "human wizard, clean-shaven, black hair", portrait: refs/radek.webp }
  doom: { name: Doom McGloomface, look: "drow paladin", portrait: https://example.test/doom.jpeg }
  gerald: { name: Gerald, look: "a frog." }
pages:
  - cover: true
    title: "THE AFTERDARK"
    subtitle: "Episode III: What the Dark Remembers"
    badge: "No. 3"
    scene: "the party descends."
    cast: [radek, doom]
  - rows: [2, 1]
    panels:
      - scene: "the bridge."
        cast: [radek]
        caption: "You reached the bridge."
      - scene: "the frog."
        cast: [gerald]
        say: [{ who: gerald, text: "..." }]
      - scene: "Doom answers."
        say: [{ who: doom, text: "A MAP." }]
"#).unwrap()
    }

    #[test]
    fn check_passes_a_sound_script_and_names_what_is_wrong() {
        let dir = std::env::temp_dir().join(format!("comic-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("refs")).unwrap();
        std::fs::write(dir.join("refs/radek.webp"), b"x").unwrap();
        let s = script();
        assert_eq!(s.check(&dir), Vec::<String>::new());

        let mut bad = s.clone();
        bad.pages[1].rows = vec![2, 2];
        bad.pages[1].panels[0].cast.push("nobody".into());
        bad.pages[1].panels[2].say[0].text = "a \"quoted\" line".into();
        bad.style = "noir".into();
        let errs = bad.check(&dir);
        assert!(errs.iter().any(|e| e.contains("rows [2, 2] sum to 4")), "{errs:?}");
        assert!(errs.iter().any(|e| e.contains("cast 'nobody'")), "{errs:?}");
        assert!(errs.iter().any(|e| e.contains("double quote")), "{errs:?}");
        assert!(errs.iter().any(|e| e.contains("style 'noir'")), "{errs:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_panel_page_quotes_every_word_and_orders_the_references() {
        let s = script();
        let c = s.compile(1, Path::new("/book"), 1, false).unwrap();
        // Cast lines once each, first appearance first; the frog has no portrait.
        assert!(c.text.starts_with("Radek (human wizard, clean-shaven, black hair): match the reference image.\nGerald: a frog.\nDoom McGloomface (drow paladin): match the reference image.\n"), "{}", c.text);
        assert_eq!(c.refs, vec![RefSource::Path(PathBuf::from("/book/refs/radek.webp")), RefSource::Url("https://example.test/doom.jpeg".into())]);
        assert!(c.text.contains(CONTINUITY));
        assert!(c.text.contains("a complete comic-book page of 3 panels"));
        assert!(c.text.contains("row 1 has two equal panels side by side; row 2 is one panel spanning the full width"));
        assert!(c.text.contains("Panel 1 (row 1, left): the bridge.  Only Radek appears in this panel; no other named character does.  A yellow caption box says exactly: \"You reached the bridge.\""), "{}", c.text);
        assert!(c.text.contains("Panel 3 (row 2, full width): Doom answers.  Doom McGloomface has a speech bubble"), "a panel with no cast list gets no exclusivity line");
        assert!(c.text.contains("Panel 2 (row 1, right): the frog.  Only Gerald appears in this panel; no other named character does.  Gerald has a speech bubble that says exactly: \"...\""), "{}", c.text);
        assert!(c.text.contains("Panel 3 (row 2, full width): Doom answers.  Doom McGloomface has a speech bubble that says exactly: \"A MAP.\""));
        assert!(c.text.ends_with("Style: 1990s anime cel."));
        assert!(c.text.contains(LETTERING_RULES));
    }

    #[test]
    fn a_cover_letters_title_subtitle_and_badge_and_never_rides_a_previous_page() {
        let s = script();
        let c = s.compile(0, Path::new("/book"), 2, true).unwrap();
        assert!(!c.text.contains(CONTINUITY), "page 1 has no previous page");
        assert!(!c.text.contains(TEMPLATE_NOTE), "a cover never takes a template");
        assert!(c.text.contains("A cover carries no speech bubbles"));
        assert!(c.text.contains("the front cover of a comic book. the party descends.  Across the top, large stylized title lettering that says exactly: \"THE AFTERDARK\"  Beneath it, smaller lettering that says exactly: \"Episode III: What the Dark Remembers\"  In the bottom-right corner, a small circular badge that says exactly: \"No. 3\""), "{}", c.text);
        assert_eq!(c.refs.len(), 2);
    }

    #[test]
    fn set_lettering_asks_for_clean_art_and_never_quotes_the_words() {
        let s = script();
        for i in 0..s.pages.len() {
            let c = s.compile_with(i, Path::new("."), 0, false, Lettering::Set).unwrap();
            assert!(c.text.contains(NO_LETTERING) && !c.text.contains("says exactly"), "page {}: {}", i + 1, c.text);
            assert_eq!(c.refs, s.compile(i, Path::new("."), 0, false).unwrap().refs);
        }
    }

    #[test]
    fn a_panel_prompt_is_short_and_names_only_its_own_cast() {
        let s = script();
        let (i, page) = s.pages.iter().enumerate().find(|(_, p)| !p.cover && !p.panels.is_empty()).unwrap();
        for k in 0..page.panels.len() {
            let c = s.compile_panel(i, k, Path::new("."), true).unwrap();
            let whole = s.compile(i, Path::new("."), 0, false).unwrap();
            assert!(c.text.contains(page.panels[k].scene.trim()) && c.text.contains(NO_LETTERING) && c.text.contains("LAST reference image"));
            assert!(!c.text.contains("says exactly") && c.refs.len() <= whole.refs.len());
            for (j, other) in page.panels.iter().enumerate() { if j != k && other.scene != page.panels[k].scene { assert!(!c.text.contains(other.scene.trim())); } }
        }
        assert!(s.compile_panel(i, 99, Path::new("."), false).is_err());
    }

    #[test]
    fn continuity_can_be_switched_off_per_page() {
        let mut s = script();
        s.pages[1].continuity = Some(false);
        assert!(!s.compile(1, Path::new("/b"), 1, false).unwrap().text.contains(CONTINUITY));
    }

    #[test]
    fn two_earlier_pages_means_the_cover_and_the_previous_page() {
        let s = script();
        let c = s.compile(1, Path::new("/b"), 2, false).unwrap();
        assert!(c.text.contains(CONTINUITY2) && !c.text.contains(CONTINUITY));
    }

    #[test]
    fn the_manifest_carries_the_lettering_and_keeps_what_was_drawn() {
        let s = script();
        let mut b = Book::from_script(&s, None);
        assert_eq!(b.pages.len(), 2);
        assert_eq!(b.pages[0].text, vec!["THE AFTERDARK", "Episode III: What the Dark Remembers", "No. 3"]);
        assert_eq!(b.pages[1].text, vec!["You reached the bridge.", "Gerald: ...", "Doom McGloomface: A MAP."]);
        b.pages[1].drawn = true;
        let again = Book::from_script(&s, Some(&b));
        assert!(again.pages[1].drawn && !again.pages[0].drawn);
        let html = reader_html(&again);
        assert!(html.contains("page-02.webp") && !html.contains("page-01.webp"), "only drawn pages are shown");
        assert!(html.contains("Gerald: ... / Doom McGloomface: A MAP."));
    }

    #[test]
    fn a_sheet_grounds_a_member_without_a_portrait_and_a_template_leads_the_prompt() {
        let dir = std::env::temp_dir().join(format!("comic-sheet-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sheets")).unwrap();
        std::fs::write(dir.join("sheets/gerald.webp"), b"x").unwrap();
        let s = script();
        assert_eq!(s.unsheeted(&dir), Vec::<String>::new(), "gerald is sheeted by convention");
        let c = s.compile(1, &dir, 0, true).unwrap();
        assert!(c.text.starts_with(TEMPLATE_NOTE), "{}", c.text);
        assert!(c.text.contains("Gerald (a frog.): match the character model sheet"));
        assert_eq!(c.refs[1], RefSource::Path(dir.join("sheets/gerald.webp")));
        let (prompt, refs) = s.sheet_prompt("gerald", &dir).unwrap();
        assert!(prompt.contains("character model sheet") && prompt.contains("Gerald") && prompt.contains("No text"));
        assert!(refs.is_empty() && !prompt.contains("reference image"), "a look-only member has no reference");
        let (prompt, refs) = s.sheet_prompt("radek", &dir).unwrap();
        assert!(prompt.starts_with("Match the character in the reference image"), "{prompt}");
        assert_eq!(refs, vec![RefSource::Path(dir.join("refs/radek.webp"))]);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(script().unsheeted(Path::new("/nowhere")), vec!["gerald".to_string()]);
    }

    #[test]
    fn poses_sheets_ride_along_after_designs_and_never_past_the_image_limit() {
        let dir = std::env::temp_dir().join(format!("comic-poses-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sheets")).unwrap();
        std::fs::write(dir.join("sheets/gerald.webp"), b"x").unwrap();
        std::fs::write(dir.join("sheets/gerald-poses.webp"), b"x").unwrap();
        std::fs::write(dir.join("sheets/radek-poses.webp"), b"x").unwrap();
        let s = script();
        assert_eq!(s.unposed(&dir), vec!["doom".to_string()], "doom has a portrait but no poses sheet");
        let c = s.compile(1, &dir, 0, false).unwrap();
        // designs: radek portrait, gerald sheet, doom portrait; then poses: radek, gerald
        assert_eq!(c.refs.len(), 5, "{:?}", c.refs);
        assert_eq!(c.refs[3], RefSource::Path(dir.join("sheets/radek-poses.webp")));
        assert!(c.text.contains("Expression and pose sheets are also provided for Radek, Gerald"), "{}", c.text);
        assert!(c.text.contains(ACTING_RULES));
        let (prompt, refs) = s.poses_prompt("radek", &dir).unwrap();
        assert!(prompt.contains("six head-and-shoulders studies") && prompt.contains("five full-body action poses"));
        assert_eq!(refs.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_template_is_a_valid_png_with_the_right_dimensions() {
        let png = template_png("64x96", &[2, 1]).unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[16..24], &[0, 0, 0, 64, 0, 0, 0, 96]);
        assert_eq!(png[24], 8, "8-bit"); assert_eq!(png[25], 0, "greyscale");
        assert_eq!(page_rows(&script().pages[1]), vec![2, 1]);
    }

    #[test]
    fn the_manifest_credits_the_cast_by_campaign_id() {
        let s = script();
        let b = Book::from_script(&s, None);
        assert_eq!(b.pages[0].cast, vec!["radek", "doom"]);
        assert_eq!(b.pages[1].cast, vec!["radek", "gerald", "doom"], "say lines credit the speaker too");
    }

    #[test]
    fn a_page_is_stamped_with_xmp_and_can_be_read_back() {
        // A minimal simple-format WebP: RIFF + a fake VP8 chunk of 3 bytes (odd, so padded).
        let mut webp = b"RIFF\0\0\0\0WEBPVP8 \x03\0\0\0abc\0".to_vec();
        let len = (webp.len() - 8) as u32; webp[4..8].copy_from_slice(&len.to_le_bytes());
        let s = script();
        let mut b = Book::from_script(&s, None);
        b.pages[1].drawn_at = Some("2026-11-22T05:00:00Z".into());
        let xmp = page_xmp(&b, &b.pages[1], 2, &["Radek".into(), "Gerald".into()]);
        assert!(xmp.contains("The Afterdark No. 3, page 2") && xmp.contains("<rdf:li>Gerald</rdf:li>") && xmp.contains("comic:page=\"2\""));
        let stamped = with_xmp(&webp, &xmp, "64x96").unwrap();
        assert_eq!(&stamped[12..16], b"VP8X");
        assert_eq!(stamped[20] & 0x04, 0x04, "XMP flag set");
        assert_eq!(&stamped[24..27], &63u32.to_le_bytes()[..3], "canvas width - 1");
        assert_eq!(read_xmp(&stamped).as_deref(), Some(xmp.as_str()));
        // Stamping again replaces rather than duplicates.
        let again = with_xmp(&stamped, "<x/>", "64x96").unwrap();
        assert_eq!(read_xmp(&again).as_deref(), Some("<x/>"));
        assert_eq!(again.windows(4).filter(|w| w == b"XMP ").count(), 1);
        let riff_len = u32::from_le_bytes([again[4], again[5], again[6], again[7]]) as usize;
        assert_eq!(riff_len, again.len() - 8);
    }

    #[test]
    fn the_clock_reads_as_rfc3339() {
        let t = utc_now_rfc3339();
        assert_eq!(t.len(), 20, "{t}");
        assert!(t.starts_with("20") && t.ends_with('Z') && &t[10..11] == "T");
    }

    #[test]
    fn sizes_follow_the_api_rules() {
        assert!(valid_size("1024x1536") && valid_size("1664x2496") && valid_size("3840x1280"));
        assert!(!valid_size("1000x1536") && !valid_size("1024x4096") && !valid_size("square"));
    }
}
