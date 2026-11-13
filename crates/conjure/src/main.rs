//! conjure — summon campaign art from gpt-image-2.6-sunburst, grounded in the content
//! model. Characters' descriptions become prompt preambles; their PORTRAITS
//! ride along as reference images (the edits endpoint), so the generated
//! scene keeps everyone on-model.
//!
//!   conjure radek doom "Doom watches from afar, aghast, as Radek \
//!     hunches over the orb" [--style afterdark] [--quality medium] \
//!     [--size 1536x1024] [--ref extra.png] [--out name]
//!
//! Output lands on ~/Desktop as conjure-<name>.png for judgment. Nothing is
//! published; the human curates. Requires OPENAI_API_KEY (source ~/.zshenv).
//! Cost ballpark: low ~$0.02, medium ~$0.07, high ~$0.21 per 1024x1024.

use base64::Engine;
use serde_json::Value;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const STYLES: &[(&str, &str)] = &[
    ("afterdark", "Dark fantasy oil painting: deep blacks, crimson candlelight and red rim lighting, painterly, dramatic chiaroscuro, rich detail. The setting is whatever the scene describes, rendered in that light. The mood of a campaign called The Afterdark."),
    ("eclipse", "1990s dark fantasy anime cel animation still: hand-painted cels, bold clean ink outlines, dramatic muted palette pierced by searing red accents, moody rim backlighting, subtle film grain and screen-tone shading, expressive faces, in the lineage of grim OVA fantasy epics."),
    ("pastoral", "Sunlit storybook painting in the style of a gentle animated film: rolling green hills, soft clouds, warm light, wildflowers — an incongruously lovely retelling."),
    ("venice", "Sun-bleached comic illustration of a modern boardwalk by the sea, palm trees, pastel storefronts, detailed linework, one impossible fantasy element treated as completely normal."),
];

struct CharacterRef {
    name: String,
    line: String,
    portrait: Option<PathBuf>,
}

/// Minimal frontmatter scrape — enough grounding without a YAML dependency.
fn load_character(repo: &Path, slug: &str) -> Result<CharacterRef> {
    let path = repo.join("content/characters").join(format!("{slug}.md"));
    let raw = std::fs::read_to_string(&path)
        .map_err(|_| format!("no character {slug} (looked at {})", path.display()))?;
    let field = |key: &str| -> Option<String> {
        raw.lines()
            .find(|l| l.starts_with(&format!("{key}:")))
            .map(|l| l[key.len() + 1..].trim().to_string())
    };
    let name = field("name").unwrap_or_else(|| slug.to_string());
    let mut bits = vec![];
    for k in ["race", "class", "subclass"] {
        if let Some(v) = field(k) {
            bits.push(v);
        }
    }
    let desc = field("appearance").or_else(|| field("description")).unwrap_or_default();
    let portrait = field("portrait")
        .map(|p| repo.join("public").join(p.trim_start_matches('/')))
        .filter(|p| p.exists());
    Ok(CharacterRef {
        line: format!("{name} ({}): {desc}", bits.join(" ")),
        name,
        portrait,
    })
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("conjure: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let key = std::env::var("OPENAI_API_KEY")
        .map_err(|_| "OPENAI_API_KEY not set (source ~/.zshenv)")?;
    let all: Vec<String> = std::env::args().skip(1).collect();

    // Flags out, positionals left: slugs... then the scene (last positional).
    let mut positional: Vec<String> = vec![];
    let mut skip = false;
    let mut extra_refs: Vec<PathBuf> = vec![];
    for (i, a) in all.iter().enumerate() {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            if a == "--ref" {
                if let Some(v) = all.get(i + 1) {
                    extra_refs.push(PathBuf::from(v));
                }
            }
            skip = true;
            continue;
        }
        positional.push(a.clone());
    }
    if positional.len() < 2 {
        eprintln!("usage: conjure <slug>... \"scene\" [--style afterdark] [--quality low|medium|high] [--size WxH] [--ref img]... [--out name]");
        std::process::exit(2);
    }
    let scene = positional.pop().unwrap();
    let slugs = positional;

    let style_name = arg(&all, "--style").unwrap_or_else(|| "afterdark".into());
    let style = STYLES.iter().find(|(n, _)| *n == style_name)
        .map(|(_, s)| *s)
        .ok_or_else(|| format!("unknown style {style_name} (have: {})",
            STYLES.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")))?;
    let quality = arg(&all, "--quality").unwrap_or_else(|| "medium".into());
    let size = arg(&all, "--size").unwrap_or_else(|| "1024x1024".into());

    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
    let chars: Vec<CharacterRef> = slugs.iter()
        .map(|s| load_character(&repo, s))
        .collect::<Result<_>>()?;

    // Assemble the grounded prompt: who they are, the scene, the house style.
    let preamble: Vec<String> = chars.iter().map(|c| c.line.clone()).collect();
    let ref_note = if chars.iter().any(|c| c.portrait.is_some()) || !extra_refs.is_empty() {
        "Match each character's appearance to the reference images provided. "
    } else {
        ""
    };
    let prompt = format!("{}\nScene: {scene}\n{ref_note}Style: {style}", preamble.join("\n"));
    eprintln!("--- prompt ---\n{prompt}\n--------------");

    let refs: Vec<PathBuf> = chars.iter().filter_map(|c| c.portrait.clone())
        .chain(extra_refs)
        .collect();
    for r in &refs {
        eprintln!("reference: {}", r.display());
    }

    // With references -> edits endpoint (multipart); without -> generations.
    let client = reqwest::Client::new();
    let resp: Value = if refs.is_empty() {
        client.post("https://api.openai.com/v1/images/generations")
            .bearer_auth(&key)
            .json(&serde_json::json!({
                "model": "gpt-image-2.6-sunburst", "prompt": prompt,
                "size": size, "quality": quality
            }))
            .send().await?.json().await?
    } else {
        let mut form = reqwest::multipart::Form::new()
            .text("model", "gpt-image-2.6-sunburst")
            .text("prompt", prompt.clone())
            .text("size", size.clone())
            .text("quality", quality.clone());
        for r in &refs {
            let bytes = std::fs::read(r)?;
            let fname = r.file_name().unwrap().to_string_lossy().to_string();
            let mime = if fname.ends_with(".png") { "image/png" } else { "image/jpeg" };
            form = form.part("image[]", reqwest::multipart::Part::bytes(bytes)
                .file_name(fname).mime_str(mime)?);
        }
        client.post("https://api.openai.com/v1/images/edits")
            .bearer_auth(&key)
            .multipart(form)
            .send().await?.json().await?
    };

    if let Some(err) = resp.get("error") {
        return Err(format!("API error: {}", err["message"].as_str().unwrap_or("?")).into());
    }
    let b64 = resp["data"][0]["b64_json"].as_str().ok_or("no image in response")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64)?;

    let default_name = chars.iter().map(|c| c.name.split_whitespace().next().unwrap_or("x").to_lowercase())
        .collect::<Vec<_>>().join("-");
    let out_name = arg(&all, "--out").unwrap_or(default_name);
    let out = PathBuf::from(std::env::var("HOME")?).join("Desktop").join(format!("conjure-{out_name}.png"));
    std::fs::write(&out, &bytes)?;
    eprintln!("conjured -> {} ({} KB, quality {quality})", out.display(), bytes.len() / 1024);
    Ok(())
}
