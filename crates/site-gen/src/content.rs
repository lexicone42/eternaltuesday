//! Frontmatter + markdown loading.
//!
//! Reads the SAME content directory the Astro site uses
//! (apps/afterdark/src/content) — one source of truth, two generators.

use pulldown_cmark::{Options, Parser, html};
use serde::de::DeserializeOwned;
use std::error::Error;
use std::fs;
use std::path::Path;

/// A parsed content entry: typed frontmatter + rendered markdown body.
pub struct Entry<T> {
    /// Slug derived from the filename (matches Astro's entry id).
    pub slug: String,
    pub meta: T,
    /// Markdown body rendered to HTML.
    pub body_html: String,
}

/// Split a markdown file into (yaml frontmatter, body).
fn split_frontmatter(raw: &str) -> Result<(&str, &str), String> {
    let rest = raw
        .strip_prefix("---")
        .ok_or("missing opening frontmatter delimiter")?;
    let end = rest
        .find("\n---")
        .ok_or("missing closing frontmatter delimiter")?;
    let (fm, body) = rest.split_at(end);
    Ok((fm, body.trim_start_matches("\n---")))
}

/// Load every `.md` file in `dir` as an `Entry<T>`. Any file that fails to
/// parse fails the whole build with the path and error — the zod behaviour,
/// but at compile-time-checked field access downstream.
pub fn load_collection<T: DeserializeOwned>(dir: &Path) -> Result<Vec<Entry<T>>, Box<dyn Error>> {
    let mut entries = Vec::new();
    if !dir.exists() {
        return Ok(entries);
    }
    let mut paths: Vec<_> = fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    paths.sort();

    for path in paths {
        let raw = fs::read_to_string(&path)?;
        let (fm, body) = split_frontmatter(&raw)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let meta: T = yaml_serde::from_str(fm)
            .map_err(|e| format!("{}: frontmatter: {e}", path.display()))?;
        let slug = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("{}: bad filename", path.display()))?
            .to_string();
        entries.push(Entry {
            slug,
            meta,
            body_html: markdown_to_html(body),
        });
    }
    Ok(entries)
}

/// Normalize a display name for matching: curly apostrophes (SRD style)
/// and straight apostrophes (D&D Beyond imports) must compare equal.
pub fn normalize_name(s: &str) -> String {
    let s = s.replace('\u{2019}', "'");
    SRD_RENAMES
        .iter()
        .find(|(from, _)| from.eq_ignore_ascii_case(&s))
        .map(|(_, to)| (*to).to_string())
        .unwrap_or(s)
}

/// D&D Beyond (and players) use the 2024 PHB names; SRD 5.2 dropped the
/// wizards' names from these spells. Both spellings resolve to one page.
const SRD_RENAMES: &[(&str, &str)] = &[
    ("Tasha's Hideous Laughter", "Hideous Laughter"),
    ("Melf's Acid Arrow", "Acid Arrow"),
    ("Mordenkainen's Magnificent Mansion", "Magnificent Mansion"),
    ("Mordenkainen's Private Sanctum", "Private Sanctum"),
    ("Mordenkainen's Faithful Hound", "Faithful Hound"),
    ("Mordenkainen's Sword", "Arcane Sword"),
    ("Leomund's Tiny Hut", "Tiny Hut"),
    ("Leomund's Secret Chest", "Secret Chest"),
    ("Otto's Irresistible Dance", "Irresistible Dance"),
    ("Otiluke's Resilient Sphere", "Resilient Sphere"),
    ("Otiluke's Freezing Sphere", "Freezing Sphere"),
    ("Rary's Telepathic Bond", "Telepathic Bond"),
    ("Drawmij's Instant Summons", "Instant Summons"),
    ("Nystul's Magic Aura", "Arcanist's Magic Aura"),
    ("Tenser's Floating Disk", "Floating Disk"),
    ("Evard's Black Tentacles", "Black Tentacles"),
    ("Bigby's Hand", "Arcane Hand"),
];

/// Render markdown to HTML. Raw inline HTML in the source (used for links in
/// some entity bodies) passes through, matching Astro's markdown pipeline.
pub fn markdown_to_html(md: &str) -> String {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_SMART_PUNCTUATION;
    let parser = Parser::new_ext(md, opts);
    let mut out = String::new();
    html::push_html(&mut out, parser);
    // Body art sits below the fold; the header portrait (rendered by the
    // template, not here) stays eager.
    out.replace("<img src=", "<img loading=\"lazy\" decoding=\"async\" src=")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// The frontmatter splitter must never panic, whatever bytes arrive.
        #[test]
        fn split_never_panics(s in ".*") {
            let _ = split_frontmatter(&s);
        }

        /// Any (frontmatter, body) pair without a delimiter collision splits
        /// back into exactly its parts.
        #[test]
        fn split_roundtrip(fm in "[a-zA-Z0-9: ]{0,64}", body in "[^\u{0}]{0,128}") {
            prop_assume!(!fm.contains("\n---"));
            prop_assume!(!body.starts_with("---"));
            let doc = format!("---{fm}\n---{body}");
            let (got_fm, got_body) = split_frontmatter(&doc).unwrap();
            prop_assert_eq!(got_fm, fm.as_str());
            prop_assert_eq!(got_body, body.as_str());
        }

        /// Markdown rendering must never panic on arbitrary input.
        #[test]
        fn markdown_never_panics(s in ".{0,256}") {
            let _ = markdown_to_html(&s);
        }
    }
}
