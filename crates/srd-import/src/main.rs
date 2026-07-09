//! srd-import — pull SRD reference content into typed markdown collections.
//!
//!   srd-import monsters   # SRD 5.1 bestiary (334) -> content/monsters/
//!   srd-import items      # SRD 5.2.1 magic items (262) -> content/magic-items/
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
    let content = Path::new("apps/afterdark/src/content");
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
        _ => {
            eprintln!("usage: srd-import <monsters|items>");
            std::process::exit(2);
        }
    }
    Ok(())
}
