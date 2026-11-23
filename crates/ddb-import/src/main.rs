//! ddb-import — pull a D&D Beyond character into an Afterdark character stub.
//!
//! Rust port of scripts/import-ddb.mjs (which it retires). D&D Beyond exposes
//! a public JSON API for a character ONLY when its owner set sharing to
//! Public; otherwise the endpoint 403s and we say so.
//!
//! Usage:
//!   ddb-import <id-or-url>            # print markdown to stdout
//!   ddb-import <id-or-url> --write    # write content/characters/<slug>.md (merges if it exists)
//!   ddb-import <id-or-url> --slug bob # force the slug/filename
//!   ddb-import --file resp.json       # map a saved API response (offline)
//!   ddb-import --sync-all [--write]   # refresh every character with a ddbId:
//!                                     # mechanical blocks re-imported, curation
//!                                     # (player, portrait, prose, flavor) kept
//!
//! Honest about derivations: HP uses the standard formula; AC is best-effort
//! and flagged "verify"; spell slots are left as a TODO (multiclass rules).
//! External-API structs parse permissively (defaults everywhere) — the strict
//! schema lives in site-gen, which validates whatever this emits.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::exit;

// ---------- D&D Beyond API shapes (permissive; external API) ----------

#[derive(Deserialize)]
struct ApiResponse {
    #[serde(default)]
    success: Option<bool>,
    data: Option<Ddb>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Ddb {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    alignment_id: Option<u8>,
    #[serde(default)]
    stats: Vec<Stat>,
    #[serde(default)]
    bonus_stats: Vec<Stat>,
    #[serde(default)]
    override_stats: Vec<Stat>,
    #[serde(default)]
    base_hit_points: i32,
    #[serde(default)]
    bonus_hit_points: Option<i32>,
    #[serde(default)]
    override_hit_points: Option<i32>,
    #[serde(default)]
    race: Option<Race>,
    #[serde(default)]
    background: Option<Background>,
    #[serde(default)]
    classes: Vec<Class>,
    #[serde(default)]
    modifiers: BTreeMap<String, Vec<Modifier>>,
    #[serde(default)]
    traits: Option<Traits>,
    #[serde(default)]
    feats: Option<Vec<Feature>>,
    #[serde(default)]
    inventory: Vec<Item>,
    #[serde(default)]
    class_spells: Vec<ClassSpells>,
    #[serde(default)]
    spells: BTreeMap<String, Option<Vec<SpellRef>>>,
    #[serde(default)]
    currencies: Option<Currencies>,
    #[serde(default)]
    decorations: Option<Decorations>,
}

#[derive(Deserialize, Default)]
struct Stat {
    id: u8,
    value: Option<i32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Race {
    #[serde(default)]
    racial_traits: Option<Vec<Feature>>,
    #[serde(default)]
    full_name: Option<String>,
    #[serde(default)]
    base_race_name: Option<String>,
    #[serde(default)]
    base_name: Option<String>,
    #[serde(default)]
    weight_speeds: Option<WeightSpeeds>,
}

#[derive(Deserialize, Default)]
struct WeightSpeeds {
    normal: Option<SpeedSet>,
}

#[derive(Deserialize, Default)]
struct SpeedSet {
    walk: Option<i32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Background {
    #[serde(default)]
    definition: Option<NameDef>,
    #[serde(default)]
    has_custom_background: bool,
    #[serde(default)]
    custom_background: Option<NameDef>,
}

#[derive(Deserialize, Default)]
struct NameDef {
    name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Class {
    #[serde(default)]
    level: u8,
    #[serde(default)]
    is_starting_class: bool,
    #[serde(default)]
    definition: Option<NameDef>,
    #[serde(default)]
    subclass_definition: Option<NameDef>,
    #[serde(default)]
    class_features: Option<Vec<Feature>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Modifier {
    #[serde(default, rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    sub_type: Option<String>,
    #[serde(default)]
    value: Option<i32>,
    #[serde(default)]
    friendly_subtype_name: Option<String>,
}

#[derive(Deserialize, Default)]
struct Item {
    #[serde(default)]
    equipped: bool,
    #[serde(default = "one")]
    quantity: u32,
    definition: Option<ItemDef>,
}

fn one() -> u32 {
    1
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ItemDef {
    name: Option<String>,
    #[serde(default)]
    filter_type: Option<String>,
    #[serde(default)]
    armor_class: Option<i32>,
    #[serde(default)]
    armor_type_id: Option<u8>,
    #[serde(default)]
    attack_type: Option<i32>,
    #[serde(default)]
    damage: Option<DamageDef>,
    #[serde(default)]
    damage_type: Option<String>,
    #[serde(default)]
    properties: Option<Vec<NameDef>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DamageDef {
    #[serde(default)]
    dice_string: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Feature {
    #[serde(default)]
    definition: Option<FeatureDef>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct FeatureDef {
    name: Option<String>,
    #[serde(default)]
    required_level: Option<u8>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Traits {
    #[serde(default)]
    personality_traits: Option<String>,
    #[serde(default)]
    ideals: Option<String>,
    #[serde(default)]
    bonds: Option<String>,
    #[serde(default)]
    flaws: Option<String>,
}

#[derive(Deserialize, Default)]
struct ClassSpells {
    #[serde(default)]
    spells: Vec<SpellRef>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SpellRef {
    #[serde(default)]
    prepared: bool,
    #[serde(default)]
    always_prepared: bool,
    definition: Option<SpellDef>,
}

#[derive(Deserialize, Default)]
struct SpellDef {
    name: Option<String>,
    #[serde(default)]
    level: u8,
}

#[derive(Deserialize, Default)]
struct Currencies {
    #[serde(default)]
    pp: u32,
    #[serde(default)]
    gp: u32,
    #[serde(default)]
    ep: u32,
    #[serde(default)]
    sp: u32,
    #[serde(default)]
    cp: u32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Decorations {
    #[serde(default)]
    avatar_url: Option<String>,
}

// ---------- mapping ----------

const ABILS: [&str; 6] = ["str", "dex", "con", "int", "wis", "cha"];
const ABIL_FULL: [&str; 6] = ["strength", "dexterity", "constitution", "intelligence", "wisdom", "charisma"];

fn align_label(id: u8) -> Option<&'static str> {
    Some(match id {
        1 => "Lawful Good",
        2 => "Neutral Good",
        3 => "Chaotic Good",
        4 => "Lawful Neutral",
        5 => "True Neutral",
        6 => "Chaotic Neutral",
        7 => "Lawful Evil",
        8 => "Neutral Evil",
        9 => "Chaotic Evil",
        _ => return None,
    })
}

/// skill slug -> (display name, ability index)
const SKILLS: [(&str, &str, usize); 18] = [
    ("acrobatics", "Acrobatics", 1),
    ("animal-handling", "Animal Handling", 4),
    ("arcana", "Arcana", 3),
    ("athletics", "Athletics", 0),
    ("deception", "Deception", 5),
    ("history", "History", 3),
    ("insight", "Insight", 4),
    ("intimidation", "Intimidation", 5),
    ("investigation", "Investigation", 3),
    ("medicine", "Medicine", 4),
    ("nature", "Nature", 3),
    ("perception", "Perception", 4),
    ("performance", "Performance", 5),
    ("persuasion", "Persuasion", 5),
    ("religion", "Religion", 3),
    ("sleight-of-hand", "Sleight of Hand", 1),
    ("stealth", "Stealth", 1),
    ("survival", "Survival", 4),
];

fn caster_ability(class: &str) -> Option<&'static str> {
    Some(match class {
        "wizard" | "artificer" => "int",
        "cleric" | "druid" | "ranger" => "wis",
        "paladin" | "warlock" | "sorcerer" | "bard" => "cha",
        _ => return None,
    })
}

fn modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// Hit points granted by modifiers: feats like Tough and lineage traits like
/// Dwarven Toughness arrive as `bonus hit-points-per-level` (× total level);
/// a flat `bonus hit-points` is added once. DDB applies both on top of
/// `baseHitPoints`, so ignoring them under-reported every Tough character.
fn hp_from_modifiers(d: &Ddb, total_level: i32) -> i32 {
    all_modifiers(d)
        .into_iter()
        .filter(|m| m.kind.as_deref() == Some("bonus"))
        .map(|m| match m.sub_type.as_deref() {
            Some("hit-points-per-level") => m.value.unwrap_or(0) * total_level,
            Some("hit-points") => m.value.unwrap_or(0),
            _ => 0,
        })
        .sum()
}

fn all_modifiers(d: &Ddb) -> Vec<&Modifier> {
    ["race", "class", "background", "item", "feat", "condition"]
        .iter()
        .filter_map(|k| d.modifiers.get(*k))
        .flatten()
        .collect()
}

fn ability_scores(d: &Ddb) -> [i32; 6] {
    let mut base = [10i32; 6];
    for s in &d.stats {
        if let (Some(v), 1..=6) = (s.value, s.id) {
            base[(s.id - 1) as usize] = v;
        }
    }
    for s in &d.override_stats {
        if let (Some(v), 1..=6) = (s.value, s.id) {
            base[(s.id - 1) as usize] = v;
        }
    }
    let mut bonus = [0i32; 6];
    for s in &d.bonus_stats {
        if let (Some(v), 1..=6) = (s.value, s.id) {
            bonus[(s.id - 1) as usize] += v;
        }
    }
    for m in all_modifiers(d) {
        if m.kind.as_deref() == Some("bonus") {
            if let Some(sub) = m.sub_type.as_deref().and_then(|s| s.strip_suffix("-score")) {
                if let Some(i) = ABIL_FULL.iter().position(|a| *a == sub) {
                    bonus[i] += m.value.unwrap_or(0);
                }
            }
        }
    }
    std::array::from_fn(|i| base[i] + bonus[i])
}

fn saving_throws(d: &Ddb) -> [bool; 6] {
    let mut saves = [false; 6];
    for m in all_modifiers(d) {
        if m.kind.as_deref() == Some("proficiency") {
            if let Some(sub) = m.sub_type.as_deref().and_then(|s| s.strip_suffix("-saving-throws")) {
                if let Some(i) = ABIL_FULL.iter().position(|a| *a == sub) {
                    saves[i] = true;
                }
            }
        }
    }
    saves
}

struct SkillOut {
    name: &'static str,
    expertise: bool,
    bonus: i32,
}

fn skills(d: &Ddb, scores: &[i32; 6], pb: i32) -> Vec<SkillOut> {
    let mut found: BTreeMap<&str, (bool, bool)> = BTreeMap::new(); // slug -> (prof, expertise)
    for m in all_modifiers(d) {
        let Some(sub) = m.sub_type.as_deref() else { continue };
        if !SKILLS.iter().any(|(slug, _, _)| *slug == sub) {
            continue;
        }
        let e = found.entry(SKILLS.iter().find(|(slug, _, _)| *slug == sub).unwrap().0).or_default();
        match m.kind.as_deref() {
            Some("proficiency") => e.0 = true,
            Some("expertise") => e.1 = true,
            _ => {}
        }
    }
    found
        .into_iter()
        .map(|(slug, (_, expertise))| {
            let (_, name, abil) = SKILLS.iter().find(|(s, _, _)| *s == slug).unwrap();
            SkillOut {
                name,
                expertise,
                bonus: modifier(scores[*abil]) + pb * if expertise { 2 } else { 1 },
            }
        })
        .collect()
}

fn armor_class(d: &Ddb, scores: &[i32; 6]) -> i32 {
    let dex = modifier(scores[1]);
    let mut base = 10 + dex;
    let mut shield = 0;
    for it in &d.inventory {
        if !it.equipped {
            continue;
        }
        let Some(def) = &it.definition else { continue };
        if def.filter_type.as_deref() != Some("Armor") && def.armor_type_id.is_none() {
            continue;
        }
        let ac = def.armor_class.unwrap_or(0);
        match def.armor_type_id {
            Some(4) => shield += if ac > 0 { ac } else { 2 },
            Some(1) => base = ac + dex,
            Some(2) => base = ac + dex.min(2),
            Some(3) => base = ac,
            _ => {}
        }
    }
    let mut total = base + shield;
    for m in all_modifiers(d) {
        if m.kind.as_deref() == Some("bonus") && m.sub_type.as_deref() == Some("armor-class") {
            total += m.value.unwrap_or(0);
        }
    }
    total
}

struct SpellOut {
    name: String,
    level: u8,
    prepared: bool,
}

fn spell_entries(d: &Ddb) -> Vec<SpellOut> {
    let mut by_name: BTreeMap<String, SpellOut> = BTreeMap::new();
    let refs = d
        .class_spells
        .iter()
        .flat_map(|cs| cs.spells.iter())
        .chain(d.spells.values().flatten().flatten());
    for s in refs {
        let Some(name) = s.definition.as_ref().and_then(|d| d.name.clone()).map(|n| spell_name_2024(&n)) else { continue };
        let prepared = s.prepared || s.always_prepared;
        let level = s.definition.as_ref().map(|d| d.level).unwrap_or(0);
        let e = by_name.entry(name.clone()).or_insert(SpellOut { name, level, prepared });
        if prepared {
            e.prepared = true;
        }
    }
    by_name.into_values().collect()
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Quote a string for YAML frontmatter. A JSON string literal is a valid
/// YAML double-quoted scalar, and serde_json escapes control characters
/// correctly — proptest found that hand-rolled escaping did not.
fn yaml_str(s: &str) -> String {
    serde_json::to_string(s).expect("string serialization is infallible")
}

// ---------- markdown emit ----------

fn to_markdown(d: &Ddb) -> String {
    let scores = ability_scores(d);
    let total_level: i32 = d.classes.iter().map(|c| c.level as i32).sum::<i32>().max(1);
    let pb = 2 + (total_level - 1) / 4;
    let con_mod = modifier(scores[2]);
    let name = d.name.clone().unwrap_or_else(|| "Unnamed".into());

    let primary = d
        .classes
        .iter()
        .find(|c| c.is_starting_class)
        .or_else(|| d.classes.iter().max_by_key(|c| c.level));
    let class_name = primary.and_then(|c| c.definition.as_ref()).and_then(|n| n.name.clone());
    let subclass = primary.and_then(|c| c.subclass_definition.as_ref()).and_then(|n| n.name.clone());

    let max_hp = d
        .override_hit_points
        .unwrap_or(d.base_hit_points + con_mod * total_level + d.bonus_hit_points.unwrap_or(0) + hp_from_modifiers(d, total_level));

    let sk = skills(d, &scores, pb);
    let perception = sk.iter().find(|s| s.name == "Perception");
    let passive = 10 + perception.map(|s| s.bonus).unwrap_or(modifier(scores[4]));

    let caster = d
        .classes
        .iter()
        .filter_map(|c| c.definition.as_ref().and_then(|n| n.name.as_deref()))
        .find_map(|n| caster_ability(&n.to_lowercase()));
    let spells = spell_entries(d);

    let race = d
        .race
        .as_ref()
        .and_then(|r| r.full_name.clone().or_else(|| r.base_race_name.clone()).or_else(|| r.base_name.clone()));
    let background = d.background.as_ref().and_then(|b| {
        b.definition
            .as_ref()
            .and_then(|n| n.name.clone())
            .or_else(|| if b.has_custom_background { b.custom_background.as_ref().and_then(|n| n.name.clone()) } else { None })
    });
    let speed = d
        .race
        .as_ref()
        .and_then(|r| r.weight_speeds.as_ref())
        .and_then(|w| w.normal.as_ref())
        .and_then(|n| n.walk)
        .unwrap_or(30);

    let mut f = String::new();
    let w = &mut f;
    let _ = writeln!(w, "---");
    let _ = writeln!(w, "name: {}", yaml_str(&name));
    let _ = writeln!(w, "type: character\nsubtype: pc\nstatus: active");
    let _ = writeln!(w, "player: \"\"            # TODO: fill in");
    if let Some(url) = d.decorations.as_ref().and_then(|x| x.avatar_url.as_deref()) {
        let _ = writeln!(w, "# portrait avatar on DDB: {url}");
        let _ = writeln!(w, "#   download into apps/afterdark/public/img/ and set:  portrait: /img/<file>");
    }
    if let Some(r) = &race {
        let _ = writeln!(w, "race: {}", yaml_str(r));
    }
    if let Some(c) = &class_name {
        let _ = writeln!(w, "class: {}", yaml_str(c));
    }
    if let Some(s) = &subclass {
        let _ = writeln!(w, "subclass: {}", yaml_str(s));
    }
    let _ = writeln!(w, "level: {total_level}");
    if d.classes.len() > 1 {
        let parts: Vec<String> = d
            .classes
            .iter()
            .map(|c| {
                format!(
                    "{} {}",
                    c.definition.as_ref().and_then(|n| n.name.as_deref()).unwrap_or("?"),
                    c.level
                )
            })
            .collect();
        let _ = writeln!(w, "# multiclass: {}", parts.join(", "));
    }
    if let Some(b) = &background {
        let _ = writeln!(w, "background: {}", yaml_str(b));
    }
    if let Some(a) = d.alignment_id.and_then(align_label) {
        let _ = writeln!(w, "alignment: {}", yaml_str(a));
    }

    let _ = writeln!(w, "\nabilityScores:");
    for (i, k) in ABILS.iter().enumerate() {
        let _ = writeln!(w, "  {k}: {}", scores[i]);
    }

    let _ = writeln!(w, "\ncombat:");
    let _ = writeln!(w, "  ac: {}          # derived from DDB — VERIFY against the sheet", armor_class(d, &scores));
    let _ = writeln!(w, "  hp: {max_hp}\n  maxHp: {max_hp}");
    let _ = writeln!(w, "  speed: {speed}\n  initiative: {}\n  proficiencyBonus: {pb}", modifier(scores[1]));

    let saves = saving_throws(d);
    if saves.iter().any(|s| *s) {
        let _ = writeln!(w, "\nsavingThrows:");
        for (i, k) in ABILS.iter().enumerate() {
            if saves[i] {
                let _ = writeln!(w, "  {k}: true");
            }
        }
    }

    if !sk.is_empty() {
        let _ = writeln!(w, "\nskills:");
        for s in &sk {
            let _ = writeln!(w, "  - name: {}\n    proficient: true", yaml_str(s.name));
            if s.expertise {
                let _ = writeln!(w, "    expertise: true");
            }
            let _ = writeln!(w, "    bonus: {}", s.bonus);
        }
    }

    let _ = writeln!(w, "\nsenses:\n  passivePerception: {passive}");

    // ---- attacks: weapon math (finesse-aware) + the caster's spell attack ----
    {
        let str_mod = modifier(scores[0]);
        let dex_mod = modifier(scores[1]);
        let mut rows: Vec<(String, i32, String, String)> = Vec::new();
        for it in &d.inventory {
            let Some(def) = &it.definition else { continue };
            let (Some(name), Some(atk)) = (def.name.as_deref(), def.attack_type) else { continue };
            if rows.iter().any(|(n, ..)| n == name) {
                continue; // two daggers, one row
            }
            let props: Vec<&str> = def.properties.iter().flatten().filter_map(|p| p.name.as_deref()).collect();
            let finesse = props.iter().any(|p| *p == "Finesse");
            let m = if atk == 2 || finesse { str_mod.max(dex_mod) } else { str_mod };
            let dice = def.damage.as_ref().and_then(|dd| dd.dice_string.as_deref()).unwrap_or("\u{2014}");
            let dtype = def.damage_type.clone().unwrap_or_default().to_lowercase();
            let dmg = if m != 0 { format!("{dice}{m:+} {dtype}") } else { format!("{dice} {dtype}") };
            rows.push((name.to_string(), m + pb, dmg.trim().to_string(), props.join(", ").to_lowercase()));
        }
        if let Some(abil) = caster {
            let i = ABILS.iter().position(|a| *a == abil).unwrap();
            rows.push(("Spell attack".into(), pb + modifier(scores[i]), "by spell".into(), String::new()));
        }
        if !rows.is_empty() {
            let _ = writeln!(w, "\nattacks:");
            for (name, bonus, dmg, notes) in rows {
                let _ = writeln!(w, "  - name: {}\n    bonus: {bonus}\n    damage: {}", yaml_str(&name), yaml_str(&dmg));
                if !notes.is_empty() {
                    let _ = writeln!(w, "    notes: {}", yaml_str(&notes));
                }
            }
        }
    }

    // ---- languages + non-skill proficiencies (from the modifiers map) ----
    {
        let mut langs: Vec<String> = Vec::new();
        let mut profs: Vec<String> = Vec::new();
        let skill_names: Vec<&str> = sk.iter().map(|s| s.name).collect();
        for m in all_modifiers(d) {
            let Some(name) = m.friendly_subtype_name.as_deref() else { continue };
            match m.kind.as_deref() {
                Some("language") if !langs.iter().any(|l| l == name) => langs.push(name.to_string()),
                Some("proficiency")
                    if !name.ends_with("Saving Throws")
                        && !skill_names.contains(&name)
                        && !profs.iter().any(|p| p == name) =>
                {
                    profs.push(name.to_string())
                }
                _ => {}
            }
        }
        langs.sort();
        profs.sort();
        if !langs.is_empty() {
            let _ = writeln!(w, "\nlanguages:");
            for l in langs {
                let _ = writeln!(w, "  - {}", yaml_str(&l));
            }
        }
        let (mut armor, mut weapon, mut tool) = (Vec::new(), Vec::new(), Vec::new());
        for p in profs {
            if p.contains("Armor") || p == "Shields" {
                armor.push(p);
            } else if p.contains("Weapon") || p.ends_with('s') && ["Crossbows", "Longswords", "Shortswords", "Daggers"].iter().any(|w| p.contains(w)) {
                weapon.push(p);
            } else {
                tool.push(p);
            }
        }
        for (key, list) in [("armorProficiencies", armor), ("weaponProficiencies", weapon), ("toolProficiencies", tool)] {
            if !list.is_empty() {
                let _ = writeln!(w, "\n{key}:");
                for p in list {
                    let _ = writeln!(w, "  - {}", yaml_str(&p));
                }
            }
        }
    }

    // ---- features: class (level-gated), species (boilerplate filtered), feats ----
    {
        let boiler = ["Core Warlock Traits", "Creature Type", "Size", "Speed",
            "Ability Score Increases", "Ability Score Improvement", "Languages"];
        let mut class_feats: Vec<String> = Vec::new();
        for c in &d.classes {
            for f in c.class_features.iter().flatten() {
                let Some(def) = &f.definition else { continue };
                let Some(name) = def.name.as_deref() else { continue };
                if def.required_level.unwrap_or(0) <= c.level
                    && !boiler.iter().any(|b| name.contains(b))
                    && !name.starts_with(|ch: char| ch.is_ascii_digit())
                    && !class_feats.iter().any(|x| x == name)
                {
                    class_feats.push(name.to_string());
                }
            }
        }
        let species: Vec<String> = d.race.as_ref().map(|r| r.racial_traits.iter().flatten()
            .filter_map(|f| f.definition.as_ref().and_then(|d| d.name.clone()))
            .filter(|n| !boiler.iter().any(|b| n.contains(b)))
            .collect()).unwrap_or_default();
        let feats: Vec<String> = d.feats.iter().flatten()
            .filter_map(|f| f.definition.as_ref().and_then(|d| d.name.clone()))
            .collect();
        let class_src = d.classes.iter().find(|c| c.is_starting_class)
            .or(d.classes.first())
            .and_then(|c| c.definition.as_ref().and_then(|n| n.name.clone()))
            .unwrap_or_else(|| "Class".into());
        let species_src = d.race.as_ref()
            .and_then(|r| r.base_race_name.clone().or(r.full_name.clone()))
            .unwrap_or_else(|| "Species".into());
        let mut rows: Vec<(String, String)> = Vec::new();
        rows.extend(class_feats.into_iter().map(|n| (n, class_src.clone())));
        rows.extend(species.into_iter().map(|n| (n, species_src.clone())));
        rows.extend(feats.into_iter().map(|n| (n, "Feat".to_string())));
        if !rows.is_empty() {
            let _ = writeln!(w, "\nfeatures:");
            for (n, src) in rows {
                let _ = writeln!(w, "  - name: {}\n    source: {}", yaml_str(&n), yaml_str(&src));
            }
        }
    }

    // ---- personality (only what the player actually wrote) ----
    if let Some(t) = &d.traits {
        let entries: Vec<(&str, &str)> = [
            ("traits", t.personality_traits.as_deref()),
            ("ideals", t.ideals.as_deref()),
            ("bonds", t.bonds.as_deref()),
            ("flaws", t.flaws.as_deref()),
        ].into_iter().filter_map(|(k, v)| v.map(|v| (k, v.trim())).filter(|(_, v)| !v.is_empty())).collect();
        if !entries.is_empty() {
            let _ = writeln!(w, "\npersonality:");
            for (k, v) in entries {
                let _ = writeln!(w, "  {k}: {}", yaml_str(&v.replace('\n', " \u{00b6} ")));
            }
        }
    }

    if let Some(abil) = caster {
        let i = ABILS.iter().position(|a| *a == abil).unwrap();
        let _ = writeln!(w, "\nspellcasting:");
        let _ = writeln!(w, "  ability: {abil}");
        let _ = writeln!(w, "  spellSaveDC: {}", 8 + pb + modifier(scores[i]));
        let _ = writeln!(w, "  spellAttackBonus: {}", pb + modifier(scores[i]));
        let _ = writeln!(w, "  # spellSlots: TODO — add by hand (multiclass-aware; not derived)");
        let emit_list = |w: &mut String, key: &str, names: Vec<&SpellOut>| {
            if !names.is_empty() {
                let _ = writeln!(w, "  {key}:");
                for s in names {
                    let _ = writeln!(w, "    - {}", yaml_str(&s.name));
                }
            }
        };
        emit_list(w, "cantrips", spells.iter().filter(|s| s.level == 0).collect());
        emit_list(w, "preparedSpells", spells.iter().filter(|s| s.level > 0 && s.prepared).collect());
        emit_list(w, "knownSpells", spells.iter().filter(|s| s.level > 0 && !s.prepared).collect());
    }

    let cur = d.currencies.as_ref();
    let has_cur = cur.map(|c| c.pp + c.gp + c.ep + c.sp + c.cp > 0).unwrap_or(false);
    let items: Vec<(&str, u32)> = d
        .inventory
        .iter()
        .filter_map(|it| it.definition.as_ref().and_then(|d| d.name.as_deref()).map(|n| (n, it.quantity)))
        .collect();
    if has_cur || !items.is_empty() {
        let _ = writeln!(w, "\nequipment:");
        if let Some(c) = cur {
            if has_cur {
                let _ = writeln!(w, "  currency:");
                for (k, v) in [("pp", c.pp), ("gp", c.gp), ("ep", c.ep), ("sp", c.sp), ("cp", c.cp)] {
                    if v > 0 {
                        let _ = writeln!(w, "    {k}: {v}");
                    }
                }
            }
        }
        if !items.is_empty() {
            let _ = writeln!(w, "  mundane:");
            for (n, q) in &items {
                let _ = writeln!(w, "    - name: {}\n      quantity: {q}", yaml_str(n));
            }
        }
    }

    let _ = writeln!(w, "\ntags:\n  - party\n  - the-afterdark");
    let _ = writeln!(w, "---\n");
    let _ = writeln!(w, "{name} — imported from D&D Beyond. Verify the AC and add spell slots, then write their story here.\n");
    let _ = writeln!(w, "*Their tale will be told as the campaign unfolds.*");
    f
}

// ---------- main ----------

fn parse_id(arg: &str) -> Option<String> {
    let digits: String = arg.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    // take the LAST run of 4+ digits (handles full URLs)
    let mut best = None;
    let mut cur = String::new();
    for c in arg.chars() {
        if c.is_ascii_digit() {
            cur.push(c);
        } else {
            if cur.len() >= 4 {
                best = Some(cur.clone());
            }
            cur.clear();
        }
    }
    if cur.len() >= 4 {
        best = Some(cur);
    }
    best.or(if digits.len() >= 4 { Some(digits) } else { None })
}

// ---------- sync: re-import mechanics, keep the curation ----------

/// Frontmatter blocks D&D Beyond is the source of truth for. Everything else
/// (name, player, portrait, appearance, tags, the prose body...) is curation
/// and survives a sync untouched. `features` is listed here but gets a
/// name-level merge instead of a block replace — hand-written flavor on a
/// feature outlives the sync, and hand-added features (a DM boon the DDB
/// sheet doesn't know about) are kept.
const DDB_OWNED: &[&str] = &[
    "race",
    "class",
    "subclass",
    "level",
    "background",
    "alignment",
    "origin",
    "abilityScores",
    "combat",
    "savingThrows",
    "skills",
    "senses",
    "languages",
    "armorProficiencies",
    "weaponProficiencies",
    "toolProficiencies",
    "attacks",
    "spellcasting",
    "features",
    "equipment",
];

/// A top-level frontmatter block: key, full text (key line + children), and
/// whether a blank line preceded it in the source — curated files group
/// related scalars (name/type/subtype run together) and the merge must not
/// flatten that.
struct Block {
    key: String,
    text: String,
    gap: bool,
}

/// Split a character markdown file into ordered frontmatter blocks + body.
/// A block is a top-level `key:` line plus every following line until the
/// next top-level key — exactly the shape both the emitter and the curated
/// files use. Returns None if there is no frontmatter fence.
fn split_blocks(md: &str) -> Option<(Vec<Block>, String)> {
    let rest = md.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")?;
    let (front, body) = (&rest[..end], &rest[end + 5..]);
    let mut blocks: Vec<Block> = Vec::new();
    let mut gap = false;
    for line in front.lines() {
        let is_key = line
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
            && line.contains(':');
        if is_key {
            blocks.push(Block {
                key: line.split(':').next().unwrap_or("").to_string(),
                text: line.to_string(),
                gap,
            });
            gap = false;
        } else if line.trim().is_empty() {
            gap = true;
        } else if let Some(b) = blocks.last_mut() {
            b.text.push('\n');
            b.text.push_str(line);
            gap = false;
        }
        // Leading comment/blank lines before the first key are dropped;
        // neither the emitter nor the curated files produce them.
    }
    Some((blocks, body.to_string()))
}

/// Merge feature list blocks by feature name: the existing entry wins whole
/// (curated description and all), fresh entries the file has never seen are
/// appended, and hand-added features missing from DDB are kept.
fn merge_features(existing: &str, fresh: &str) -> String {
    let items = |block: &str| -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for line in block.lines().skip(1) {
            if let Some(name) = line.strip_prefix("  - name: ") {
                let name = name.trim().trim_matches('"').to_string();
                out.push((name, line.to_string()));
            } else if let Some((_, text)) = out.last_mut() {
                text.push('\n');
                text.push_str(line);
            }
        }
        out
    };
    let old = items(existing);
    let new = items(fresh);
    let mut merged: Vec<String> = old.iter().map(|(_, text)| text.clone()).collect();
    for (name, text) in &new {
        if !old.iter().any(|(n, _)| n == name) {
            merged.push(text.clone());
        }
    }
    let mut out = String::from("features:");
    for item in merged {
        out.push('\n');
        out.push_str(&item);
    }
    out
}

/// Merge `combat` at the sub-key level. The import's AC is best-effort
/// ("derived — VERIFY"), so a verified curated `ac` outranks it; and curated
/// sub-keys the import doesn't emit (`hitDice`) are kept.
fn merge_combat(existing: &str, fresh: &str) -> String {
    let find = |block: &str, key: &str| -> Option<String> {
        block
            .lines()
            .skip(1)
            .find(|l| l.trim_start().split(':').next() == Some(key))
            .map(str::to_string)
    };
    let sub_key = |l: &str| l.trim_start().split(':').next().unwrap_or("").to_string();
    let mut out: Vec<String> = vec!["combat:".into()];
    for line in fresh.lines().skip(1) {
        match (sub_key(line).as_str(), find(existing, &sub_key(line))) {
            ("ac", Some(kept)) => out.push(kept),
            _ => out.push(line.to_string()),
        }
    }
    for line in existing.lines().skip(1) {
        if find(fresh, &sub_key(line)).is_none() {
            out.push(line.to_string());
        }
    }
    out.join("\n")
}

/// The import can't derive spell slots (multiclass rules) and emits a TODO
/// comment in their place — a curated `spellSlots:`/`pactSlots:` sub-block
/// replaces that comment instead of dying to it.
fn merge_spellcasting(existing: &str, fresh: &str) -> String {
    let slots: Vec<&str> = {
        let mut out = Vec::new();
        let mut taking = false;
        for line in existing.lines().skip(1) {
            if line.starts_with("  spellSlots:") || line.starts_with("  pactSlots:") {
                taking = true;
            } else if taking && !line.starts_with("    ") {
                taking = false;
            }
            if taking {
                out.push(line);
            }
        }
        out
    };
    fresh
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("# spellSlots: TODO") && !slots.is_empty() {
                slots.join("\n")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Merge a fresh import into an existing curated file: DDB-owned blocks are
/// replaced (features name-merged, combat sub-key-merged), everything else —
/// and the body — is kept, along with the file's blank-line grouping.
/// Owned blocks the file lacks are inserted before `tags` (or appended).
/// Returns (merged markdown, names of blocks that changed).
fn merge_character(existing_md: &str, fresh_md: &str) -> Option<(String, Vec<String>)> {
    let (mut blocks, body) = split_blocks(existing_md)?;
    let (fresh_blocks, _) = split_blocks(fresh_md)?;
    let mut changed: Vec<String> = Vec::new();

    for fresh in &fresh_blocks {
        if !DDB_OWNED.contains(&fresh.key.as_str()) {
            continue;
        }
        match blocks.iter_mut().find(|b| b.key == fresh.key) {
            Some(b) => {
                let next = match fresh.key.as_str() {
                    "features" => merge_features(&b.text, &fresh.text),
                    "combat" => merge_combat(&b.text, &fresh.text),
                    "spellcasting" => merge_spellcasting(&b.text, &fresh.text),
                    _ => fresh.text.clone(),
                };
                if b.text != next {
                    changed.push(fresh.key.clone());
                    b.text = next;
                }
            }
            None => {
                let at = blocks
                    .iter()
                    .position(|b| b.key == "tags")
                    .unwrap_or(blocks.len());
                blocks.insert(
                    at,
                    Block { key: fresh.key.clone(), text: fresh.text.clone(), gap: true },
                );
                changed.push(fresh.key.clone());
            }
        }
    }

    let mut out = String::from("---\n");
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 && b.gap {
            out.push('\n');
        }
        out.push_str(&b.text);
        out.push('\n');
    }
    out.push_str("---\n");
    out.push_str(&body);
    Some((out, changed))
}

fn fetch_ddb(id: &str) -> Result<Ddb, String> {
    let url = format!("https://character-service.dndbeyond.com/character/v5/character/{id}");
    let mut res = ureq::get(&url)
        .header("User-Agent", "Mozilla/5.0")
        .header("Accept", "application/json")
        .call()
        .map_err(|e| format!("request failed ({e}) — sheet is probably private"))?;
    let resp: ApiResponse = res.body_mut().read_json().map_err(|e| e.to_string())?;
    if resp.success == Some(false) {
        return Err("D&D Beyond returned an error".into());
    }
    resp.data.ok_or_else(|| "no data in response".into())
}

/// `--sync-all`: every character file carrying a ddbId gets its mechanical
/// blocks refreshed from D&D Beyond. "Level there, play here" — this is the
/// road back from a level-up night.
fn sync_all(write: bool) -> Result<(), Box<dyn Error>> {
    let dir = Path::new("content/characters");
    let mut entries: Vec<_> = fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    entries.sort();

    let mut failures = 0usize;
    for path in entries {
        let raw = fs::read_to_string(&path)?;
        let Some(id) = split_blocks(&raw)
            .and_then(|(blocks, _)| blocks.into_iter().find(|b| b.key == "ddbId"))
            .and_then(|b| b.text.strip_prefix("ddbId:").map(|v| v.trim().to_string()))
        else {
            continue;
        };
        let id = id.as_str();
        let slug = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        match fetch_ddb(id) {
            Ok(data) => {
                let fresh = to_markdown(&data);
                match merge_character(&raw, &fresh) {
                    Some((merged, changed)) if !changed.is_empty() => {
                        if write {
                            fs::write(&path, &merged)?;
                            eprintln!("✓ {slug}: updated {}", changed.join(", "));
                        } else {
                            eprintln!("~ {slug}: would update {} (pass --write)", changed.join(", "));
                        }
                    }
                    Some(_) => eprintln!("= {slug}: already in sync"),
                    None => {
                        failures += 1;
                        eprintln!("✗ {slug}: no frontmatter fence — skipped");
                    }
                }
            }
            Err(e) => {
                failures += 1;
                eprintln!("✗ {slug} (ddb {id}): {e}");
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    if failures > 0 {
        eprintln!("\n{failures} character(s) failed to sync — see above.");
        exit(1);
    }
    Ok(())
}

/// The 2024 rules dropped the wizards' names from their spells; D&D Beyond
/// still serves some sheets the 2014 names. The spellbook uses 2024.
fn spell_name_2024(name: &str) -> String {
    const RENAMED: &[(&str, &str)] = &[
        ("Tasha's Hideous Laughter", "Hideous Laughter"),
        ("Melf's Acid Arrow", "Acid Arrow"),
        ("Leomund's Tiny Hut", "Tiny Hut"),
        ("Leomund's Secret Chest", "Secret Chest"),
        ("Mordenkainen's Faithful Hound", "Faithful Hound"),
        ("Mordenkainen's Magnificent Mansion", "Magnificent Mansion"),
        ("Mordenkainen's Private Sanctum", "Private Sanctum"),
        ("Mordenkainen's Sword", "Arcane Sword"),
        ("Bigby's Hand", "Arcane Hand"),
        ("Otiluke's Freezing Sphere", "Freezing Sphere"),
        ("Otiluke's Resilient Sphere", "Resilient Sphere"),
        ("Rary's Telepathic Bond", "Telepathic Bond"),
        ("Tenser's Floating Disk", "Floating Disk"),
        ("Nystul's Magic Aura", "Arcanist's Magic Aura"),
        ("Otto's Irresistible Dance", "Irresistible Dance"),
    ];
    RENAMED.iter().find(|(old, _)| *old == name).map(|(_, new)| new.to_string()).unwrap_or_else(|| name.to_string())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |n: &str| args.iter().any(|a| a == n);
    let opt = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let write = flag("--write");
    if flag("--sync-all") {
        return sync_all(write);
    }
    let file = opt("--file");
    let forced_slug = opt("--slug");
    let positional = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .find(|a| Some(a.as_str()) != forced_slug.as_deref() && Some(a.as_str()) != file.as_deref())
        .cloned();

    let data: Ddb = if let Some(path) = file {
        let raw = fs::read_to_string(&path)?;
        let resp: ApiResponse = serde_json::from_str(&raw)
            .or_else(|_| serde_json::from_str::<Ddb>(&raw).map(|d| ApiResponse { success: Some(true), data: Some(d) }))?;
        resp.data.ok_or("no data in file")?
    } else {
        let Some(id) = positional.as_deref().and_then(parse_id) else {
            eprintln!("Usage: ddb-import <id-or-url> [--write] [--slug s] | --file resp.json | --sync-all [--write]");
            exit(2);
        };
        match fetch_ddb(&id) {
            Ok(data) => data,
            Err(e) => {
                eprintln!("\n✗ D&D Beyond request failed for character {id}: {e}.");
                eprintln!("  If private: ask the player to open the sheet → ⚙ gear →");
                eprintln!("  Character Privacy → Public, then re-run.\n");
                exit(1);
            }
        }
    };

    let md = to_markdown(&data);
    let slug = forced_slug.unwrap_or_else(|| slugify(data.name.as_deref().unwrap_or("unnamed")));

    if write {
        let dest = Path::new("content/characters").join(format!("{slug}.md"));
        // An existing file is curated content: refresh only the DDB-owned
        // blocks, exactly as --sync-all does. A fresh stub only ever lands on
        // a slug nobody has written yet.
        if let Ok(existing) = fs::read_to_string(&dest) {
            match merge_character(&existing, &md) {
                Some((merged, changed)) if !changed.is_empty() => {
                    fs::write(&dest, &merged)?;
                    eprintln!("✓ {slug}: updated {}", changed.join(", "));
                }
                Some(_) => eprintln!("= {slug}: already in sync"),
                None => {
                    eprintln!("✗ {}: no frontmatter fence — refusing to overwrite curated content", dest.display());
                    exit(1);
                }
            }
        } else {
            fs::write(&dest, &md)?;
            eprintln!("✓ Wrote {}", dest.display());
            eprintln!("  Review AC (derived), add spell slots, set player, and download the portrait.");
        }
    } else {
        print!("{md}");
        eprintln!("\n(slug: {slug} — pass --write to save to content/characters/{slug}.md)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const CURATED: &str = "---\nname: Radek\nplayer: bryan_e42\nportrait: /img/radek.jpeg\n\nlevel: 2\n\nabilityScores:\n  str: 8\n  cha: 17\n\ncombat:\n  ac: 12\n  maxHp: 17\n  hitDice: \"2d8\"\n\nspellcasting:\n  ability: cha\n  pactSlots:\n    level: 1\n    total: 2\n    expended: 0\n  cantrips:\n    - Eldritch Blast\n\nfeatures:\n  - name: Tough\n    source: Feat\n    description: The extra hit points are not luck. He simply refuses.\n  - name: Dark Bargain\n    source: Feat\n    description: The terms were agreed.\n\ntags:\n  - party\n---\n\nThe prose body stays.\n";

    const FRESH: &str = "---\nname: Radek Voss\nlevel: 3\n\nabilityScores:\n  str: 8\n  cha: 18\n\ncombat:\n  ac: 11          # derived from DDB — VERIFY against the sheet\n  maxHp: 24\n\nspellcasting:\n  ability: cha\n  # spellSlots: TODO — add by hand (multiclass-aware; not derived)\n  cantrips:\n    - \"Chill Touch\"\n    - \"Eldritch Blast\"\n\nattacks:\n  - name: Eldritch Blast\n    bonus: 5\n    damage: 1d10 force\n\nfeatures:\n  - name: Tough\n    source: Feat\n  - name: Pact of the Chain\n    source: class\n---\n\nGenerated stub body is discarded.\n";

    #[test]
    fn sync_merge_keeps_curation_updates_mechanics() {
        let (merged, changed) = merge_character(CURATED, FRESH).unwrap();
        // Curation survives: name, player, portrait, tags, body.
        assert!(merged.contains("name: Radek\n"));
        assert!(!merged.contains("Radek Voss"));
        assert!(merged.contains("player: bryan_e42"));
        assert!(merged.contains("The prose body stays."));
        assert!(!merged.contains("Generated stub"));
        // Mechanics refresh: level, scores; new owned block inserted before tags.
        assert!(merged.contains("level: 3"));
        assert!(merged.contains("cha: 18"));
        let atk = merged.find("attacks:").unwrap();
        assert!(atk < merged.find("tags:").unwrap());
        // Combat: verified AC and curated hitDice outrank the import; maxHp syncs.
        assert!(merged.contains("ac: 12"));
        assert!(merged.contains("maxHp: 24"));
        assert!(merged.contains("hitDice: \"2d8\""));
        // Spellcasting: curated pact slots outlive the import's TODO comment;
        // the refreshed cantrip list still lands.
        assert!(merged.contains("  pactSlots:\n    level: 1\n    total: 2\n    expended: 0"));
        assert!(!merged.contains("spellSlots: TODO"));
        assert!(merged.contains("\"Chill Touch\""));
        // Features: curated description wins, hand-added kept, new appended.
        assert!(merged.contains("He simply refuses."));
        assert!(merged.contains("Dark Bargain"));
        assert!(merged.contains("Pact of the Chain"));
        // Curated grouping survives: name/player/portrait stay one run.
        assert!(merged.contains("name: Radek\nplayer: bryan_e42\nportrait: /img/radek.jpeg\n\n"));
        assert_eq!(
            changed,
            vec!["level", "abilityScores", "combat", "spellcasting", "attacks", "features"]
        );
    }

    #[test]
    fn sync_merge_is_idempotent() {
        let (merged, _) = merge_character(CURATED, FRESH).unwrap();
        let (again, changed) = merge_character(&merged, FRESH).unwrap();
        assert_eq!(merged, again);
        assert!(changed.is_empty());
    }

    #[test]
    fn parse_id_variants() {
        assert_eq!(parse_id("165387978").as_deref(), Some("165387978"));
        assert_eq!(
            parse_id("https://www.dndbeyond.com/characters/165387978").as_deref(),
            Some("165387978")
        );
        assert_eq!(parse_id("abc").as_deref(), None);
    }

    #[test]
    fn tough_adds_two_hit_points_per_level() {
        let mut d = Ddb::default();
        d.modifiers.insert(
            "feat".into(),
            vec![
                Modifier { kind: Some("bonus".into()), sub_type: Some("hit-points-per-level".into()), value: Some(2), ..Default::default() },
                Modifier { kind: Some("bonus".into()), sub_type: Some("hit-points".into()), value: Some(3), ..Default::default() },
                Modifier { kind: Some("set".into()), sub_type: Some("hit-points-per-level".into()), value: Some(99), ..Default::default() },
            ],
        );
        assert_eq!(hp_from_modifiers(&d, 3), 9);
        assert_eq!(hp_from_modifiers(&Ddb::default(), 3), 0);
    }

    #[test]
    fn modifier_table() {
        // The 5e table: 8-9 => -1, 10-11 => 0, 17 => +3, 1 => -5 (floor division).
        for (score, expected) in [(1, -5), (8, -1), (9, -1), (10, 0), (11, 0), (15, 2), (17, 3), (20, 5), (30, 10)] {
            assert_eq!(modifier(score), expected, "score {score}");
        }
    }

    proptest! {
        /// yaml_str emits JSON-style quoting, so parsing it back as a JSON
        /// string must return the original — i.e. no frontmatter injection is
        /// possible through a character/spell/item name.
        #[test]
        fn yaml_str_roundtrips(s in "[^\u{0}]{0,64}") {
            prop_assume!(!s.contains('\n')); // scalar names never span lines
            let quoted = yaml_str(&s);
            let back: String = serde_json::from_str(&quoted).expect("parses as JSON string");
            prop_assert_eq!(back, s);
        }

        /// Slugs are always url-safe: lowercase alnum + single dashes, never
        /// leading/trailing dash, never empty separators.
        #[test]
        fn slugify_is_urlsafe(s in ".{0,64}") {
            let slug = slugify(&s);
            prop_assert!(slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
            prop_assert!(!slug.starts_with('-') && !slug.ends_with('-'));
            prop_assert!(!slug.contains("--"));
        }

        /// modifier() agrees with the 5e formula for any plausible score.
        #[test]
        fn modifier_matches_formula(score in 1i32..=30) {
            prop_assert_eq!(modifier(score), ((score - 10) as f64 / 2.0).floor() as i32);
        }
    }
}
