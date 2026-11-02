//! srd-import — pull SRD reference content into typed markdown collections.
//!
//!   srd-import monsters   # SRD 5.1 bestiary (334) -> content/monsters/
//!   srd-import items      # SRD 5.2.1 magic items (262) -> content/magic-items/
//!   srd-import spells     # SRD 5.2 spells (339) -> content/spells/ (keeps existing slugs)
//!
//! Data source: dnd5eapi.co. Provenance is labeled honestly per collection:
//! the API's 2024 (SRD 5.2.x) bestiary is a 3-entry skeleton as of 2026-07,
//! so monsters come from the 2014 (SRD 5.1) data and say so; magic items come
//! from the complete 2024 endpoint. Both are CC-BY-4.0 — the reference page
//! carries the attribution.
//!
//! One-time importer: output is committed content, validated by site-gen's
//! strict schemas and content-integrity deploy gates.

use serde::Deserialize;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const API: &str = "https://www.dnd5eapi.co";

fn q(s: &str) -> String {
    serde_json::to_string(s).expect("infallible")
}

fn get_json<T: serde::de::DeserializeOwned>(path: &str) -> Result<T> {
    Ok(ureq::get(format!("{API}{path}"))
        .header("User-Agent", "eternaltuesday-srd-import")
        .call()?
        .body_mut()
        .read_json()?)
}

#[derive(Deserialize)]
struct ListResponse {
    results: Vec<ListEntry>,
}

#[derive(Deserialize)]
struct ListEntry {
    index: String,
}

// ---------------- monsters (2014 / SRD 5.1) ----------------

#[derive(Deserialize, Default)]
struct Named {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct ArmorClass {
    #[serde(default, rename = "type")]
    kind: String,
    value: i64,
}

#[derive(Deserialize)]
struct Proficiency {
    value: i64,
    proficiency: Named,
}

#[derive(Deserialize, Default)]
struct AbilityBlock {
    #[serde(default)]
    name: String,
    #[serde(default)]
    desc: String,
}

#[derive(Deserialize)]
struct Monster {
    name: String,
    size: String,
    #[serde(rename = "type")]
    creature_type: String,
    #[serde(default)]
    subtype: Option<String>,
    alignment: String,
    armor_class: Vec<ArmorClass>,
    hit_points: i64,
    #[serde(default)]
    hit_points_roll: Option<String>,
    #[serde(default)]
    hit_dice: Option<String>,
    #[serde(default)]
    speed: serde_json::Map<String, serde_json::Value>,
    strength: u8,
    dexterity: u8,
    constitution: u8,
    intelligence: u8,
    wisdom: u8,
    charisma: u8,
    #[serde(default)]
    proficiencies: Vec<Proficiency>,
    #[serde(default)]
    damage_vulnerabilities: Vec<String>,
    #[serde(default)]
    damage_resistances: Vec<String>,
    #[serde(default)]
    damage_immunities: Vec<String>,
    #[serde(default)]
    condition_immunities: Vec<Named>,
    #[serde(default)]
    senses: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    languages: String,
    challenge_rating: f64,
    #[serde(default)]
    xp: i64,
    #[serde(default)]
    special_abilities: Vec<AbilityBlock>,
    #[serde(default)]
    actions: Vec<AbilityBlock>,
    #[serde(default)]
    legendary_actions: Vec<AbilityBlock>,
    #[serde(default)]
    reactions: Vec<AbilityBlock>,
}

fn cr_label(cr: f64) -> String {
    match cr {
        0.125 => "1/8".into(),
        0.25 => "1/4".into(),
        0.5 => "1/2".into(),
        _ => format!("{}", cr as i64),
    }
}

fn monster_md(m: &Monster) -> String {
    let mut f = String::new();
    let w = &mut f;
    let _ = writeln!(w, "---");
    let _ = writeln!(w, "name: {}", q(&m.name));
    let _ = writeln!(w, "size: {}", q(&m.size));
    let _ = writeln!(w, "creatureType: {}", q(&m.creature_type));
    if let Some(st) = &m.subtype {
        let _ = writeln!(w, "subtype: {}", q(st));
    }
    let _ = writeln!(w, "alignment: {}", q(&m.alignment));
    if let Some(ac) = m.armor_class.first() {
        let _ = writeln!(w, "ac: {}", ac.value);
        if !ac.kind.is_empty() && ac.kind != "dex" {
            let _ = writeln!(w, "acNote: {}", q(&ac.kind));
        }
    }
    let _ = writeln!(w, "hp: {}", m.hit_points);
    if let Some(r) = m.hit_points_roll.as_ref().or(m.hit_dice.as_ref()) {
        let _ = writeln!(w, "hitDice: {}", q(r));
    }
    let speed: Vec<String> = m
        .speed
        .iter()
        .map(|(k, v)| {
            let v = v.as_str().unwrap_or_default();
            if k == "walk" { v.to_string() } else { format!("{k} {v}") }
        })
        .collect();
    let _ = writeln!(w, "speed: {}", q(&speed.join(", ")));

    let _ = writeln!(w, "abilityScores:");
    for (k, v) in [
        ("str", m.strength), ("dex", m.dexterity), ("con", m.constitution),
        ("int", m.intelligence), ("wis", m.wisdom), ("cha", m.charisma),
    ] {
        let _ = writeln!(w, "  {k}: {v}");
    }

    let mut saves = Vec::new();
    let mut skills = Vec::new();
    for p in &m.proficiencies {
        let name = &p.proficiency.name;
        if let Some(a) = name.strip_prefix("Saving Throw: ") {
            saves.push(format!("{a} +{}", p.value));
        } else if let Some(s) = name.strip_prefix("Skill: ") {
            skills.push(format!("{s} +{}", p.value));
        }
    }
    for (key, list) in [("savingThrows", &saves), ("skills", &skills)] {
        if !list.is_empty() {
            let _ = writeln!(w, "{key}:");
            for x in list {
                let _ = writeln!(w, "  - {}", q(x));
            }
        }
    }
    for (key, list) in [
        ("vulnerabilities", &m.damage_vulnerabilities),
        ("resistances", &m.damage_resistances),
        ("immunities", &m.damage_immunities),
    ] {
        if !list.is_empty() {
            let _ = writeln!(w, "{key}:");
            for x in list {
                let _ = writeln!(w, "  - {}", q(x));
            }
        }
    }
    if !m.condition_immunities.is_empty() {
        let _ = writeln!(w, "conditionImmunities:");
        for x in &m.condition_immunities {
            let _ = writeln!(w, "  - {}", q(&x.name));
        }
    }
    let senses: Vec<String> = m
        .senses
        .iter()
        .map(|(k, v)| {
            let k = k.replace('_', " ");
            match v {
                serde_json::Value::String(s) => format!("{k} {s}"),
                other => format!("{k} {other}"),
            }
        })
        .collect();
    if !senses.is_empty() {
        let _ = writeln!(w, "senses: {}", q(&senses.join(", ")));
    }
    if !m.languages.is_empty() {
        let _ = writeln!(w, "languages: {}", q(&m.languages));
    }
    let _ = writeln!(w, "cr: {}", q(&cr_label(m.challenge_rating)));
    let _ = writeln!(w, "xp: {}", m.xp);
    let _ = writeln!(w, "source: \"SRD 5.1\"");
    let _ = writeln!(w, "---");

    for (title, list) in [
        ("Traits", &m.special_abilities),
        ("Actions", &m.actions),
        ("Reactions", &m.reactions),
        ("Legendary Actions", &m.legendary_actions),
    ] {
        if list.is_empty() {
            continue;
        }
        let _ = writeln!(w, "\n## {title}\n");
        for a in list {
            let _ = writeln!(w, "**{}.** {}\n", a.name.trim_end_matches('.'), a.desc);
        }
    }
    f
}

// ---------------- magic items (2024 / SRD 5.2.1) ----------------

#[derive(Deserialize)]
struct MagicItem {
    name: String,
    equipment_category: Named,
    #[serde(default)]
    rarity: Named,
    #[serde(default)]
    attunement: bool,
    #[serde(default)]
    variant: bool,
    #[serde(default)]
    desc: String,
}

fn item_md(it: &MagicItem) -> String {
    let mut f = String::new();
    let w = &mut f;
    let _ = writeln!(w, "---");
    let _ = writeln!(w, "name: {}", q(&it.name));
    let _ = writeln!(w, "category: {}", q(&it.equipment_category.name));
    let _ = writeln!(w, "rarity: {}", q(&it.rarity.name));
    let _ = writeln!(w, "attunement: {}", it.attunement);
    if it.variant {
        let _ = writeln!(w, "variant: true");
    }
    let _ = writeln!(w, "source: \"SRD 5.2.1\"");
    let _ = writeln!(w, "---");
    let _ = writeln!(w);
    // The API packs the body into one string with "  \n" soft breaks; the
    // first line is a "Weapon (Rare)" style tagline we keep as emphasis.
    let mut lines = it.desc.split("  \n").map(str::trim);
    if let Some(first) = lines.next() {
        let _ = writeln!(w, "*{first}*\n");
    }
    for l in lines {
        let _ = writeln!(w, "{l}\n");
    }
    f
}

// ---------------- spells (2024 / SRD 5.2) ----------------
//
// Replaces the original PDF-scrape of the SRD 5.2 spell chapter, which lost
// ligatures ("petri ed"), hyphenated across columns ("Concentra- tion"), and
// — worst — glued neighbouring spells into one page while handing the first
// spell the last one's range/components/duration (Hold Person lived inside
// Hideous Laughter; Project Image wore Protection from Evil and Good's
// header). The API gives each spell its own structured record.

#[derive(Deserialize)]
struct Spell {
    index: String,
    name: String,
    level: u8,
    school: Named,
    casting_time: String,
    range: String,
    components: Vec<String>,
    #[serde(default)]
    material: Option<String>,
    duration: String,
    #[serde(default)]
    concentration: bool,
    #[serde(default)]
    ritual: bool,
    #[serde(default)]
    description: String,
    #[serde(default)]
    higher_level: Option<String>,
    #[serde(default)]
    classes: Vec<Named>,
}

/// The API packs the text into one string: paragraphs break on "\n" (with
/// leading indent), bullet lists ride inline as "• item • item". Tables are
/// flattened by the API itself; nothing to recover there.
fn spell_body(desc: &str) -> String {
    let mut out = String::new();
    for para in desc.split('\n').map(str::trim).filter(|p| !p.is_empty()) {
        if para.contains("• ") {
            let mut parts = para.split("• ").map(str::trim);
            if let Some(lead) = parts.next() {
                if !lead.is_empty() {
                    out.push_str(lead);
                    out.push_str("\n\n");
                }
            }
            for item in parts.filter(|i| !i.is_empty()) {
                out.push_str("- ");
                out.push_str(item);
                out.push('\n');
            }
            out.push('\n');
        } else {
            // Some records carry the upgrade paragraph inline; give it the
            // same bold lead-in the standalone `higher_level` field gets.
            let bolded = ["Cantrip Upgrade.", "Using a Higher-Level Spell Slot."]
                .iter()
                .find(|lead| para.starts_with(*lead))
                .map(|lead| format!("**{lead}**{}", &para[lead.len()..]));
            out.push_str(bolded.as_deref().unwrap_or(para));
            out.push_str("\n\n");
        }
    }
    out
}

fn spell_md(sp: &Spell) -> String {
    let mut f = String::new();
    let w = &mut f;
    let _ = writeln!(w, "---");
    let _ = writeln!(w, "name: {}", q(&sp.name));
    let _ = writeln!(w, "level: {}", sp.level);
    let _ = writeln!(w, "school: {}", q(&sp.school.name.to_lowercase()));
    let _ = writeln!(w, "castingTime: {}", q(&sp.casting_time));
    let _ = writeln!(w, "range: {}", q(&sp.range));
    let _ = writeln!(w, "components:");
    for c in &sp.components {
        let _ = writeln!(w, "  - {}", q(c));
    }
    if let Some(m) = sp.material.as_deref().filter(|m| !m.trim().is_empty()) {
        let _ = writeln!(w, "material: {}", q(m.trim()));
    }
    // Stored bare; the page template prefixes "Concentration, " itself.
    let _ = writeln!(w, "duration: {}", q(&sp.duration));
    let _ = writeln!(w, "concentration: {}", sp.concentration);
    let _ = writeln!(w, "ritual: {}", sp.ritual);
    // Meta/search blurb: the first paragraph, capped.
    let first = sp.description.split('\n').next().unwrap_or("").trim();
    let blurb: String = if first.chars().count() > 300 {
        let cut: String = first.chars().take(297).collect();
        format!("{}…", cut.trim_end())
    } else {
        first.to_string()
    };
    let _ = writeln!(w, "description: {}", q(&blurb));
    if let Some(h) = sp.higher_level.as_deref().filter(|h| !h.trim().is_empty()) {
        let _ = writeln!(w, "atHigherLevels: {}", q(h.trim()));
    }
    if !sp.classes.is_empty() {
        let _ = writeln!(w, "classes:");
        for c in &sp.classes {
            let _ = writeln!(w, "  - {}", q(&c.name));
        }
    }
    let _ = writeln!(w, "source: \"SRD 5.2\"");
    let _ = writeln!(w, "---");
    let _ = writeln!(w);
    // Body is prose only — the template renders the stat block from the
    // frontmatter, so repeating it here printed every header twice.
    w.push_str(&spell_body(&sp.description));
    if let Some(h) = sp.higher_level.as_deref().map(str::trim).filter(|h| !h.is_empty() && !sp.description.contains(h)) {
        let label = if sp.level == 0 { "Cantrip Upgrade" } else { "Using a Higher-Level Spell Slot" };
        let _ = writeln!(w, "**{label}.** {h}");
    }
    f
}

/// Name key for matching API spells to files already on disk: the PDF import
/// slugged names its own way (`hunter-s-mark`), and links may point there.
fn name_key(s: &str) -> String {
    s.replace('\u{2019}', "'").to_lowercase()
}

/// Import spells, keeping existing slugs for spells already on disk and
/// using the API index for new ones. Non-SRD pages (homebrew, summaries) are
/// never touched; SRD pages whose name the API no longer knows are reported.
fn import_spells(out_dir: &Path) -> Result<usize> {
    fs::create_dir_all(out_dir)?;
    let mut existing: std::collections::HashMap<String, std::path::PathBuf> = Default::default();
    let mut srd_on_disk: std::collections::HashSet<String> = Default::default();
    for e in fs::read_dir(out_dir)? {
        let path = e?.path();
        if path.extension().is_none_or(|x| x != "md") {
            continue;
        }
        let raw = fs::read_to_string(&path)?;
        let name = raw.lines().find_map(|l| l.strip_prefix("name: ")).map(|v| v.trim().trim_matches('"').to_string());
        let srd = raw.lines().any(|l| l.trim() == "source: \"SRD 5.2\"");
        if let Some(n) = name {
            if srd {
                srd_on_disk.insert(name_key(&n));
                existing.insert(name_key(&n), path);
            }
        }
    }
    let list: ListResponse = get_json("/api/2024/spells")?;
    let total = list.results.len();
    let mut n = 0;
    let mut seen: std::collections::HashSet<String> = Default::default();
    for entry in list.results {
        let sp: Spell = get_json(&format!("/api/2024/spells/{}", entry.index))?;
        let key = name_key(&sp.name);
        seen.insert(key.clone());
        let dest = existing.get(&key).cloned().unwrap_or_else(|| out_dir.join(format!("{}.md", sp.index)));
        fs::write(&dest, spell_md(&sp))?;
        n += 1;
        if n % 25 == 0 {
            eprintln!("  {n}/{total}");
        }
    }
    for stale in srd_on_disk.difference(&seen) {
        eprintln!("  ! SRD page on disk the API does not list: {stale:?} — probably a scrape-mangled name; delete by hand");
    }
    Ok(n)
}

// ---------------- driver ----------------

fn import<T, F>(list_path: &str, detail_prefix: &str, out_dir: &Path, render: F) -> Result<usize>
where
    T: serde::de::DeserializeOwned,
    F: Fn(&T) -> String,
{
    fs::create_dir_all(out_dir)?;
    let list: ListResponse = get_json(list_path)?;
    let total = list.results.len();
    let mut n = 0;
    for entry in list.results {
        let detail: T = get_json(&format!("{detail_prefix}/{}", entry.index))?;
        fs::write(out_dir.join(format!("{}.md", entry.index)), render(&detail))?;
        n += 1;
        if n % 25 == 0 {
            eprintln!("  {n}/{total}");
        }
    }
    Ok(n)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let content = Path::new("content");
    match args.first().map(String::as_str) {
        Some("monsters") => {
            eprintln!("importing SRD 5.1 bestiary…");
            let n = import::<Monster, _>(
                "/api/2014/monsters",
                "/api/2014/monsters",
                &content.join("monsters"),
                monster_md,
            )?;
            eprintln!("✓ {n} monsters -> content/monsters/");
        }
        Some("items") => {
            eprintln!("importing SRD 5.2.1 magic items…");
            let n = import::<MagicItem, _>(
                "/api/2024/magic-items",
                "/api/2024/magic-items",
                &content.join("magic-items"),
                item_md,
            )?;
            eprintln!("✓ {n} items -> content/magic-items/");
        }
        Some("spells") => {
            eprintln!("importing SRD 5.2 spells…");
            let n = import_spells(&content.join("spells"))?;
            eprintln!("✓ {n} spells -> content/spells/");
        }
        _ => {
            eprintln!("usage: srd-import <monsters|items|spells>");
            std::process::exit(2);
        }
    }
    Ok(())
}
