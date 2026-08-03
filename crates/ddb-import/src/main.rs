//! ddb-import — pull a D&D Beyond character into an Afterdark character stub.
//!
//! Rust port of scripts/import-ddb.mjs (which it retires). D&D Beyond exposes
//! a public JSON API for a character ONLY when its owner set sharing to
//! Public; otherwise the endpoint 403s and we say so.
//!
//! Usage:
//!   ddb-import <id-or-url>            # print markdown to stdout
//!   ddb-import <id-or-url> --write    # write src/content/characters/<slug>.md
//!   ddb-import <id-or-url> --slug bob # force the slug/filename
//!   ddb-import --file resp.json       # map a saved API response (offline)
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
        let Some(name) = s.definition.as_ref().and_then(|d| d.name.clone()) else { continue };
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
        .unwrap_or(d.base_hit_points + con_mod * total_level + d.bonus_hit_points.unwrap_or(0));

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

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |n: &str| args.iter().any(|a| a == n);
    let opt = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let write = flag("--write");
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
            eprintln!("Usage: ddb-import <id-or-url> [--write] [--slug s] | --file resp.json");
            exit(2);
        };
        let url = format!("https://character-service.dndbeyond.com/character/v5/character/{id}");
        let result = ureq::get(&url)
            .header("User-Agent", "Mozilla/5.0")
            .header("Accept", "application/json")
            .call();
        match result {
            Ok(mut res) => {
                let resp: ApiResponse = res.body_mut().read_json()?;
                if resp.success == Some(false) || resp.data.is_none() {
                    eprintln!("\n✗ D&D Beyond returned an error for character {id}.");
                    exit(1);
                }
                resp.data.unwrap()
            }
            Err(e) => {
                eprintln!("\n✗ D&D Beyond request failed for character {id} ({e}).");
                eprintln!("  The character is almost certainly private. Ask the player to open the");
                eprintln!("  sheet → ⚙ gear → Character Privacy → Public, then re-run.\n");
                exit(1);
            }
        }
    };

    let md = to_markdown(&data);
    let slug = forced_slug.unwrap_or_else(|| slugify(data.name.as_deref().unwrap_or("unnamed")));

    if write {
        let dest = Path::new("content/characters").join(format!("{slug}.md"));
        fs::write(&dest, &md)?;
        eprintln!("✓ Wrote {}", dest.display());
        eprintln!("  Review AC (derived), add spell slots, set player, and download the portrait.");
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
