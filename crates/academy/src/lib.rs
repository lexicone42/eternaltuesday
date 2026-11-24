//! The Eaglesnout Academy: a school for guardians, founded by a champion
//! who retired to build it. An instructor looks over a character sheet
//! and writes back, plainly and kindly, what the level still has to give.
//!
//! Input is D&D Beyond's character-service v5 `data` object. Output is a
//! report (what is missing, what the options are) and `letter()`, the same
//! report as the Academy would send it. Rules are the 2024 Player's
//! Handbook tables; a 2014 subclass on a 2024 class is handled where D&D
//! Beyond mishandles it (domain spells that never attach).

use serde_json::Value;

/// One thing the sheet is short of, with what would fill it.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub what: String,
    pub have: usize,
    pub want: usize,
    pub options: Vec<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub name: String,
    pub class: String,
    pub subclass: Option<String>,
    pub level: u32,
    pub findings: Vec<Finding>,
    /// Things worth saying that are not gaps.
    pub notes: Vec<String>,
}

impl Report {
    pub fn complete(&self) -> bool { self.findings.is_empty() }
}

// ---- The 2024 tables (levels 1..=20) ----

fn prepared_table(class: &str) -> Option<&'static [usize; 20]> {
    const FULL: [usize; 20] = [4, 5, 6, 7, 9, 10, 11, 12, 14, 15, 16, 16, 17, 17, 18, 18, 19, 20, 21, 22];
    const SORC: [usize; 20] = [2, 4, 6, 7, 9, 10, 11, 12, 14, 15, 16, 16, 17, 17, 18, 18, 19, 20, 21, 22];
    const WARL: [usize; 20] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15];
    const PALA: [usize; 20] = [2, 3, 4, 5, 6, 6, 7, 7, 9, 9, 10, 10, 11, 11, 12, 12, 14, 14, 15, 15];
    const RANG: [usize; 20] = [2, 3, 4, 4, 6, 6, 7, 7, 9, 9, 10, 10, 11, 11, 12, 12, 14, 14, 15, 15];
    Some(match class {
        "Bard" | "Cleric" | "Druid" | "Wizard" => &FULL,
        "Sorcerer" => &SORC,
        "Warlock" => &WARL,
        "Paladin" => &PALA,
        "Ranger" => &RANG,
        _ => return None,
    })
}

fn cantrips_known(class: &str, level: u32) -> Option<usize> {
    let step = |a: usize, b: usize, c: usize| Some(if level >= 10 { c } else if level >= 4 { b } else { a });
    match class {
        "Bard" => step(2, 3, 4),
        "Cleric" => step(3, 4, 5),
        "Druid" => step(2, 3, 4),
        "Sorcerer" => step(4, 5, 6),
        "Warlock" => step(2, 3, 4),
        "Wizard" => step(3, 4, 5),
        "Artificer" => Some(if level >= 10 { 3 } else { 2 }),
        _ => None,
    }
}

fn hit_die(class: &str) -> u32 {
    match class {
        "Barbarian" => 12,
        "Fighter" | "Paladin" | "Ranger" => 10,
        "Sorcerer" | "Wizard" => 6,
        _ => 8,
    }
}

/// Background feats in the 2024 rules: everyone has one, it is not the
/// level-4 choice.
const ORIGIN_FEATS: &[&str] = &["Alert", "Crafter", "Healer", "Lucky", "Magic Initiate", "Musician", "Savage Attacker", "Skilled", "Tavern Brawler", "Tough"];
const FIGHTING_STYLES: &[&str] = &["Archery", "Blind Fighting", "Defense", "Dueling", "Great Weapon Fighting", "Interception", "Protection", "Thrown Weapon Fighting", "Two-Weapon Fighting", "Unarmed Fighting"];
/// Table-wide homebrew that every sheet carries.
const HOUSE_FEATS: &[&str] = &["Dark Bargain", "Character Threads", "Runestones"];

fn is_general_feat(name: &str) -> bool {
    let n = name.trim();
    !(n.ends_with("Ability Score Improvements")
        || n == "Ability Score Improvement"
        || n == "Weapon Mastery"
        || ORIGIN_FEATS.iter().any(|o| n.starts_with(o))
        || FIGHTING_STYLES.contains(&n)
        || HOUSE_FEATS.contains(&n))
}

// ---- What to suggest ----

fn spell_options(class: &str, subclass: Option<&str>) -> &'static [&'static str] {
    match class {
        "Paladin" => &["Heroism (a fear-proof friend with temp hp each turn)", "Searing Smite (fire that keeps burning)", "Thunderous Smite (knock it prone for the whole line)", "Cure Wounds (when Lay on Hands is spent)", "Shield of Faith (+2 AC on whoever is in trouble)"],
        "Ranger" => &["Zephyr Strike (move without opportunity attacks, +1d8 on a hit)", "Goodberry (ten hit points in a pouch, for whoever is down)", "Cure Wounds (the only healing a ranger carries)", "Fog Cloud (make the dark you fight from)", "Ensnaring Strike (hold the thing Doom is hitting)", "Absorb Elements if the DM allows it"],
        "Druid" => &["Healing Word (a bonus action from sixty feet)", "Cure Wounds (for after the fight)", "Entangle (the whole doorway, Strength save)", "Faerie Fire (advantage for everyone, no more hiding)", "Goodberry (a day's food and ten hit points)", "Fog Cloud (cover for the archers)", "Thunderwave (when something is in your face)", "Moonbeam (a second-level light that burns)"],
        "Cleric" => &["Spiritual Weapon (a bonus-action attack every turn, no concentration)", "Aid (five hit points to three friends for eight hours)", "Shield of Faith (+2 AC on Doom)", "Sanctuary (keep the fallen alive)", "Cure Wounds (touch, for after)"],
        "Warlock" => &["Misty Step (out of the grapple)", "Suggestion (a word that holds)", "Invisibility (for Gloomy's kind of work)"],
        "Artificer" => &["Cure Wounds (an artificer heals too)", "Faerie Fire", "Grease (the doorway)", "Sanctuary", "Thunderwave"],
        "Bard" => &["Healing Word", "Dissonant Whispers", "Faerie Fire", "Heat Metal", "Shatter"],
        "Sorcerer" | "Wizard" => &["Shield", "Magic Missile", "Misty Step", "Web", "Scorching Ray"],
        _ => match subclass { _ => &[] },
    }
}

fn cantrip_options(class: &str) -> &'static [&'static str] {
    match class {
        "Druid" => &["Thorn Whip (pull it ten feet, into the line)", "Produce Flame (light that throws)", "Guidance (a d4 on every check that matters)", "Druidcraft (weather, a flower, a candle out)"],
        "Cleric" => &["Toll the Dead", "Thaumaturgy", "Word of Radiance"],
        "Warlock" => &["Minor Illusion", "Prestidigitation", "Toll the Dead"],
        "Bard" => &["Vicious Mockery", "Minor Illusion", "Mage Hand"],
        "Sorcerer" | "Wizard" => &["Fire Bolt", "Minor Illusion", "Mage Hand", "Prestidigitation"],
        "Artificer" => &["Mending (anything that is not a person)", "Guidance", "Fire Bolt", "Thorn Whip"],
        _ => &[],
    }
}

fn feat_options(class: &str) -> &'static [&'static str] {
    match class {
        "Paladin" => &["Ability Score Improvement (+2 Strength or +1/+1)", "Sentinel", "Great Weapon Master", "Shield Master", "War Caster"],
        "Ranger" => &["Ability Score Improvement (+2 Dexterity)", "Crossbow Expert", "Sharpshooter", "Skulker", "Alert"],
        "Druid" => &["Ability Score Improvement (+2 Wisdom)", "War Caster", "Resilient (Constitution)", "Telekinetic"],
        "Cleric" => &["Ability Score Improvement (+2 Wisdom)", "War Caster", "Telekinetic", "Resilient (Constitution)"],
        "Warlock" => &["Ability Score Improvement (+2 Charisma)", "Spell Sniper", "War Caster", "Fey Touched"],
        "Fighter" => &["Ability Score Improvement", "Sentinel", "Great Weapon Master", "Polearm Master"],
        "Artificer" => &["Ability Score Improvement (+2 Intelligence)", "Crossbow Expert", "War Caster", "Sharpshooter"],
        _ => &["Ability Score Improvement", "War Caster", "Alert"],
    }
}

/// Spells a 2014 subclass grants that D&D Beyond does not attach to a 2024
/// class sheet; the sheet should carry them by hand.
fn subclass_grants(subclass: &str, level: u32) -> Vec<&'static str> {
    let s = subclass.to_lowercase();
    let mut v = vec![];
    if s.starts_with("twilight") {
        v.extend(["Faerie Fire", "Sleep"]);
        if level >= 3 { v.extend(["Moonbeam", "See Invisibility"]); }
        if level >= 5 { v.extend(["Aura of Vitality", "Leomund's Tiny Hut"]); }
    }
    v
}

// ---- Reading the sheet ----

/// An ability score as the sheet shows it: the base stat (ids 1..=6), any
/// override, the bonus column, and every `<ability>-score` modifier from
/// race, background, class, feat or item.
fn ability_score(d: &Value, id: u64, sub_type: &str) -> i64 {
    let pick = |key: &str| d[key].as_array().and_then(|a| a.iter().find(|x| x["id"] == id)).and_then(|x| x["value"].as_i64());
    if let Some(o) = pick("overrideStats") { return o; }
    let base = pick("stats").unwrap_or(10) + pick("bonusStats").unwrap_or(0);
    let mods: i64 = d["modifiers"].as_object().map(|m| m.values().flat_map(|v| v.as_array().into_iter().flatten())
        .filter(|x| x["subType"] == sub_type && x["type"] == "bonus")
        .filter_map(|x| x["value"].as_i64()).sum()).unwrap_or(0);
    base + mods
}

fn s(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }

fn names_in(list: Option<&Vec<Value>>) -> Vec<String> {
    list.map(|l| l.iter().filter_map(|x| x["definition"]["name"].as_str().map(String::from)).collect()).unwrap_or_default()
}

pub fn audit(d: &Value) -> Report {
    let classes = d["classes"].as_array().cloned().unwrap_or_default();
    let primary = classes.iter().find(|c| c["isStartingClass"] == true).or(classes.first());
    let class = primary.map(|c| s(&c["definition"]["name"])).unwrap_or_default();
    let subclass = primary.and_then(|c| c["subclassDefinition"]["name"].as_str().map(String::from));
    let level: u32 = classes.iter().map(|c| c["level"].as_u64().unwrap_or(0) as u32).sum();
    let mut r = Report { name: s(&d["name"]), class: class.clone(), subclass: subclass.clone(), level, ..Default::default() };
    if level == 0 { return r; }
    let idx = (level.min(20) - 1) as usize;

    // Class spell list: for a 2024 class, D&D Beyond lists what is prepared;
    // for a 2014-style sheet it flags `prepared`. Use flags when any are set.
    let class_spells: Vec<&Value> = d["classSpells"].as_array().map(|a| a.iter().flat_map(|cs| cs["spells"].as_array().into_iter().flatten()).collect()).unwrap_or_default();
    let uses_flags = class_spells.iter().any(|x| x["prepared"] == true);
    let own: Vec<&Value> = class_spells.iter().copied()
        .filter(|x| x["definition"]["level"].as_u64().unwrap_or(0) > 0)
        .filter(|x| x["alwaysPrepared"] != true)
        .filter(|x| !uses_flags || x["prepared"] == true)
        .collect();
    let own_names: Vec<String> = own.iter().map(|x| s(&x["definition"]["name"])).collect();
    let cantrips: Vec<String> = class_spells.iter().filter(|x| x["definition"]["level"].as_u64().unwrap_or(1) == 0).map(|x| s(&x["definition"]["name"])).collect();
    let granted: Vec<String> = names_in(d["spells"]["class"].as_array());
    let feat_spells: Vec<String> = names_in(d["spells"]["feat"].as_array());
    let race_spells: Vec<String> = names_in(d["spells"]["race"].as_array());
    let all_spells: Vec<String> = own_names.iter().chain(granted.iter()).chain(feat_spells.iter()).chain(race_spells.iter()).chain(cantrips.iter()).cloned().collect();
    let has = |name: &str| all_spells.iter().any(|n| n.eq_ignore_ascii_case(name) || n.to_lowercase().starts_with(&name.to_lowercase()));
    let not_had = |opts: &'static [&'static str]| -> Vec<&'static str> {
        opts.iter().copied().filter(|o| { let key = o.split(" (").next().unwrap_or(o); !has(key) }).collect()
    };

    if let Some(table) = prepared_table(&class) {
        let want = table[idx];
        if own_names.len() < want {
            r.findings.push(Finding { what: "prepared spells".into(), have: own_names.len(), want, options: not_had(spell_options(&class, subclass.as_deref())).into_iter().take(4).collect() });
        }
    } else if class == "Artificer" {
        let int = ability_score(d, 4, "intelligence-score");
        let want = (((int - 10).div_euclid(2)) + (level as i64 / 2)).max(1) as usize;
        if own_names.len() < want {
            r.findings.push(Finding { what: "prepared spells".into(), have: own_names.len(), want, options: not_had(spell_options(&class, None)).into_iter().take(4).collect() });
        }
    }
    if let Some(want) = cantrips_known(&class, level) {
        if cantrips.len() < want {
            r.findings.push(Finding { what: "cantrips".into(), have: cantrips.len(), want, options: not_had(cantrip_options(&class)).into_iter().take(3).collect() });
        }
    }
    if level >= 3 && subclass.is_none() {
        r.findings.push(Finding { what: "subclass".into(), have: 0, want: 1, options: vec![] });
    }
    if level >= 4 {
        let feats: Vec<String> = names_in(d["feats"].as_array());
        let general = feats.iter().filter(|f| is_general_feat(f)).count();
        if general == 0 {
            r.findings.push(Finding { what: "level-4 feat or ability score improvement".into(), have: 0, want: 1, options: feat_options(&class).to_vec() });
        }
    }
    if let Some(sub) = &subclass {
        let missing: Vec<&str> = subclass_grants(sub, level).into_iter().filter(|g| !has(g)).collect();
        if !missing.is_empty() {
            r.notes.push(format!("Your {sub} spells are not on the sheet: {}. D&D Beyond does not always attach a 2014 subclass's spells to a 2024 class; add them by hand, they are always prepared and cost nothing.", missing.join(", ")));
        }
    }
    // Hit points below the fixed average, before Constitution.
    let die = hit_die(&class);
    let avg = die + (level - 1) * (die / 2 + 1);
    if let Some(base) = d["baseHitPoints"].as_u64() {
        if (base as u32) < avg {
            r.notes.push(format!("Base hit points are {base}; the fixed average for a level {level} {class} is {avg}. If you rolled, that is the dice; if not, ask the DM about taking the average."));
        }
    }
    r
}

// ---- The letter ----

/// The Academy's motto, from its gate.
pub const MOTTO: &str = "Strength to serve. Heart to protect.";

/// The report as the Academy sends it: an instructor writing to a
/// student, plain and warm, short sentences, no lecture. A sheet with
/// nothing to fix gets the visitor at the tree line.
pub fn letter(r: &Report) -> String {
    let first = r.name.split(' ').next().unwrap_or(&r.name).to_string();
    let who = match &r.subclass { Some(s) => format!("{} {}, {}", r.class, r.level, s), None => format!("{} {}", r.class, r.level) };
    let mut out = String::new();
    out.push_str(&format!("{first}. We looked over your sheet at the Academy today. {who}.\n"));
    if r.complete() && r.notes.is_empty() {
        out.push_str("\nEverything the level gives you is on the page. Nothing to fix; only to use. The visitor at the tree line watched you train. It seemed to approve.\n");
    } else {
        if r.complete() {
            out.push_str("\nThe level is all there. Two things worth your eye:\n");
        } else {
            out.push_str("\nYou have grown, and the page has not caught up yet; that is the usual order of things. What the level still has for you:\n");
        }
        for f in &r.findings {
            if f.want == 1 && f.have == 0 && f.what.starts_with("level-4") {
                out.push_str(&format!("\n**A feat, or two points.** We do not see one. If you took the ability score, good; if you took nothing, take something. For a {}: {}.\n", r.class.to_lowercase(), join_options(&f.options, 3)));
            } else if f.what == "subclass" {
                out.push_str("\n**Your path.** At third level you choose one, and the sheet has none. Choose.\n");
            } else {
                let short = f.want - f.have;
                out.push_str(&format!("\n**{}.** ", capitalise(&f.what)));
                out.push_str(&match short { 1 => format!("The sheet has room for one more; you may carry {} at this level.", f.want), n => format!("The sheet has room for {n} more; you may carry {} at this level.", f.want) });
                if !f.options.is_empty() { out.push_str(&format!(" Where we would start: {}.", join_options(&f.options, 4))); }
                out.push('\n');
            }
        }
        for n in &r.notes { out.push_str(&format!("\n{n}\n")); }
        out.push_str("\nNone of this is a mark against you. Fill it in when you have a quiet minute; the fights go easier with it, and we are glad you are in them.\n");
    }
    out.push_str(&format!("\n{MOTTO}\n\u{2014} The Eaglesnout Academy"));
    out
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
}

fn join_options(opts: &[&str], n: usize) -> String {
    let v: Vec<&str> = opts.iter().copied().take(n).collect();
    match v.len() {
        0 => String::new(),
        1 => v[0].to_string(),
        _ => format!("{}, or {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sheet(class: &str, level: u64, spells: &[(&str, u64, bool)], cantrips: &[&str], feats: &[&str]) -> Value {
        let mut list: Vec<Value> = spells.iter().map(|(n, l, always)| json!({"definition": {"name": n, "level": l}, "prepared": false, "alwaysPrepared": always})).collect();
        list.extend(cantrips.iter().map(|c| json!({"definition": {"name": c, "level": 0}})));
        json!({
            "name": "Test Person",
            "baseHitPoints": 40,
            "classes": [{"level": level, "isStartingClass": true, "definition": {"name": class}, "subclassDefinition": {"name": "Some Path"}}],
            "classSpells": [{"spells": list}],
            "spells": {"class": [], "feat": [], "race": []},
            "feats": feats.iter().map(|f| json!({"definition": {"name": f}})).collect::<Vec<_>>(),
            "stats": [{"value": 10}, {"value": 10}, {"value": 10}, {"value": 16}, {"value": 10}, {"value": 10}],
        })
    }

    #[test]
    fn a_full_sheet_has_nothing_to_fix() {
        let d = sheet("Warlock", 4, &[("Hex", 1, false), ("Hellish Rebuke", 1, false), ("Hold Person", 2, false), ("Armor of Agathys", 1, false), ("Cloud of Daggers", 2, false)], &["Eldritch Blast", "Chill Touch", "Mind Sliver"], &["Tough", "Spell Sniper", "Dark Bargain"]);
        let r = audit(&d);
        assert!(r.complete(), "{:?}", r.findings);
        assert!(letter(&r).contains("Nothing to fix"));
        assert!(letter(&r).contains("tree line"));
    }

    #[test]
    fn a_ranger_with_no_spells_is_told_four_and_where_to_start() {
        let d = sheet("Ranger", 4, &[("Hunter's Mark", 1, true)], &[], &["Alert", "Archery", "Crossbow Expert", "Dark Bargain"]);
        let r = audit(&d);
        assert_eq!(r.findings.len(), 1);
        assert_eq!((r.findings[0].have, r.findings[0].want), (0, 4));
        assert!(r.findings[0].options[0].starts_with("Zephyr Strike"));
        let text = letter(&r);
        assert!(text.contains("room for 4 more; you may carry 4"), "{text}");
        assert!(text.contains(MOTTO));
        assert!(!text.contains("Kei"), "the founder is not the speaker");
    }

    #[test]
    fn a_druid_short_on_cantrips_and_a_paladin_with_no_feat() {
        let d = sheet("Druid", 4, &[("Speak with Animals", 1, false)], &["Elementalism"], &["Magic Initiate (Wizard)", "Dark Bargain"]);
        let r = audit(&d);
        let whats: Vec<&str> = r.findings.iter().map(|f| f.what.as_str()).collect();
        assert_eq!(whats, vec!["prepared spells", "cantrips", "level-4 feat or ability score improvement"]);
        assert_eq!((r.findings[0].have, r.findings[0].want), (1, 7));
        assert_eq!((r.findings[1].have, r.findings[1].want), (1, 3));
        let p = sheet("Paladin", 4, &[("Bless", 1, false), ("Command", 1, false), ("Wrathful Smite", 1, false), ("Detect Evil and Good", 1, false), ("Heroism", 1, false)], &[], &["Savage Attacker", "Interception", "Sentinel"]);
        assert!(audit(&p).complete());
    }

    #[test]
    fn prepared_flags_are_honoured_when_a_sheet_uses_them() {
        let mut d = sheet("Cleric", 4, &[("Bless", 1, false), ("Command", 1, false), ("Cure Wounds", 1, false)], &["Guidance", "Light", "Sacred Flame", "Spare the Dying"], &["Telekinetic"]);
        d["classSpells"][0]["spells"][0]["prepared"] = json!(true);
        d["classes"][0]["subclassDefinition"]["name"] = json!("Twilight Domain (TCoE)");
        let r = audit(&d);
        assert_eq!((r.findings[0].have, r.findings[0].want), (1, 7), "only the flagged spell counts");
        assert!(r.notes[0].contains("Moonbeam"), "{:?}", r.notes);
    }
}
