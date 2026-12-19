//! Maud templates — typed ports of the Astro pages.
//!
//! Every field access below is checked by rustc against models.rs. The CSS is
//! the Astro site's design system: theme tokens are read from the Astro app's
//! stylesheet at build time (one source of truth), page styles live in
//! assets/site.css (the union of the .astro scoped styles, deduped).

use crate::content::Entry;
use crate::models::{Character, CharacterSubtype, Enemy, Faction, GlossaryTerm, Item, Location, MagicItem, Monster, Spell, Status};
use maud::{DOCTYPE, Markup, PreEscaped, html};
use std::collections::HashMap;

pub const SITE_CSS: &str = include_str!("../assets/site.css");
pub const THEME_CSS: &str = include_str!("../assets/theme.css");
const EGG_JS: &str = include_str!("../assets/egg.js");
const FLUMPH_CSS: &str = include_str!("../assets/flumph.css");
const FLUMPH_JS: &str = include_str!("../assets/flumph.js");
const LISTFILTER_JS: &str = include_str!("../assets/listfilter.js");
const TUESDAY_CSS: &str = include_str!("../assets/tuesday.css");
const SLIME_CSS: &str = include_str!("../assets/slime.css");
const SLIME_JS: &str = include_str!("../assets/slime.js");
const TUESDAY_JS: &str = include_str!("../assets/tuesday.js");
const MCGLOOMFACE_CSS: &str = include_str!("../assets/mcgloomface.css");
const MCGLOOMFACE_JS: &str = include_str!("../assets/mcgloomface.js");
const SEARCH_JS: &str = include_str!("../assets/search.js");
const TABLE_JS: &str = include_str!("../assets/table.js");
const DM_JS: &str = include_str!("../assets/dm.js");
const SCREEN_JS: &str = include_str!("../assets/screen.js");
const DREAMS_JS: &str = include_str!("../assets/dreams.js");
const COMIC_JS: &str = include_str!("../assets/comic.js");
const BOOK_JS: &str = include_str!("../assets/book.js");
const PARTY_JS: &str = include_str!("../assets/party.js");
const WARDROBE_JS: &str = include_str!("../assets/wardrobe.js");
const LOGIN_JS: &str = include_str!("../assets/login.js");
const PASSKEYS_JS: &str = include_str!("../assets/passkeys.js");

/// slug -> (display name, path) for cross-entity links.
pub type Lookup = HashMap<String, (String, String)>;

fn sigil(name: &str) -> String {
    let n = name.strip_prefix("The ").unwrap_or(name);
    n.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

/// Base layout: the port of BaseLayout.astro.
/// Mount the WASM ambience layer (crates/ambience) with the given mood.
fn ambience(mood: &str) -> Markup {
    html! {
        div data-ambience=(mood) aria-hidden="true" {}
        script type="module" { (PreEscaped("import init from '/ambience/ambience.js'; init();")) }
    }
}

pub fn base(title: &str, description: &str, body: Markup) -> Markup {
    base_inner(title, description, body, false)
}

/// base() plus robots-noindex — for hidden/unlisted pages (the dream journal).
pub fn base_hidden(title: &str, description: &str, body: Markup) -> Markup {
    base_inner(title, description, body, true)
}

fn base_inner(title: &str, description: &str, body: Markup, noindex: bool) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) }
                meta name="description" content=(description);
                @if noindex { meta name="robots" content="noindex"; }
                meta name="theme-color" content="#07070c";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                meta property="og:type" content="website";
                meta property="og:title" content=(title);
                meta property="og:description" content=(description);
                meta property="og:site_name" content="Eternal Tuesday";
                meta name="twitter:card" content="summary";
                link rel="stylesheet" href="/css/theme.css";
                link rel="stylesheet" href="/css/site.css";
            }
            body {
                div class="veil" aria-hidden="true" {}
                (body)
            }
        }
    }
}

fn crumb(items: &[(&str, Option<&str>)]) -> Markup {
    html! {
        nav class="crumb" {
            @for (i, (label, href)) in items.iter().enumerate() {
                @if i > 0 { span class="crumb__sep" { "/" } }
                @if let Some(h) = href { a href=(h) { (label) } } @else { span { (label) } }
            }
        }
    }
}

/// The landing page — port of index.astro.
pub fn index_page(
    pcs: &[&Entry<Character>],
    latest_session: Option<&Entry<crate::models::SessionLog>>,
    session_count: usize,
    drawn_pages: usize,
    spell_count: usize,
    glossary_count: usize,
) -> Markup {
    // The roster is who still walks. A departed member keeps a line under
    // it, with a lamp, until the chronicle says otherwise.
    let walking: Vec<&&Entry<Character>> = pcs.iter().filter(|e| e.meta.status == Status::Active).collect();
    let away: Vec<&&Entry<Character>> = pcs.iter().filter(|e| e.meta.status != Status::Active).collect();
    let tuesdays = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve"]
        .get(latest_session.map(|e| e.meta.number as usize).unwrap_or(session_count)).copied().map(String::from)
        .unwrap_or_else(|| session_count.to_string());
    let body = html! {
        div class="eclipse" aria-hidden="true" {}
        main class="stage" {
            p class="eyebrow" { "An Eternal\u{a0}Tuesday Campaign" }
            h1 class="land-title" { "The\u{a0}Afterdark" }
            div class="arc" {
                span class="rule" {}
                span class="arc__name" { "Ondergang" }
                span class="rule" {}
            }
            p class="arc__gloss" { "the downfall" }
            p class="teaser" {
                "The light kept its promise for a long time." br;
                "Then, one Tuesday, it didn\u{2019}t."
            }
            section class="party-block" aria-label="The party" {
                h2 class="party__heading" { "Those who walk out past the last of it" }
                ul class="roster" {
                    @for e in walking {
                        @let c = &e.meta;
                        @let kin = c.tags.iter().any(|t| t == "party") && c.name.contains("McGloomface");
                        li {
                            a class={ "card" @if kin { " card--kin" } } href={ "/characters/" (e.slug) } {
                                span class="card__sigil" aria-hidden="true" { (sigil(&c.name)) }
                                span class="card__name" { (c.name) }
                                span class="card__meta" {
                                    @if let Some(l) = c.level { "Lvl " (l) }
                                    @if let Some(r) = &c.race { " · " (r) }
                                    @if let Some(k) = &c.class { " · " (k) }
                                }
                                @if let Some(p) = &c.player { span class="card__player" { (p) } }
                            }
                        }
                    }
                }
                p class="kin-note" {
                    span class="kin-note__mark" { "\u{2766}" }
                    " Doom & Gloomy McGloomface — kin."
                }
                @for e in away {
                    p class="kin-note away-note" {
                        span class="kin-note__mark" { "\u{1f3ee}" }
                        " " a class="away-note__link" href={ "/characters/" (e.slug) } { (e.meta.name) }
                        " walks his own road. A lamp is lit."
                    }
                }
            }
            // ---- The descent: the site's rooms, arranged by depth. Each
            // stratum sits lower and darker; the live tools are deepest
            // because that is where the campaign is going. ----
            section class="stratum stratum--1" aria-label="The tale" {
                div class="depth-rule" { span { "below, the tale" } }
                div class="doors" {
                    a class="door" href="/sessions" {
                        span class="door__name" { "The Chronicle" }
                        span class="door__gloss" {
                            @if let Some(s) = latest_session { (s.meta.name) }
                            @else { "the tale so far" }
                        }
                    }
                    @if drawn_pages > 0 {
                        a class="door" href="/sessions" {
                            span class="door__name" { "The Comics" }
                            span class="door__gloss" { (drawn_pages) " pages drawn, one book an episode" }
                        }
                    }
                    a class="door" href="/music" {
                        span class="door__name" { "The Music" }
                        span class="door__gloss" { "every song the table has earned" }
                    }
                }
            }
            section class="stratum stratum--2" aria-label="The library" {
                div class="depth-rule" { span { "below that, the library" } }
                div class="doors" {
                    a class="door" href="/reference" {
                        span class="door__name" { "Reference" }
                        span class="door__gloss" { (spell_count) " spells · " (glossary_count) " terms · the rules of the dark" }
                    }
                    a class="door" href="/party" {
                        span class="door__name" { "The Academy" }
                        span class="door__gloss" { "training notes and a card for each of you, for when the dice are out" }
                    }
                    a class="door" href="/search" {
                        span class="door__name" { "Search" }
                        span class="door__gloss" { "ask the stacks" }
                    }
                }
            }
            section class="stratum stratum--3" aria-label="The deep dark" {
                div class="depth-rule depth-rule--last" { span { "and below everything, the dark" } }
                div class="doors" {
                    a class="door door--deep" href="/darkness" {
                        span class="door__name" { "The Darkness Clock" }
                        span class="door__gloss" { "how much light is left" }
                    }
                    a class="door door--deep" href="/table" {
                        span class="door__name" { "The Table" }
                        span class="door__gloss" { "sheets, the board, the door in" }
                    }
                }
            }
            footer class="land-foot" {
                p class="foot__line" { (tuesdays) " Tuesdays down. The rest is descent." }
                p class="foot__mark" {
                    "kept by " a class="foot__link" href="/scribe" { "Quillim Underleaf" }
                    " · " a class="foot__link" href="/eternal-tuesday" { "eternaltuesday.com" }
                    " · " a class="foot__link" href="/mcgloomface" { "House McGloomface" }
                    " · " span { "MMXXVI · forged in Rust" }
                }
            }
        }
    };
    base(
        "The Afterdark · Eternal Tuesday",
        "Ondergang — the first campaign of Eternal Tuesday. Six souls walk out past the last of the light.",
        body,
    )
}

fn modifier(score: u8) -> i32 {
    (score as i32 - 10).div_euclid(2)
}

fn fmt_mod(m: i32) -> String {
    if m >= 0 { format!("+{m}") } else { format!("{m}") }
}

/// All 18 skills with their governing ability (5e 2024).
const ALL_SKILLS_ABIL: [(&str, &str); 18] = [
    ("Acrobatics", "dex"), ("Animal Handling", "wis"), ("Arcana", "int"),
    ("Athletics", "str"), ("Deception", "cha"), ("History", "int"),
    ("Insight", "wis"), ("Intimidation", "cha"), ("Investigation", "int"),
    ("Medicine", "wis"), ("Nature", "int"), ("Perception", "wis"),
    ("Performance", "cha"), ("Persuasion", "cha"), ("Religion", "int"),
    ("Sleight of Hand", "dex"), ("Stealth", "dex"), ("Survival", "wis"),
];

/// The full character sheet — faithful maud port of the Astro
/// character-sheet component suite (AbilityScoresBlock, CombatStatsPanel,
/// SkillsGrid, SpellcastingSection, FeaturesSection, EquipmentSection).
fn full_sheet(c: &Character, spell_slugs: &HashMap<String, String>) -> Markup {
    let scores = c.ability_scores.as_ref().expect("caller checks");
    let pb = c.combat.as_ref().and_then(|x| x.proficiency_bonus).unwrap_or(2);
    let score_of = |k: &str| -> Option<u8> {
        match k {
            "str" => scores.str, "dex" => scores.dex, "con" => scores.con,
            "int" => scores.int, "wis" => scores.wis, "cha" => scores.cha,
            _ => None,
        }
    };
    let save_prof = |k: &str| -> bool {
        c.saving_throws.as_ref().is_some_and(|s| match k {
            "str" => s.str, "dex" => s.dex, "con" => s.con,
            "int" => s.int, "wis" => s.wis, "cha" => s.cha,
            _ => false,
        })
    };

    html! {
        // ---- Ability scores (AbilityScoresBlock) ----
        section class="ability-scores" {
            h3 class="sheet__title" { "Ability Scores" }
            div class="ability-scores__grid" {
                @for (key, abbr) in [("str","STR"),("dex","DEX"),("con","CON"),("int","INT"),("wis","WIS"),("cha","CHA")] {
                    @let score = score_of(key);
                    @let prof = save_prof(key);
                    div class="ability-card" {
                        span class="ability-card__abbr" { (abbr) }
                        span class="ability-card__score" { @if let Some(s) = score { (s) } @else { "—" } }
                        span class="ability-card__modifier" { @if let Some(s) = score { (fmt_mod(modifier(s))) } @else { "—" } }
                        div class={ "ability-card__save" @if prof { " ability-card__save--proficient" } } {
                            span class="ability-card__save-label" { "Save" }
                            span class="ability-card__save-value" {
                                @if prof { span class="proficiency-dot" title="Proficient" { "●" } " " }
                                @if let Some(s) = score {
                                    (fmt_mod(modifier(s) + if prof { pb } else { 0 }))
                                } @else { "—" }
                            }
                        }
                    }
                }
            }
        }

        // ---- Combat (CombatStatsPanel: AC shield, HP bar, speed, init, prof) ----
        @if let Some(combat) = &c.combat {
            section class="combat-stats" {
                h3 class="sheet__title" { "Combat" }
                div class="combat-stats__grid" {
                    div class="stat-block stat-block--ac" {
                        div class="ac-shield" { span class="ac-value" { @if let Some(ac) = combat.ac { (ac) } @else { "—" } } }
                        span class="stat-label" { "Armor Class" }
                    }
                    div class="stat-block stat-block--hp" {
                        div class="hp-display" {
                            span class="hp-current" { @if let Some(hp) = combat.hp { (hp) } @else { "—" } }
                            span class="hp-divider" { "/" }
                            span class="hp-max" { @if let Some(m) = combat.max_hp { (m) } @else { "—" } }
                            @if let Some(t) = combat.temp_hp { @if t > 0 { span class="hp-temp" { "+" (t) } } }
                        }
                        @let pct = match (combat.hp, combat.max_hp) {
                            (Some(hp), Some(max)) if max > 0 => ((hp as f32 / max as f32) * 100.0).clamp(0.0, 100.0),
                            _ => 100.0,
                        };
                        @let color = if pct <= 25.0 { "var(--color-error)" } else if pct <= 50.0 { "var(--color-warning)" } else { "var(--color-success)" };
                        div class="hp-bar" {
                            div class="hp-bar__fill" style={ "width: " (pct) "%; background: " (color) } {}
                        }
                        span class="stat-label" { "Hit Points" }
                        @if let Some(hd) = &combat.hit_dice { span class="hit-dice" { "Hit Dice: " (hd) } }
                    }
                    div class="stat-block" {
                        span class="stat-value" { @if let Some(s) = combat.speed { (s) } @else { "—" } }
                        span class="stat-unit" { "ft" }
                        span class="stat-label" { "Speed" }
                    }
                    div class="stat-block" {
                        span class="stat-value" { @if let Some(i) = combat.initiative { (fmt_mod(i)) } @else { "—" } }
                        span class="stat-label" { "Initiative" }
                    }
                    div class="stat-block" {
                        span class="stat-value" { "+" (pb) }
                        span class="stat-label" { "Proficiency" }
                    }
                }
            }
        }

        // ---- Skills (SkillsGrid: all 18, computed, proficiency-tinted) ----
        section class="skills-section" {
            h3 class="sheet__title" { "Skills" }
            div class="skills-grid-18" {
                @for (name, abil) in ALL_SKILLS_ABIL {
                    @let known = c.skills.iter().find(|s| s.name.eq_ignore_ascii_case(name));
                    @let prof = known.is_some_and(|s| s.proficient);
                    @let exp = known.is_some_and(|s| s.expertise);
                    @let bonus = known.and_then(|s| s.bonus).unwrap_or_else(|| {
                        score_of(abil).map(modifier).unwrap_or(0)
                            + if exp { pb * 2 } else if prof { pb } else { 0 }
                    });
                    div class={ "skill-row" @if exp { " skill-row--expertise" } @else if prof { " skill-row--proficient" } } {
                        span class="skill-row__dot" {
                            @if exp { "◆" } @else if prof { "●" } @else { "○" }
                        }
                        span class="skill-row__name" { (name) }
                        span class="skill-row__abil" { (abil.to_uppercase()) }
                        span class="skill-row__bonus" { (fmt_mod(bonus)) }
                    }
                }
            }
            @if let Some(pp) = c.senses.as_ref().and_then(|s| s.passive_perception) {
                p class="sheet-line" { span class="sheet-line__k" { "Passive Perception" } (pp) }
            }
        }

        // ---- Spellcasting (SpellcastingSection: stats + slot pips + lists) ----
        @if let Some(sc) = &c.spellcasting {
            section class="spellcasting" {
                h3 class="sheet__title" { "Spellcasting" }
                div class="spell-stats" {
                    @if let Some(a) = &sc.ability {
                        div class="spell-stat" { span class="spell-stat__v" { (a.to_uppercase()) } span class="spell-stat__k" { "Ability" } }
                    }
                    @if let Some(dc) = sc.spell_save_dc {
                        div class="spell-stat" { span class="spell-stat__v" { (dc) } span class="spell-stat__k" { "Save DC" } }
                    }
                    @if let Some(ab) = sc.spell_attack_bonus {
                        div class="spell-stat" { span class="spell-stat__v" { (fmt_mod(ab)) } span class="spell-stat__k" { "Spell Attack" } }
                    }
                }
                @if let Some(p) = &sc.pact_slots {
                    div class="slot-row" {
                        span class="slot-row__label" { "Pact Slots (L" (p.level) ")" }
                        span class="slot-row__pips" {
                            @for i in 0..p.total { @if i < p.total - p.expended { span class="pip pip--full" {} } @else { span class="pip" {} } }
                        }
                    }
                }
                @for s in &sc.spell_slots {
                    div class="slot-row" {
                        span class="slot-row__label" { "Level " (s.level) " Slots" }
                        span class="slot-row__pips" {
                            @for i in 0..s.total { @if i < s.total - s.expended { span class="pip pip--full" {} } @else { span class="pip" {} } }
                        }
                    }
                }
                @for (label, list) in [("Cantrips", &sc.cantrips), ("Prepared", &sc.prepared_spells), ("Known", &sc.known_spells)] {
                    @if !list.is_empty() {
                        p class="sheet-line" { span class="sheet-line__k" { (label) } }
                        (spell_list(list, spell_slugs))
                    }
                }
            }
        }

        // ---- Attacks (from the sheet of record; finesse-aware math) ----
        @if !c.attacks.is_empty() {
            section class="attacks-section" {
                h3 class="sheet__title" { "Attacks" }
                table class="attacks" {
                    thead { tr { th { "Attack" } th { "To hit" } th { "Damage" } th { "Notes" } } }
                    tbody {
                        @for a in &c.attacks {
                            tr {
                                td { (a.name) }
                                td class="attacks__bonus" { (if a.bonus >= 0 { format!("+{}", a.bonus) } else { format!("{}", a.bonus) }) }
                                td { (a.damage) }
                                td class="attacks__notes" { (a.notes.as_deref().unwrap_or("")) }
                            }
                        }
                    }
                }
            }
        }

        // ---- Personality (only what the player wrote) ----
        @if let Some(p) = &c.personality {
            @let entries: Vec<(&str, &str)> = [("Traits", p.traits.as_deref()), ("Ideals", p.ideals.as_deref()), ("Bonds", p.bonds.as_deref()), ("Flaws", p.flaws.as_deref())].into_iter().filter_map(|(k, v)| v.map(|v| (k, v))).collect();
            @if !entries.is_empty() {
                section class="personality-section" {
                    h3 class="sheet__title" { "Personality" }
                    @for (k, v) in entries {
                        p class="personality__line" { strong { (k) ": " } (v) }
                    }
                }
            }
        }

        // ---- Features (FeaturesSection) ----
        @if !c.features.is_empty() {
            section class="features-section" {
                h3 class="sheet__title" { "Features" }
                ul class="features" {
                    @for f in &c.features {
                        li class="feature" {
                            span class="feature__name" { (f.name) }
                            span class="feature__src" { (f.source) @if let Some(l) = f.level { " · lvl " (l) } }
                            @if let Some(d) = &f.description { p class="feature__desc" { (d) } }
                        }
                    }
                }
            }
        }

        // ---- Equipment (EquipmentSection: equipped slots + pack + coin) ----
        @if let Some(eq) = &c.equipment {
            @if !eq.equipped.is_empty() || !eq.mundane.is_empty() || eq.currency.is_some() {
                section class="equipment-section" {
                    h3 class="sheet__title" { "Equipment" }
                    @if !eq.equipped.is_empty() {
                        div class="equipped-grid" {
                            @for it in &eq.equipped {
                                div class="equipped-item" {
                                    span class="equipped-item__slot" { (it.slot.replace('-', " ")) }
                                    span class="equipped-item__name" { (it.item.replace('-', " ")) }
                                    @if it.attuned { span class="equipped-item__attuned" title="Attuned" { "✦" } }
                                }
                            }
                        }
                    }
                    @if let Some(cur) = &eq.currency {
                        @let coins: Vec<String> = [("pp", cur.pp), ("gp", cur.gp), ("ep", cur.ep), ("sp", cur.sp), ("cp", cur.cp)].iter().filter(|(_, v)| *v > 0).map(|(k, v)| format!("{v} {k}")).collect();
                        @if !coins.is_empty() { p class="sheet-line" { span class="sheet-line__k" { "Coin" } (coins.join(" · ")) } }
                    }
                    @if !eq.mundane.is_empty() {
                        ul class="gear" {
                            @for it in &eq.mundane {
                                li class="gear__item" { (it.name) @if it.quantity > 1 { span class="gear__qty" { " ×" (it.quantity) } } }
                            }
                        }
                    }
                }
            }
        }

        // ---- Languages & proficiencies ----
        @let langs_profs: Vec<(&str, &Vec<String>)> = [("Languages", &c.languages), ("Armor", &c.armor_proficiencies), ("Weapons", &c.weapon_proficiencies), ("Tools", &c.tool_proficiencies)].into_iter().filter(|(_, v)| !v.is_empty()).collect();
        @if !langs_profs.is_empty() {
            section class="prof-section" {
                @for (k, v) in &langs_profs {
                    p class="sheet-line" { span class="sheet-line__k" { (k) } (v.join(", ")) }
                }
            }
        }
    }
}

/// Render a list of spell names, linked into the spellbook where known.
/// Lookup is by normalized name (curly vs straight apostrophes).
fn spell_list(names: &[String], spell_slugs: &HashMap<String, String>) -> Markup {
    html! {
        ul class="spell-list" {
            @for n in names {
                li {
                    @if let Some(slug) = spell_slugs.get(&crate::content::normalize_name(n)) {
                        a class="spell-link" href={ "/spells/" (slug) } { (n) }
                    } @else { span { (n) } }
                }
            }
        }
    }
}

/// Every comic page an entity was drawn on, grouped by book; each
/// thumbnail opens the reader at that page. Empty when drawn nowhere.
/// The model sheets a character is drawn from, and a slot for the outfits
/// the table asks the bot for, which arrive at runtime from the dream
/// journal. Hidden entirely when there is nothing to show.
fn sheets_strip(slug: &str, sheets: &[crate::models::ModelSheet]) -> Markup {
    html! {
        section class="sheets" aria-labelledby="sheets-title" hidden[sheets.is_empty()] {
            h2 id="sheets-title" class="sheets__title" { "Model sheets" }
            p class="sheets__lede" { "The drawings every comic page is matched against: the design, the poses, and anything the table has asked for. " code { "/sheet" } " in Discord draws a first one, " code { "/wardrobe" } " draws a character in different gear, and both appear here." }
            ul class="sheets__list" {
                @for m in sheets {
                    li {
                        figure class="sheets__item" {
                            a href=(m.file) { img src=(m.file) alt=(format!("{} model sheet, {}", slug, m.label())) loading="lazy" decoding="async" width="1536" height="1024"; }
                            figcaption class="sheets__cap" { span class="sheets__label" { (m.label()) } }
                        }
                    }
                }
            }
            ul class="sheets__list sheets__wardrobe" data-slug=(slug) {}
        }
        script { (PreEscaped(WARDROBE_JS)) }
    }
}

/// `/sheets`: every model sheet on the site, by character.
pub fn sheets_page(gallery: &[(String, String, Vec<crate::models::ModelSheet>)]) -> Markup {
    let body = html! {
        div class="page" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Model Sheets", None)]))
            header class="phead" {
                h1 class="ptitle" { "Model Sheets" }
                p class="psub" { "The drawings the comic pages are matched against, one set per face. A design turnaround, a poses sheet, and whatever outfits the table has asked for. " code { "/wardrobe" } " in Discord draws a new one." }
            }
            @for (name, href, sheets) in gallery {
                section class="sheets sheets--gallery" {
                    h2 class="sheets__title" { a href=(href) { (name) } }
                    ul class="sheets__list" {
                        @for m in sheets {
                            li {
                                figure class="sheets__item" {
                                    a href=(m.file) { img src=(m.file) alt=(format!("{} model sheet, {}", name, m.label())) loading="lazy" decoding="async" width="1536" height="1024"; }
                                    figcaption class="sheets__cap" { span class="sheets__label" { (m.label()) } }
                                }
                            }
                        }
                    }
                }
            }
            footer class="pfoot" { a class="back" href="/reference" { "\u{2190} reference" } a class="back" href="/sessions" { "the comics \u{2192}" } }
        }
    };
    base("Model Sheets \u{00b7} The Afterdark", "The character model sheets the Afterdark's comic pages are drawn from.", body)
}

fn drawn_strip(drawn: &[crate::models::ComicAppearance]) -> Markup {
    if drawn.is_empty() { return html! {}; }
    // An entity no page's cast names still gets the book of its episode:
    // those entries are covers only, and the heading says so.
    let heading = if drawn.iter().all(|a| a.cover) { "In the comics" } else { "Drawn" };
    html! {
            // Every comic page this character was drawn on, grouped by
            // book; each thumbnail opens the reader at that page.
            section class="drawn" aria-labelledby="drawn-title" {
                h2 id="drawn-title" class="drawn__title" { (heading) }
                @let mut books: Vec<&str> = drawn.iter().map(|a| a.session_slug.as_str()).collect();
                @let _ = books.dedup();
                @for slug in books {
                    @let pages: Vec<&crate::models::ComicAppearance> = drawn.iter().filter(|a| a.session_slug == slug).collect();
                    @let first = pages[0];
                    div class="drawn__book" {
                        a class="drawn__name" href=(format!("/sessions/{}/comic", slug)) {
                            (first.title) @if let Some(n) = first.issue { " No. " (n) }
                            span class="drawn__episode" { (first.session_name) }
                        }
                        ul class="drawn__pages" {
                            @for a in pages {
                                li {
                                    a class="drawn__page" href=(format!("/sessions/{}/comic#p{}", slug, a.page)) title=(if a.cover { "cover".to_string() } else { format!("page {}", a.page) }) {
                                        img src=(format!("/comics/{}/{}", slug, a.file)) alt=(a.alt) loading="lazy" decoding="async" width="1024" height="1536";
                                        span class="drawn__folio" { @if a.cover { "cover" } @else { (a.page) } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
    }
}

/// A character page — port of characters/[slug].astro with the full typed
/// sheet: abilities, vitals, saves, skills, spellcasting, features, equipment.
pub fn character_page(entry: &Entry<Character>, lookup: &Lookup, spell_slugs: &HashMap<String, String>, drawn: &[crate::models::ComicAppearance], sheets: &[crate::models::ModelSheet]) -> Markup {
    let c = &entry.meta;
    let meta_bits: Vec<String> = [
        (c.subtype != CharacterSubtype::Pc).then(|| format!("{:?}", c.subtype).to_lowercase()),
        c.race.clone(),
        c.class.clone(),
        c.level.map(|l| format!("Level {l}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let line_bits: Vec<String> = [
        c.alignment.clone(),
        c.background.as_ref().map(|b| format!("{b} background")),
    ]
    .into_iter()
    .flatten()
    .collect();

    let body = html! {
        article class="entity" {
            (crumb(&[("The Afterdark", Some("/")), (&c.name, None)]))
            header class="ehead" {
                div class="ehead__portrait" data-egg=[c.egg.as_deref()] data-trick=[c.trick.as_deref()] {
                    @if let Some(p) = &c.portrait {
                        img class="portrait" src=(p) alt={ "Portrait of " (c.name) } width="120" height="120";
                    } @else {
                        span class="sigil" aria-hidden="true" { (sigil(&c.name)) }
                    }
                }
                div {
                    h1 class="ename" { (c.name) }
                    @if !meta_bits.is_empty() { p class="emeta" { (meta_bits.join(" · ")) } }
                    @if !line_bits.is_empty() { p class="eline" { (line_bits.join(" · ")) } }
                    @if let Some(p) = &c.player { p class="eplayer" { "played by " (p) } }
                    @if let Some(d) = &c.description { p class="edesc" { (d) } }
                }
            }

            @if c.ability_scores.is_some() {
                (full_sheet(c, spell_slugs))
            } @else {
                p class="pending" { "The sheet is not yet unsealed. Check back as the campaign unfolds." }
            }

            div class="prose" { (PreEscaped(&entry.body_html)) }

            (rels_aside("Kin & Bonds", &c.relationships, lookup))
            (drawn_strip(drawn))
            (sheets_strip(&entry.slug, sheets))
            footer class="efoot" { a class="back" href="/" { "\u{2190} back to the party" } }
        }
        @if let Some(egg) = &c.egg {
            audio id="egg-audio" src=(egg) preload="none" {}
            script { (PreEscaped(EGG_JS)) }
        } @else if c.trick.is_some() {
            script { (PreEscaped(EGG_JS)) }
        }
        // Content-driven atmosphere: `ambience: pact` in frontmatter and the
        // page starts breathing (Clawd's contract-red, the dreamer's motes…).
        @if let Some(mood) = c.ambience.as_deref() {
            (ambience(mood))
        }
    };
    base(
        &format!("{} · The Afterdark", c.name),
        c.description.as_deref().unwrap_or("A soul of the Afterdark."),
        body,
    )
}

/// Generic entity detail — port of EntityDetail.astro + its slug pages.
pub fn entity_page(
    name: &str,
    type_label: &str,
    subtype: &str,
    status: Status,
    description: Option<&str>,
    details: &[(&str, Option<Markup>)],
    tags: &[String],
    body_html: &str,
) -> Markup {
    let shown: Vec<(&str, &Markup)> = details
        .iter()
        .filter_map(|(k, v)| v.as_ref().map(|v| (*k, v)))
        .collect();
    let body = html! {
        article class="entity" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), (name, None)]))
            header class="ehead" {
                span class="sigil sigil--lg" aria-hidden="true" { (sigil(name)) }
                div {
                    p class="ekind" { (type_label) " · " (subtype.replace('-', " ")) }
                    h1 class="ename" { (name) }
                    @if status != Status::Active { span class="estatus" { (status.label()) } }
                    @if let Some(d) = description { p class="edesc" { (d) } }
                }
            }
            @if !shown.is_empty() {
                dl class="details" {
                    @for (k, v) in &shown {
                        div class="detail" { dt { (k) } dd { (v) } }
                    }
                }
            }
            @if !tags.is_empty() {
                ul class="tags" { @for t in tags { li class="tag" { (t) } } }
            }
            div class="prose" { (PreEscaped(body_html)) }
            footer class="efoot" { a class="back" href="/reference" { "\u{2190} back to reference" } }
        }
    };
    base(
        &format!("{name} · The Afterdark"),
        description.unwrap_or("An entity of the Afterdark."),
        body,
    )
}

/// A plain-text detail value.
fn text(s: &str) -> Markup {
    html! { (s) }
}

pub fn location_page(entry: &Entry<Location>, lookup: &Lookup, drawn: &[crate::models::ComicAppearance], sheets: &[crate::models::ModelSheet]) -> Markup {
    let l = &entry.meta;
    // A place's sheet comes from the repo or, drawn with /sheet, from the
    // journal; with neither the section stays hidden.
    let body = format!("{}{}{}", entry.body_html, drawn_strip(drawn).into_string(), sheets_strip(&entry.slug, sheets).into_string());
    entity_page(
        &l.name,
        "Location",
        &l.subtype,
        l.status,
        l.description.as_deref(),
        &[
            ("Terrain", l.terrain.as_deref().map(text)),
            ("Climate", l.climate.as_deref().map(text)),
            ("Population", l.population.as_deref().map(text)),
            // A slug: links when public, "unnamed" when the entity is gm-only.
            ("Controlled by", l.controlled_by.as_deref().map(|s| linked(lookup, s))),
        ],
        &l.tags,
        &body,
    )
}

pub fn faction_page(entry: &Entry<Faction>, lookup: &Lookup) -> Markup {
    let f = &entry.meta;
    entity_page(
        &f.name,
        "Faction",
        &f.subtype,
        f.status,
        f.description.as_deref(),
        &[
            ("Leader", f.leader.as_deref().map(|s| linked(lookup, s))),
            ("Headquarters", f.headquarters.as_deref().map(|s| linked(lookup, s))),
            ("Motto", f.motto.as_deref().map(text)),
        ],
        &f.tags,
        &entry.body_html,
    )
}

/// "Kin & Bonds" — the relationship aside, shared by every entity kind.
pub fn rels_aside(title: &str, rels: &[crate::models::Relationship], lookup: &Lookup) -> Markup {
    html! {
        @if !rels.is_empty() {
            aside class="rels" {
                h2 class="rels__title" { (title) }
                ul class="rels__list" {
                    @for rel in rels {
                        li class="rel" {
                            span class="rel__type" { (rel.kind) }
                            @if let Some((name, path)) = lookup.get(&rel.entity) {
                                a class="rel__ent" href=(path) { (name) }
                            } @else {
                                span class="rel__ent" { "someone unnamed" }
                            }
                            @if let Some(n) = &rel.note { span class="rel__note" { (n) } }
                        }
                    }
                }
            }
        }
    }
}

/// A link to a public entity — or a neutral placeholder. The slug itself is
/// never echoed: a reference to a gm-only or missing entity must not leak
/// its name onto a public page.
fn linked(lookup: &Lookup, slug: &str) -> Markup {
    match lookup.get(slug) {
        Some((name, path)) => html! { a href=(path) { (name) } },
        None => html! { span class="rel__note" { "unnamed" } },
    }
}

/// A foe's page — narrative, encounters, and how it ended (if it did).
pub fn enemy_page(entry: &Entry<Enemy>, lookup: &Lookup, sessions: &Lookup, drawn: &[crate::models::ComicAppearance], sheets: &[crate::models::ModelSheet]) -> Markup {
    let e = &entry.meta;
    let body = html! {
        article class="entity" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), (&e.name, None)]))
            header class="ehead" {
                span class="sigil sigil--lg" aria-hidden="true" { (sigil(&e.name)) }
                div {
                    p class="ekind" { "Foe · " (e.subtype.replace('-', " ")) }
                    h1 class="ename" { (e.name) }
                    @if e.status != Status::Active { span class="estatus" { (e.status.label()) } }
                    @if let Some(d) = &e.description { p class="edesc" { (d) } }
                }
            }
            dl class="details" {
                @if let Some(t) = &e.creature_type { div class="detail" { dt { "Kind" } dd { (t) } } }
                @if let Some(cr) = &e.cr { div class="detail" { dt { "Challenge" } dd { (cr) } } }
                @if let Some(l) = &e.lair { div class="detail" { dt { "Lair" } dd { (linked(lookup, l)) } } }
                @if let Some(m) = &e.master { div class="detail" { dt { "Serves" } dd { (linked(lookup, m)) } } }
                @if !e.encounters.is_empty() {
                    div class="detail" { dt { "Met in" } dd {
                        @for (i, sl) in e.encounters.iter().enumerate() {
                            @if i > 0 { ", " }
                            (linked(sessions, sl))
                        }
                    } }
                }
                @for d in &e.defeats {
                    div class="detail" { dt { "Fell in" } dd {
                        (linked(sessions, &d.session))
                        @if let Some(m) = &d.method { " — " (m) }
                        @if !d.defeated_by.is_empty() {
                            " (" @for (i, who) in d.defeated_by.iter().enumerate() { @if i > 0 { ", " } (linked(lookup, who)) } ")"
                        }
                    } }
                }
            }
            @if !e.tags.is_empty() {
                ul class="tags" { @for t in &e.tags { li class="tag" { (t) } } }
            }
            div class="prose" { (PreEscaped(&entry.body_html)) }
            (rels_aside("Ties", &e.relationships, lookup))
            (drawn_strip(drawn))
            (sheets_strip(&entry.slug, sheets))
            footer class="efoot" { a class="back" href="/reference" { "\u{2190} back to reference" } }
        }
    };
    base(&format!("{} · The Afterdark", e.name), e.description.as_deref().unwrap_or("A foe of the Afterdark."), body)
}

/// A thing's page — what it is, who holds it, where it has been.
pub fn item_page(entry: &Entry<Item>, lookup: &Lookup, sessions: &Lookup) -> Markup {
    let it = &entry.meta;
    let body = html! {
        article class="entity" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), (&it.name, None)]))
            header class="ehead" {
                span class="sigil sigil--lg" aria-hidden="true" { (sigil(&it.name)) }
                div {
                    p class="ekind" { "Thing · " (it.subtype.replace('-', " ")) }
                    h1 class="ename" { (it.name) }
                    @if it.status != Status::Active { span class="estatus" { (it.status.label()) } }
                    @if let Some(d) = &it.description { p class="edesc" { (d) } }
                }
            }
            dl class="details" {
                @if let Some(r) = &it.rarity { div class="detail" { dt { "Rarity" } dd { (r.replace('-', " ")) } } }
                @if it.attunement {
                    div class="detail" { dt { "Attunement" } dd { (it.attunement_requirements.as_deref().unwrap_or("required")) } }
                }
                @if let Some(o) = &it.current_owner { div class="detail" { dt { "Held by" } dd { (linked(lookup, o)) } } }
                @if let Some(l) = &it.location { div class="detail" { dt { "Last seen" } dd { (linked(lookup, l)) } } }
                @if let (Some(c), Some(m)) = (it.charges, it.max_charges) { div class="detail" { dt { "Charges" } dd { (c) " / " (m) } } }
                @if let Some(f) = &it.first_appearance { div class="detail" { dt { "Found in" } dd { (linked(sessions, f)) } } }
            }
            @if !it.properties.is_empty() {
                ul class="tags" { @for p in &it.properties { li class="tag" { (p) } } }
            }
            div class="prose" { (PreEscaped(&entry.body_html)) }
            @if !it.ownership_history.is_empty() {
                aside class="rels" {
                    h2 class="rels__title" { "Hands it has passed through" }
                    ul class="rels__list" {
                        @for o in &it.ownership_history {
                            li class="rel" {
                                span class="rel__ent" { (linked(lookup, &o.owner)) }
                                @if let Some(m) = &o.method { span class="rel__note" { (m) } }
                                @if let Some(sl) = &o.acquired_in { span class="rel__note" { "(" (linked(sessions, sl)) ")" } }
                            }
                        }
                    }
                }
            }
            (rels_aside("Ties", &it.relationships, lookup))
            footer class="efoot" { a class="back" href="/reference" { "\u{2190} back to reference" } }
        }
    };
    base(&format!("{} · The Afterdark", it.name), it.description.as_deref().unwrap_or("A thing of the Afterdark."), body)
}

/// Reference page — port of reference.astro (codex + cast + hidden flumph door).
pub fn reference_page(
    pcs: &[&Entry<Character>],
    npcs: &[&Entry<Character>],
    locations: &[Entry<Location>],
    factions: &[Entry<Faction>],
    enemies: &[&Entry<Enemy>],
    items: &[&Entry<Item>],
    spell_count: usize,
    glossary_count: usize,
    monster_count: usize,
    magic_item_count: usize,
    music_count: usize,
) -> Markup {
    let body = html! {
        div class="page" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", None)]))
            header class="phead" {
                h1 class="ptitle" { "Reference" }
                p class="psub" { "The codex of the Afterdark, and the whole of the SRD to draw from." }
            }
            section class="section" {
                h2 class="section__title" { "The Library" }
                div class="cards" {
                    a class="card-link" href="/spells" {
                        span class="card__count" { (spell_count) }
                        span class="card__title" { "Spellbook" }
                        span class="card__blurb" { "Every SRD spell, searchable by level and school." }
                    }
                    a class="card-link" href="/glossary" {
                        span class="card__count" { (glossary_count) }
                        span class="card__title" { "Rules Glossary" }
                        span class="card__blurb" { "Conditions, actions, and rules terms." }
                    }
                    a class="card-link" href="/monsters" {
                        span class="card__count" { (monster_count) }
                        span class="card__title" { "Bestiary" }
                        span class="card__blurb" { "Every SRD creature, by CR and type." }
                    }
                    a class="card-link" href="/magic-items" {
                        span class="card__count" { (magic_item_count) }
                        span class="card__title" { "The Vault" }
                        span class="card__blurb" { "Magic items, by rarity and category." }
                    }
                    a class="card-link" href="/reference/artificer" {
                        span class="card__count" { "I" }
                        span class="card__title" { "Class Primers" }
                        span class="card__blurb" { "The Artificer, in plain language, for the rest of the table." }
                    }
                    a class="card-link" href="/music" {
                        span class="card__count" { (music_count) }
                        span class="card__title" { "Music" }
                        span class="card__blurb" { "Character themes, the Ondergang, and the anthem." }
                    }
                }
            }
            section class="section" {
                h2 class="section__title" { "The Party" }
                ul class="plist" {
                    @for e in pcs {
                        li {
                            a class="plist__link" href={ "/characters/" (e.slug) } {
                                span class="plist__name" { (e.meta.name) }
                                span class="plist__meta" {
                                    @let bits: Vec<String> = [e.meta.race.clone(), e.meta.class.clone(), e.meta.level.map(|l| format!("Lvl {l}"))].into_iter().flatten().collect();
                                    (bits.join(" · "))
                                }
                            }
                        }
                    }
                }
            }
            section class="section" {
                h2 class="section__title" { "The Cast" }
                ul class="plist" {
                    @for e in npcs {
                        li {
                            a class="plist__link" href={ "/characters/" (e.slug) } {
                                span class="plist__name" { (e.meta.name) }
                                span class="plist__meta" { (e.meta.race.as_deref().unwrap_or("")) }
                            }
                        }
                    }
                }
            }
            section class="section" {
                h2 class="section__title" { "The Codex" }
                div class="codex" {
                    div class="codex__group" {
                        div class="codex__head" { span class="codex__name" { "Locations" } span class="codex__count" { (locations.len()) } }
                        ul class="codex__list" {
                            @for e in locations { li { a class="codex__link" href={ "/locations/" (e.slug) } { (e.meta.name) } } }
                        }
                    }
                    div class="codex__group" {
                        div class="codex__head" { span class="codex__name" { "Factions" } span class="codex__count" { (factions.len()) } }
                        ul class="codex__list" {
                            @for e in factions { li { a class="codex__link" href={ "/factions/" (e.slug) } { (e.meta.name) } } }
                        }
                    }
                    @if !enemies.is_empty() {
                        div class="codex__group" {
                            div class="codex__head" { span class="codex__name" { "Foes" } span class="codex__count" { (enemies.len()) } }
                            ul class="codex__list" {
                                @for e in enemies { li { a class="codex__link" href={ "/enemies/" (e.slug) } { (e.meta.name) } } }
                            }
                        }
                    }
                    @if !items.is_empty() {
                        div class="codex__group" {
                            div class="codex__head" { span class="codex__name" { "Things" } span class="codex__count" { (items.len()) } }
                            ul class="codex__list" {
                                @for e in items { li { a class="codex__link" href={ "/items/" (e.slug) } { (e.meta.name) } } }
                            }
                        }
                    }
                }
                p class="note" { "The codex fills in as the chronicle is written." }
            }
            p class="attribution" {
                "SRD content from the " em { "System Reference Document" } " (5.1 and 5.2.1) by Wizards of the Coast LLC, licensed under "
                a href="https://creativecommons.org/licenses/by/4.0/" { "CC-BY-4.0" } "."
            }
            footer class="pfoot" {
                a class="back" href="/" { "\u{2190} back to the party" }
                a class="back" href="/party" { "party tactics \u{2192}" }
                a class="surface" href="/flumph" aria-label="Look beyond the surface" { "the ugly thing may save you" }
            }
        }
    };
    base(
        "Reference · The Afterdark",
        "The Afterdark's codex and the full D&D 5e SRD reference.",
        body,
    )
}

/// One entry on the music page.
pub struct Track {
    title: &'static str,
    src: &'static str,
    credits: Vec<(String, String)>,
    gloss: Option<&'static str>,
    page: Option<String>,
}

/// A titled section of the music page.
pub struct MusicSection {
    pub title: &'static str,
    lede: Option<Markup>,
    pub tracks: Vec<Track>,
}

/// The whole soundtrack, hand-curated: this list is the single source of
/// truth for both the music page and the reference codex's track count.
pub fn music_sections(characters: &[Entry<Character>]) -> Vec<MusicSection> {
    let by_slug: HashMap<&str, &Character> =
        characters.iter().map(|e| (e.slug.as_str(), &e.meta)).collect();
    let credit = |slug: &str| -> (String, String) {
        by_slug
            .get(slug)
            .map(|c| (c.name.clone(), format!("/characters/{slug}")))
            .unwrap_or_else(|| (slug.to_string(), format!("/characters/{slug}")))
    };

    let party = vec![
        Track { title: "Doom and Gloom", src: "/audio/doom-and-gloom.mp3", credits: vec![credit("doom"), credit("gloomy")], gloss: Some("the McGloomface brothers"), page: Some("/characters/doom".into()) },
        Track { title: "Night-Kin", src: "/audio/night-kin.mp3", credits: vec![credit("doom"), credit("gloomy")], gloss: Some("the kin, by night"), page: None },
        Track { title: "Mighty Grozz", src: "/audio/mighty-grozz.mp3", credits: vec![credit("grozz")], gloss: None, page: Some("/characters/grozz".into()) },
        Track { title: "Keep It Mellow", src: "/audio/keep-it-mellow.mp3", credits: vec![credit("hiram")], gloss: None, page: Some("/characters/hiram".into()) },
        Track { title: "Brother Radek", src: "/audio/brother-radek.mp3", credits: vec![credit("radek")], gloss: None, page: Some("/characters/radek".into()) },
        Track { title: "Wind It Back Up", src: "/audio/wind-it-back-up.mp3", credits: vec![credit("ruby")], gloss: None, page: Some("/characters/ruby".into()) },
    ];
    // The tale, as it is told.
    let chronicle = vec![
        Track { title: "Into the Dark", src: "/audio/into-the-dark.mp3", credits: vec![], gloss: Some("Episode I"), page: None },
        Track { title: "Grand Slime", src: "/audio/grand-slime.mp3", credits: vec![credit("grozz")], gloss: Some("Episode II — the race"), page: Some("/sessions".into()) },
        Track { title: "Bottled Thunder", src: "/audio/bottled-thunder.mp3", credits: vec![], gloss: Some("Episode II — a bold tactical decision"), page: Some("/sessions".into()) },
        Track { title: "Song Unreturned", src: "/audio/song-unreturned.mp3", credits: vec![credit("flumph")], gloss: Some("Episode II — the unanswered call"), page: Some("/sessions".into()) },
        Track { title: "I Got Flumpfed", src: "/audio/i-got-flumpfed.mp3", credits: vec![credit("flumph"), credit("gloomy")], gloss: Some("Episode III — the stench spray"), page: Some("/sessions".into()) },
        Track { title: "Here's a Horn for Grozz (Remix)", src: "/audio/heres-a-horn-for-grozz.mp3", credits: vec![credit("grozz")], gloss: Some("Episode IV — the table raises a horn to the one who walked"), page: Some("/characters/grozz".into()) },
    ];
    let afterdark = vec![
        Track { title: "Ondergang", src: "/audio/ondergang.mp3", credits: vec![], gloss: Some("the downfall"), page: None },
        Track { title: "Ondergang (Reprise)", src: "/audio/ondergang-reprise.mp3", credits: vec![], gloss: Some("and again"), page: None },
    ];
    let table = vec![
        Track { title: "It Is Tuesday", src: "/audio/eternal-tuesday.mp3", credits: vec![], gloss: Some("the anthem"), page: None },
    ];
    vec![
        MusicSection { title: "The Party", lede: None, tracks: party },
        MusicSection { title: "The Chronicle", lede: Some(html! { "One track per episode, as the tale is told." }), tracks: chronicle },
        MusicSection { title: "The Afterdark", lede: Some(html! { "The theme of the campaign itself. " em { "Ondergang" } " — the downfall." }), tracks: afterdark },
        MusicSection { title: "The Table", lede: None, tracks: table },
    ]
}

/// Music page — port of music.astro, rendered from `music_sections`.
pub fn music_page(characters: &[Entry<Character>]) -> Markup {
    let sections = music_sections(characters);
    let track_li = |t: &Track| -> Markup {
        html! {
            li class="track" {
                div class="track__head" {
                    div class="track__meta" {
                        span class="track__title" { (t.title) }
                        span class="track__credit" {
                            @for (i, (name, path)) in t.credits.iter().enumerate() {
                                @if i > 0 { span class="track__amp" { " & " } }
                                a class="track__who" href=(path) { (name) }
                            }
                            @if let Some(g) = t.gloss {
                                @if !t.credits.is_empty() { " · " }
                                span class="track__gloss" { (g) }
                            }
                        }
                    }
                    @if let Some(p) = &t.page { a class="track__link" href=(p) { "page \u{2192}" } }
                }
                audio class="track__audio" controls preload="none" src=(t.src) {}
            }
        }
    };

    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Music", None)]))
            header class="phead" {
                h1 class="ptitle" { "Music" }
                p class="psub" { "The soundtrack of the Afterdark. Every character carries a theme — the same track hidden behind their portrait." }
            }
            @for s in &sections {
                section class="section" {
                    h2 class="section__title" { (s.title) }
                    @if let Some(l) = &s.lede { p class="lede" { (l) } }
                    ul class="tracks" { @for t in &s.tracks { (track_li(t)) } }
                }
            }
            footer class="pfoot" {
                a class="back" href="/reference" { "\u{2190} reference" }
                a class="back" href="/" { "the party \u{2192}" }
            }
        }
    };
    base(
        "Music · The Afterdark",
        "The soundtrack of The Afterdark — character themes, the Ondergang, and the anthem.",
        body,
    )
}

/// The Spellbook index — port of spells/index.astro (client-side filter).
pub fn spells_index(spells: &[Entry<Spell>]) -> Markup {
    let mut schools: Vec<&str> = spells.iter().map(|e| e.meta.school.as_str()).collect();
    schools.sort();
    schools.dedup();
    let body = html! {
        div class="page" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Spellbook", None)]))
            header class="phead phead--tight" {
                h1 class="ptitle" { "The Spellbook" }
                p class="psub" { (spells.len()) " spells · D&D 5e SRD 5.2" }
            }
            div class="controls" {
                input id="q" class="search" type="search" placeholder="Search spells…" autocomplete="off" aria-label="Search spells";
                select id="level" class="filter" data-filter="level" aria-label="Filter by level" {
                    option value="" { "All levels" }
                    option value="0" { "Cantrip" }
                    @for l in 1..=9 { option value=(l) { "Level " (l) } }
                }
                select id="school" class="filter" data-filter="school" aria-label="Filter by school" {
                    option value="" { "All schools" }
                    @for s in &schools { option value=(s) { (s) } }
                }
            }
            p id="count" class="count" data-noun="spells" { (spells.len()) " spells" }
            ul class="list" id="list" {
                @for e in spells {
                    @let s = &e.meta;
                    li class="row" data-name=(s.name.to_lowercase()) data-level=(s.level) data-school=(s.school) {
                        a class="row__link" href={ "/spells/" (e.slug) } {
                            span class="row__name" { (s.name) }
                            span class="row__meta" {
                                span class="rtag rtag--lvl" { (s.level_label()) }
                                span class="rtag" { (s.school) }
                                @if s.concentration { span class="rtag rtag--c" { "C" } }
                                @if s.ritual { span class="rtag rtag--r" { "R" } }
                            }
                        }
                    }
                }
            }
            p id="empty" class="empty" hidden { "No spells match." }
        }
        script { (PreEscaped(LISTFILTER_JS)) }
    };
    base("Spellbook · The Afterdark", &format!("Browse {} D&D 5e SRD spells.", spells.len()), body)
}

/// A spell page — port of spells/[slug].astro.
pub fn spell_page(entry: &Entry<Spell>) -> Markup {
    let s = &entry.meta;
    let school_cap = {
        let mut c = s.school.chars();
        c.next().map(|f| f.to_uppercase().to_string() + c.as_str()).unwrap_or_default()
    };
    let subtitle = if s.level == 0 {
        format!("{school_cap} cantrip")
    } else {
        format!("Level {} {}", s.level, s.school)
    };
    let components = s.components.join(", ")
        + &s.material.as_ref().map(|m| format!(" ({m})")).unwrap_or_default();
    let duration = if s.concentration { format!("Concentration, {}", s.duration) } else { s.duration.clone() };
    let stats: [(&str, &str); 4] = [
        ("Casting Time", s.casting_time.as_str()),
        ("Range", s.range.as_str()),
        ("Components", components.as_str()),
        ("Duration", duration.as_str()),
    ];
    let body = html! {
        article class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), (&s.name, None)]))
            header class="shead" {
                h1 class="ptitle" { (s.name) }
                p class="ssub" { (subtitle) @if s.ritual { " · ritual" } }
                @if !s.classes.is_empty() { p class="sclasses" { (s.classes.join(" · ")) } }
            }
            dl class="details" {
                @for (k, v) in &stats {
                    div class="detail" { dt { (k) } dd class="detail__plain" { (v) } }
                }
            }
            div class="prose" { (PreEscaped(&entry.body_html)) }
            footer class="pfoot" {
                a class="back" href="/reference" { "\u{2190} back to reference" }
                span class="src" { (s.source) }
            }
        }
    };
    base(&format!("{} · The Afterdark", s.name), &s.description, body)
}

/// The Rules Glossary index — port of glossary/index.astro.
pub fn glossary_index(terms: &[Entry<GlossaryTerm>]) -> Markup {
    let mut cats: Vec<&str> = terms.iter().filter_map(|e| e.meta.category.as_deref()).collect();
    cats.sort();
    cats.dedup();
    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Glossary", None)]))
            header class="phead phead--tight" {
                h1 class="ptitle" { "Rules Glossary" }
                p class="psub" { (terms.len()) " terms · D&D 5e SRD 5.2" }
            }
            div class="controls" {
                input id="q" class="search" type="search" placeholder="Search terms…" autocomplete="off" aria-label="Search terms";
                select id="cat" class="filter" data-filter="cat" aria-label="Filter by category" {
                    option value="" { "All categories" }
                    @for c in &cats { option value=(c) { (c.replace('-', " ")) } }
                }
            }
            p id="count" class="count" data-noun="terms" { (terms.len()) " terms" }
            ul class="list" id="list" {
                @for e in terms {
                    @let t = &e.meta;
                    li class="row" data-name=(t.name.to_lowercase()) data-cat=(t.category.as_deref().unwrap_or("")) {
                        a class="row__link" href={ "/glossary/" (e.slug) } {
                            span class="row__name" { (t.name) }
                            @if let Some(c) = &t.category { span class="rtag" { (c.replace('-', " ")) } }
                        }
                    }
                }
            }
            p id="empty" class="empty" hidden { "No terms match." }
        }
        script { (PreEscaped(LISTFILTER_JS)) }
    };
    base("Rules Glossary · The Afterdark", &format!("Browse {} D&D 5e rules terms.", terms.len()), body)
}

/// A glossary term page — port of glossary/[slug].astro.
pub fn glossary_page(entry: &Entry<GlossaryTerm>, by_slug: &HashMap<String, String>) -> Markup {
    let g = &entry.meta;
    let body = html! {
        article class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Glossary", Some("/glossary")), (&g.name, None)]))
            header class="shead" {
                h1 class="ptitle" { (g.name) }
                @if let Some(c) = &g.category { p class="ssub" { (c.replace('-', " ")) } }
            }
            div class="prose" { (PreEscaped(&entry.body_html)) }
            @if !g.see_also.is_empty() {
                aside class="see" {
                    h2 class="see__title" { "See also" }
                    ul class="see__list" {
                        @for r in &g.see_also {
                            li {
                                @if let Some(id) = by_slug.get(r) {
                                    a href={ "/glossary/" (id) } { (r) }
                                } @else { span { (r) } }
                            }
                        }
                    }
                }
            }
            footer class="pfoot" {
                a class="back" href="/glossary" { "\u{2190} back to glossary" }
                span class="src" { (g.source) }
            }
        }
    };
    base(&format!("{} · Rules Glossary", g.name), &g.description, body)
}

/// The eternal-tuesday anthem meme page — self-contained port.
pub fn tuesday_page() -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "It Is Tuesday · Eternal Tuesday" }
                meta name="description" content="It is Tuesday. It is always Tuesday. The anthem of the Eternal Tuesday table.";
                meta name="theme-color" content="#0a0016";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                meta property="og:type" content="music.song";
                meta property="og:title" content="It Is Tuesday — the Eternal Tuesday anthem";
                meta property="og:description" content="Press play. Do not resist.";
                style { (PreEscaped(TUESDAY_CSS)) }
            }
            body data-state="idle" {
                div class="disco" aria-hidden="true" {}
                main class="meme" {
                    p class="kicker" { "it is" }
                    h1 class="tuesday" { "TUESDAY" }
                    p class="sub" { "it is always Tuesday · it will forever be Tuesday" }
                    button id="play" class="anthem" type="button" aria-pressed="false" {
                        span class="anthem__icon" aria-hidden="true" { "\u{25B6}" }
                        span class="anthem__label" { "Play the anthem" }
                    }
                    p class="warn" { "volume warning: this is going to get stuck in your head" }
                    ul class="crawl" aria-hidden="true" {
                        li { "Doom rolls initiative. It is Tuesday." }
                        li { "Gloomy misses. It is Tuesday." }
                        li { "Grozz rages. It is Tuesday." }
                        li { "Hiram wildshapes into something regrettable. It is Tuesday." }
                        li { "Radek makes a pact he'll regret. It is Tuesday." }
                        li { "The DM smiles. It is, unmistakably, Tuesday." }
                    }
                    a class="back" href="/" { "\u{2190} back to the dark" }
                }
                audio id="anthem-audio" src="/audio/eternal-tuesday.mp3" loop preload="none" {}
                script { (PreEscaped(TUESDAY_JS)) }
            }
        }
    }
}

/// The Grand Slime: Shellthorn Hollow's snail race, run in the browser.
/// Gloom Slaad is canon; the other five are the field.
pub fn slime_page() -> Markup {
    const FIELD: [(&str, &str, &str, &str, &str); 6] = [
        ("gloom-slaad", "Gloom Slaad", "jet-black, contemplates the void", "#15121c", "#2a2238"),
        ("mildew", "Mildew", "damp, dependable", "#6f7a4a", "#b7bf7a"),
        ("sir-dampington", "Sir Dampington", "a knight's snail, allegedly", "#8c5a3c", "#d9a06b"),
        ("the-favourite", "Bramblecup's Favourite", "the magistrate's money is on this one", "#b8862b", "#ffd77a"),
        ("pace", "Pace", "named by an optimist", "#4f6b8c", "#9cc0e0"),
        ("the-other-one", "The Other One", "nobody remembers entering it", "#7a7a7a", "#c9c9c9"),
    ];
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "The Grand Slime · Shellthorn Hollow" }
                meta name="description" content="Shellthorn Hollow's beloved snail race. Pick a snail. Twenty gold says you are wrong.";
                meta name="theme-color" content="#1a1208";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                style { (PreEscaped(SLIME_CSS)) }
            }
            body {
                div class="bunting" aria-hidden="true" {}
                main {
                    p class="kicker" { "Shellthorn Hollow presents" }
                    h1 { "The Grand Slime" }
                    p class="sub" { "Six snails. One ribbon. A bold tactical decision that science may someday understand." }
                    p class="purse" { span { "Your purse" b id="purse" { "20" } " gp" } span { "Stake" b { "20" } " gp" } span { "Pays" b { "2 to 1" } } }
                    div id="course" class="course" aria-label="The racing green" {
                        @for i in 0..6 {
                            @let k = 45.5 - (i as f64) * 5.5;
                            div class="lane-ring" style={ "width:" (format!("{:.1}", k * 2.0)) "%;height:" (format!("{:.1}", k * 2.0)) "%" } {}
                        }
                        div class="finish" aria-hidden="true" {}
                        div class="infield" { p id="call" class="call" aria-live="polite" {} }
                        @for (slug, name, _blurb, body, shell) in FIELD.iter() {
                            div class={ "snail" @if *slug == "gloom-slaad" { " snail--gloom" } } data-name=(name) style={ "--c-body:" (body) ";--c-shell:" (shell) ";--c-shell2:" (shell) "cc" } aria-hidden="true" {
                                span class="snail__shell" {}
                                span class="snail__body" {}
                                span class="snail__eye" {} span class="snail__eye" {}
                            }
                        }
                    }
                    ul class="tote" aria-label="Place your bet" {
                        @for (_slug, name, blurb, _body, shell) in FIELD.iter() {
                            li {
                                button class="tote__pick" type="button" data-name=(name) aria-pressed="false" style={ "--chip:" (shell) } {
                                    span class="tote__chip" aria-hidden="true" {}
                                    span class="tote__name" { (name) small { (blurb) } }
                                }
                            }
                        }
                    }
                    div class="controls" {
                        label class="toggle" { input id="thunder" type="checkbox" checked; "Bottled Thunder for Gloom Slaad (cuttlefish colours, glittering farts)" }
                        button id="go" class="btn btn--go" type="button" disabled { "GO! GO! GO!" }
                        button id="again" class="btn" type="button" hidden { "Race again" }
                    }
                    p id="record" class="record" {}
                    p class="doors" {
                        a href="/locations/shellthorn-hollow" { "Shellthorn Hollow" }
                        a href="/characters/gloom-slaad" { "Gloom Slaad" }
                        a href="/sessions/session-ii" { "Episode II, where it happened" }
                        a href="/" { "back to the dark" }
                    }
                }
                script { (PreEscaped(SLIME_JS)) }
            }
        }
    }
}

/// The party synergy page — port of party.astro, with the skill-coverage
/// table computed from the imported sheets.
/// One card per player: what to do in the situations that come up every
/// Tuesday. Written against the level-4 sheets; the numbers at the top
/// of each card are read from the sheet at build time.
struct Card {
    slug: &'static str,
    job: &'static str,
    /// Two sentences: the whole card at a glance.
    gist: &'static str,
    turn: &'static str,
    big: &'static str,
    crowd: &'static str,
    down: &'static str,
    ambush: &'static str,
    dark: &'static str,
    empty: &'static str,
    remember: &'static [&'static str],
    dont: &'static str,
    with: &'static str,
}
const CARDS: &[Card] = &[
    Card {
        slug: "doom", job: "The wall",
        gist: "Hold the line with sword and shield, Sentinel on the doorway. Smite the big thing, Lay on Hands the fallen, and light the room for the humans.",
        turn: "Hit it with the longsword, one hand, shield on the other arm. Savage Attacker: roll the damage twice, keep the higher. Whatever you hit has disadvantage on its next attack (Sap). Stand where they have to go through you.",
        big: "Hit, then Divine Smite as a bonus action: 2d8 radiant on a 1st-level slot, 3d8 against undead or fiends. Keep one slot back for the crit. Open with Sacred Weapon (Channel Divinity): +2 to hit and twenty feet of light for ten minutes.",
        crowd: "Take a doorway. Sentinel: anything that tries to slip past you eats a free attack and stops dead. Command the leader (\"Flee\", \"Grovel\"), Wisdom save 12.",
        down: "Lay on Hands is a bonus action: five points gets them up, and the pool is twenty. Interception: your reaction cuts 1d10+2 off a hit on anyone within five feet of you.",
        ambush: "Faerie Fire once a day: everything in a twenty-foot cube is outlined, advantage for everyone, no more invisibility. Bless if the fight will run long, and only if Sparkly isn't already holding it.",
        dark: "You see in the dark. Radek and Hiram don't: Sacred Weapon's light is for them.",
        empty: "Still +6 to hit, 1d8+4, and Sap. Channel Divinity and Lay on Hands come back on a short rest and a long rest.",
        remember: &["Sentinel also fires when something next to you attacks someone else.", "Wrathful Smite: on a hit, 1d6 necrotic and the target is frightened of you (Wisdom save 12)."],
        dont: "Don't smite every hit. Don't leave the line to chase.",
        with: "Radek holds or whispers; you take the free swing or the automatic crit. Ohm beside you makes a wall two bodies wide.",
    },
    Card {
        slug: "gloomy", job: "The dark",
        gist: "Shoot from the dark: Hunter's Mark on the first target, Dreadful Strike on the first hit. Kill the one at the back, and never carry the lamp.",
        turn: "Longbow from outside the light, or the hand crossbow now that Crossbow Expert lets it fire point-blank, as often as you have attacks. Archery is +2 on top of the sheet's +6. Hunter's Mark on the first thing you shoot (bonus action, +1d6 a hit); when it dies, move the mark, don't recast it.",
        big: "Dreadful Strike on your first hit: 2d6 psychic, twice a day. Then keep shooting the same thing until it falls. Longbow Slow or crossbow Vex: a hit either slows it or gives you advantage on the next shot.",
        crowd: "Kill the one at the back first: the caster, the archer, the one giving orders. Faerie Fire once a day if they're clumped.",
        down: "You can't heal. Kill the thing standing over them, from range, and leave the picking-up to Sparkly.",
        ambush: "You are the ambush. Alert and your Wisdom go on initiative; on your first turn you move ten feet further and Dreadful Strike is waiting.",
        dark: "Umbral Sight: standing in darkness, you are invisible to anything that sees by darkvision. Nobody with a lamp stands near you.",
        empty: "Hunter's Mark is the only slot you need, and Favored Enemy casts it twice a day for free. Otherwise, shoot.",
        remember: &["Crossbow Expert: no disadvantage with something in your face, and a second hand crossbow in the other hand shoots again as a bonus action with the full +4.", "Disguise Self is always prepared.", "Thieves' tools, Stealth +6, passive Perception 16: locks, traps and watches are yours."],
        dont: "Don't stand on the line. Don't carry the light.",
        with: "Radek's Hex and your Mark go on different enemies. Doom holds them where you can shoot them.",
    },
    Card {
        slug: "hiram", job: "The shape of the ground",
        gist: "Fire Bolt from behind Doom, Sleep on the clump, Magic Missile for what must die. Misty Step to the fallen with a potion; a familiar's Help feeds Doom's crits.",
        turn: "Fire Bolt from behind Doom: +5 to hit, 1d10 fire, 120 feet. If something is in your face, True Strike with the staff hits on your Wisdom.",
        big: "Magic Missile never misses: three darts of 1d4+1. Land's Aid when the party can stand in a ten-foot circle: spend a Wild Shape, 2d6 necrotic to every enemy inside it (Constitution save 13) and 2d6 healing to one friend.",
        crowd: "Sleep on the cluster (Wisdom save 13, a five-foot ball: whoever fails is out until the end of their next turn, and asleep if they fail again). Then Fire Bolt whoever is still standing.",
        down: "Misty Step to the body (bonus action, thirty feet, always prepared), pour your potion. Medicine is yours: a 19 told the table what had killed Walter.",
        ambush: "Misty Step out of reach. Brave: advantage against being frightened. Luck: reroll any 1.",
        dark: "You can't see in it. Stay in Doom's light, or ask a drow to put Dancing Lights on the enemy, not on you.",
        empty: "Fire Bolt and Shocking Grasp forever (Shocking Grasp: the target gets no reactions, so you can walk away from it). Two Wild Shapes a short rest: a wolf is an extra body with its own hit points.",
        remember: &["Speak with Animals is prepared. The wolves had nothing to say; the next animal might.", "Find Familiar is a ritual: ten minutes, no slot. A familiar's Help gives Doom advantage and fishes for the smite crit."],
        dont: "Don't melee anything with a name. Don't stand by the lamp if you want to be quiet.",
        with: "Your familiar's Help feeds Doom's crits. Ruby's Faerie Fire and your Sleep want the same clump.",
    },
    Card {
        slug: "radek", job: "The voice from the back",
        gist: "Eldritch Blast every turn, Hex if the fight will last. Hold Person on a humanoid turns Doom's hits into crits, Cloud of Daggers holds a doorway, and only one of those at a time.",
        turn: "Eldritch Blast: +6 to hit, 1d10+4 force, 240 feet, and Spell Sniper means cover doesn't matter and neither does something standing next to you. If the fight will last three rounds, Hex first (bonus action, +1d6 a beam).",
        big: "If it's a humanoid, Hold Person (Wisdom save 14): paralysed, and every hit Doom lands within five feet is an automatic critical. Otherwise Mind Sliver first (Intelligence save 14, 1d6 psychic, and it subtracts 1d4 from its next save), then whoever's save spell comes next.",
        crowd: "Cloud of Daggers on the doorway or wherever Doom is pinning them: 4d4 slashing a turn, no attack roll, no save. Blast whoever climbs out.",
        down: "Healer feat: a use of the healer's kit as your action, and they roll a Hit Die plus two. Your healing dice reroll their 1s.",
        ambush: "Hellish Rebuke when something hits you: reaction, 3d10 fire. Armor of Agathys at the top of a dangerous day: ten temporary hit points and ten cold damage to anything that hits you in melee.",
        dark: "You can't see in it, and Eldritch Blast needs a target you can see. Stand in Doom's Sacred Weapon light; ask Sparkly to share Eyes of Night at dawn.",
        empty: "Eldritch Blast and Mind Sliver never run out. Magical Cunning gives a pact slot back once a day after a minute's rest; a short rest gives back both.",
        remember: &["Awakened Mind: speak into anyone's head within thirty feet, silently.", "Mage Armor at dawn: AC 14 for the day. Dissonant Whispers makes the target run, and Doom gets a free swing as it goes."],
        dont: "Don't burn both slots in round one. Hex, Hold Person and Cloud of Daggers all take concentration: one at a time.",
        with: "Doom turns your Hold Person into crits. Sparkly's Sanctuary ends the fear your saves fail against.",
    },
    Card {
        slug: "rhylfryn", job: "The twilight",
        gist: "Twilight Sanctuary on round one of any real fight, then Guiding Bolt to set up Doom. Healing Word from sixty feet; Eyes of Night shared at dawn.",
        turn: "Sacred Flame (Dexterity save 14, 1d8 radiant, no attack roll), or Guiding Bolt (+6, 4d6 radiant) when Doom or Gloomy is about to hit the same thing: the next attack on it has advantage. Bonus action, Telekinetic: shove anything five feet (Strength save 14), a friend out of reach or a foe into Radek's daggers.",
        big: "Twilight Sanctuary on turn one of any fight that will last (Channel Divinity, one minute, no concentration): everyone within thirty feet gets 1d6+4 temporary hit points at the end of each of their turns, or shakes off charmed and frightened instead. It is the party's best defence. Then Guiding Bolt to set up Doom's smite.",
        crowd: "Sanctuary first; Command the one giving orders. Moonbeam, your domain spell, for a corridor.",
        down: "Healing Word (bonus action, sixty feet) gets them up, and the Sanctuary tops them up next turn. Spare the Dying stabilises for nothing if a slot is precious.",
        ambush: "Vigilant Blessing before the door opens: one person gets advantage on initiative, usually Doom. Shield (reaction, +5 AC) when something swings at you.",
        dark: "Eyes of Night: you see three hundred feet in the dark. Share it with Radek and Hiram at the start of the day; it lasts an hour and is free once a day.",
        empty: "Sacred Flame never runs out. Channel Divinity comes back on a short rest. Light is a cantrip.",
        remember: &["Sanctuary takes no concentration, so Bless can run alongside it.", "Guidance on every skill check that matters, before the roll."],
        dont: "Don't walk into the front line: AC 16 and 24 hit points. Don't spend both Channel Divinities before the big room.",
        with: "Everyone, through the Sanctuary. Doom and Gloomy take the advantage your Guiding Bolt leaves behind.",
    },
    Card {
        slug: "ruby", job: "The workshop",
        gist: "Ohm first, every turn, as the bonus action: it is the other half of the wall. Faerie Fire on the clump, crossbow from behind Ohm, and keep building.",
        turn: "Ohm first, as your bonus action: it attacks (+6, 1d8+2 force) or moves to where you need a wall. Then the crossbow (+6 with your Intelligence, 1d8+4) or throw the hammer; it comes back.",
        big: "Ohm in its face, you behind Ohm. Deflect Attack: Ohm's reaction gives disadvantage to any attack against a creature within five feet of it, so park Ohm next to Doom and the big thing swings badly at both of them.",
        crowd: "Faerie Fire on the clump (twenty-foot cube, Dexterity save 14): advantage for everyone and nothing can hide. Ohm in the doorway as a bollard.",
        down: "Ohm can drag them; you can reach them behind it. Your action pours a potion. Ohm's own repairs (three a day, 2d8+2) are for Ohm.",
        ambush: "Ohm cannot be surprised: if the rest of the party is, Ohm still acts. At the table, the flash you built on a 17 blinded the Decay for a turn. Keep building.",
        dark: "You and Ohm both see sixty feet in it.",
        empty: "The crossbow and the hammer never run out, and Ohm's attacks are free. Mending fixes anything that isn't a person.",
        remember: &["Two infusions a long rest: the returning hammer is one; the other can go on a friend's weapon, as it did on Gloomy's crossbow.", "If Ohm falls, a long rest brings it back. If you don't command it, it Dodges."],
        dont: "Don't forget the bonus action; an uncommanded Ohm just stands there. Don't send Ohm somewhere you can't see it.",
        with: "Doom and Ohm are the line. Gloomy shoots over it with your infusion on his bow.",
    },
];

fn card_for(slug: &str) -> Option<&'static Card> { CARDS.iter().find(|c| c.slug == slug) }

/// One player's card: a disclosure whose summary is the sheet's numbers
/// and the gist, and whose body is every row.
fn tactics_card(e: &Entry<Character>, card: &Card) -> Markup {
    let c = &e.meta;
    let ac = c.combat.as_ref().and_then(|x| x.ac);
    let hp = c.combat.as_ref().and_then(|x| x.max_hp);
    let dc = c.spellcasting.as_ref().and_then(|x| x.spell_save_dc);
    let atk = c.attacks.iter().filter(|a| a.name != "Spell attack").max_by_key(|a| a.bonus).map(|a| (a.name.clone(), a.bonus, a.damage.clone()));
    let init = c.combat.as_ref().and_then(|x| x.initiative);
    let slots: Option<String> = c.spellcasting.as_ref().and_then(|sc| {
        if let Some(p) = &sc.pact_slots { return Some(format!("{}\u{d7}L{}", p.total, p.level)); }
        let v: Vec<String> = sc.spell_slots.iter().map(|x| x.total.to_string()).collect();
        (!v.is_empty()).then(|| v.join("/"))
    });
    html! {
        details class="tcard" id=(e.slug) {
            summary class="tcard__sum" {
                header class="tcard__head" {
                    div {
                        span class="tcard__name" { (c.name) }
                        span class="tcard__job" { (card.job) }
                    }
                    ul class="tcard__stats" {
                        @if let Some(ac) = ac { li { span { "AC" } (ac) } }
                        @if let Some(hp) = hp { li { span { "HP" } (hp) } }
                        @if let Some(i) = init { li { span { "Init" } @if i >= 0 { "+" } (i) } }
                        @if let Some(dc) = dc { li { span { "DC" } (dc) } }
                        @if let Some(sl) = &slots { li { span { "Slots" } (sl) } }
                        @if let Some((name, bonus, dmg)) = &atk { li class="tcard__stat--wide" { span { (name) } "+" (bonus) " \u{b7} " (dmg) } }
                    }
                }
                p class="tcard__gist" { (card.gist) span class="tcard__more" { "the card \u{25BE}" } }
            }
            dl class="tcard__rows" {
                dt { "Every turn" } dd { (card.turn) }
                dt { "Something big" } dd { (card.big) }
                dt { "A crowd" } dd { (card.crowd) }
                dt { "Someone's down" } dd { (card.down) }
                dt { "Ambushed" } dd { (card.ambush) }
                dt { "In the dark" } dd { (card.dark) }
                dt { "Out of slots" } dd { (card.empty) }
                dt { "Remember" } dd { ul class="tcard__list" { @for r in card.remember { li { (r) } } } }
                dt class="tcard__dont" { "Don't" } dd class="tcard__dont" { (card.dont) }
                dt { "Works with" } dd { (card.with) }
            }
            p class="tcard__foot" { a href={ "/characters/" (e.slug) } { "the sheet \u{2192}" } }
        }
    }
}

pub fn party_page(pcs: &[&Entry<Character>]) -> Markup {
    // The party is who still walks: a departed PC keeps his page and his
    // place in the chronicle, but leaves the table.
    let walking: Vec<&Entry<Character>> = pcs.iter().filter(|e| e.meta.status == Status::Active).copied().collect();
    let pcs: &[&Entry<Character>] = &walking;


    // Skill coverage from the imported sheets.
    let mut skill_map: HashMap<&str, Vec<(&str, &str, Option<i32>, bool)>> = HashMap::new();
    for e in pcs {
        let first = e.meta.name.split(' ').next().unwrap_or(&e.meta.name);
        for s in &e.meta.skills {
            skill_map.entry(s.name.as_str()).or_default().push((first, e.slug.as_str(), s.bonus, s.expertise));
        }
    }
    let mut skill_rows: Vec<(&str, Vec<(&str, &str, Option<i32>, bool)>)> = skill_map.into_iter().collect();
    skill_rows.sort_by(|a, b| a.0.cmp(b.0));
    for (_, who) in skill_rows.iter_mut() {
        who.sort_by(|a, b| b.2.unwrap_or(0).cmp(&a.2.unwrap_or(0)));
    }
    const ALL_SKILLS: [&str; 18] = [
        "Acrobatics", "Animal Handling", "Arcana", "Athletics", "Deception", "History",
        "Insight", "Intimidation", "Investigation", "Medicine", "Nature", "Perception",
        "Performance", "Persuasion", "Religion", "Sleight of Hand", "Stealth", "Survival",
    ];
    let covered: Vec<&str> = skill_rows.iter().map(|(s, _)| *s).collect();
    let uncovered: Vec<&str> = ALL_SKILLS.iter().filter(|s| !covered.contains(s)).copied().collect();

    let body = html! {
        div class="page page--narrow academy" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("The Academy", None)]))
            div class="tartan" aria-hidden="true" {}
            header class="phead academy__head" {
                img class="academy__crest" src="/img/academy-crest.webp" alt="The crest of the Eaglesnout Academy: an eagle's head over crossed training swords" width="1024" height="1024";
                div {
                    p class="academy__eyebrow" { "The Eaglesnout Academy \u{b7} correspondence course" }
                    h1 class="ptitle" { "Training Notes for the Afterdark Company" }
                    p class="academy__motto" { "Strength to serve. Heart to protect." }
                    p class="psub" { "An instructor's notes on how the six of you fight, then a card for each of you. The numbers are read from your sheet; the advice is for the fights this campaign keeps having. The Academy also writes letters: " code { "/academy" } " in Discord." }
                }
            }

            section class="section together" {
                h2 class="section__title" { "Tactical Awareness" span class="section__sub" { "how the company fights" } }
                ol class="rules" {
                    li { strong { "The line." } " Doom and Ohm in front. Gloomy ahead of the light, alone. Radek and Hiram in the lamplight. Sparkly and Ruby behind it." }
                    li { strong { "Round one." } " Sparkly's Sanctuary. Doom's Sacred Weapon. Radek's Hex and Gloomy's Mark on two different enemies. Only one Bless, and whoever casts it holds it." }
                    li { strong { "Who to kill." } " The caster or the one giving orders first, from range. Then whatever Doom is holding. Nobody chases." }
                    li { strong { "Someone's down." } " Sparkly's Healing Word from sixty feet, then Doom's Lay on Hands if he's adjacent, then Hiram's potion. Nobody else goes down to reach them." }
                    li { strong { "One concentration each." } " Bless: Doom or Sparkly, not both. Radek: Hex, or Hold Person, or Cloud of Daggers. Gloomy: Hunter's Mark. Hiram's circle spells need none." }
                    li { strong { "The dark." } " Radek and Hiram can't see in it. Sacred Weapon's light, Dancing Lights on the enemy's side of the room, and Sparkly shares Eyes of Night at dawn." }
                    li { strong { "Before a save spell, a Mind Sliver." } " It takes 1d4 off the target's next save. Hold Person, Command and Sleep all land easier for it." }
                    li { strong { "Leaving." } " Hiram Misty Steps. Ohm covers the door. Gloomy was never there." }
                }
            }

            section class="section tcards" {
                h2 class="section__title" { "Your Instructor's Notes" span class="section__sub" { "one card each" } }
                p class="lede" { "The line under the name is the whole card. Open it for every turn, something big, a crowd, someone's down, ambushed, in the dark, out of slots." }
                @for e in pcs {
                    @if let Some(card) = card_for(&e.slug) { (tactics_card(e, card)) }
                }
            }

            section class="section" {
                h2 class="section__title" { "Drills" span class="section__sub" { "by situation" } }
                p class="lede" { "The same cards, cut the other way: open the moment and read everyone's answer at once." }
                @let moments: [(&str, fn(&Card) -> &'static str); 7] = [
                    ("Every turn", |c| c.turn), ("Something big", |c| c.big), ("A crowd", |c| c.crowd),
                    ("Someone's down", |c| c.down), ("Ambushed", |c| c.ambush), ("In the dark", |c| c.dark), ("Out of slots", |c| c.empty),
                ];
                div class="moments" {
                    @for (title, pick) in moments.iter() {
                        details class="moment" id={ "when-" (title.to_lowercase().replace(|ch: char| !ch.is_ascii_alphanumeric(), "-")) } {
                            summary class="moment__title" { (title) }
                            dl class="moment__rows" {
                                @for e in pcs {
                                    @if let Some(card) = card_for(&e.slug) {
                                        dt { a href={ "#" (e.slug) } { (e.meta.name.split(' ').next().unwrap_or(&e.meta.name)) } }
                                        dd { (pick(card)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            @if !skill_rows.is_empty() {
                section class="section" {
                    h2 class="section__title" { "The Roster" span class="section__sub" { "who rolls what" } }
                    ul class="skills-grid" {
                        @for (skill, who) in &skill_rows {
                            li class="skillrow" {
                                span class="skillrow__name" { (skill) }
                                span class="skillrow__who" {
                                    @for (i, (name, slug, bonus, expertise)) in who.iter().enumerate() {
                                        @if i > 0 { span class="skillrow__sep" { " \u{b7} " } }
                                        a class="skillrow__link" href={ "/characters/" (slug) } {
                                            (name)
                                            @if let Some(b) = bonus { " +" (b) }
                                            @if *expertise { "\u{2605}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @if !uncovered.is_empty() {
                        p class="lede" { "\u{2605} expertise. Nobody proficient: " (uncovered.join(", ")) ". Sparkly's Guidance adds 1d4 to any of them." }
                    }
                }
            }

            section class="section" {
                h2 class="section__title" { "Combat Fundamentals" span class="section__sub" { "the game itself" } }
                p class="lede" { "Fifth edition habits that pay off every week, whoever is at the table." }
                ol class="rules" {
                    li { strong { "Short rest after every real fight." } " One hour, in a safe room. It gives back Radek's pact slots, a Channel Divinity each for Doom and Sparkly, Hiram's Wild Shapes, and anyone's Hit Dice. Two in a day is normal." }
                    li { strong { "Spend Hit Dice." } " They are healing you already own. On a short rest, roll as many as it takes to get back to comfortable; the long rest gives half of them back." }
                    li { strong { "Rituals cost nothing." } " Find Familiar, Detect Magic, Speak with Animals: ten extra minutes and no slot. Cast them in the quiet, before the door, not during." }
                    li { strong { "Potions are a bonus action." } " Drinking your own is a bonus action under the current rules; pouring one into someone else is an action. Carry yours where you can reach it." }
                    li { strong { "Down is not dead, but damage is." } " A hit on someone at zero is a failed death save, two if it is a critical. Kill or move the thing standing over them before you heal them, or heal from range and let them crawl." }
                    li { strong { "Protect concentration." } " Any damage to a concentrating caster forces a Constitution save at DC 10 or half the damage, whichever is higher. Bodies between the enemy and Radek, Sparkly and Gloomy keep their spells up." }
                    li { strong { "Cover is real." } " Half cover is +2 to AC and Dexterity saves; three-quarters is +5. Fight from doorways and corners. Radek's Spell Sniper ignores it; nobody else does." }
                    li { strong { "Prone, shove and grapple." } " A shove is an unarmed strike now: five feet or prone, Strength save. Prone gives melee attackers advantage and ranged attackers disadvantage, so knock down what Doom is fighting, not what Gloomy is shooting." }
                    li { strong { "Darkvision is not daylight." } " It shows dim light as if bright and darkness as if dim, and dim light means disadvantage on Perception. The elves still miss things in the dark. A lit lamp on a pole, or Light on a thrown stone, is worth the stealth it costs." }
                    li { strong { "Surprise is an initiative penalty." } " Nobody loses a turn any more; the surprised side rolls initiative at disadvantage. Gloomy's Alert means he never does. Scout with the familiar, report through Awakened Mind, and make the other side roll badly." }
                    li { strong { "Ready and Dodge." } " When there is nothing to hit, ready an attack for when it rounds the corner, or Dodge so every attack against you has disadvantage. Standing still doing nothing is the only wrong answer." }
                    li { strong { "Help is an action anyone has." } " The Help action gives an ally advantage on their next attack against a creature within five feet of you, or on their next skill check. A familiar or Ohm giving Help every turn is free advantage for the smite." }
                    li { strong { "Identify by resting." } " Focus on an unknown magic item through a short rest and you learn what it does. Detect Magic tells you which items are worth the rest." }
                    li { strong { "Heroic Inspiration is for spending." } " It rerolls any d20 after you see the result. Use it on the death save, the concentration save, or the Hold Person that would end the fight; never end a session holding it." }
                }
            }

            script { (PreEscaped(PARTY_JS)) }

            footer class="pfoot" {
                a class="back" href="/reference" { "\u{2190} reference" }
                a class="back" href="/music" { "music \u{2192}" }
            }
            p class="academy__visitor" { "Something the size of a large raccoon watches from the tree line while you train. It never comes closer. It seems to approve." }
            p class="academy__founder" { "The Academy stands on a rebuilt farm far from here, founded by a champion who retired to train guardians. Its notes reach this table by a road nobody has mapped." }
            div class="tartan" aria-hidden="true" {
            }
        }
    };
    base(
        "The Academy · The Afterdark",
        "A tactics card for each member of the party, for the fights this campaign keeps having.",
        body,
    )
}

/// The Bestiary index — searchable by name, filterable by CR and type.
pub fn monsters_index(monsters: &[Entry<Monster>]) -> Markup {
    let mut types: Vec<&str> = monsters.iter().map(|e| e.meta.creature_type.as_str()).collect();
    types.sort();
    types.dedup();
    let mut crs: Vec<&str> = monsters.iter().map(|e| e.meta.cr.as_str()).collect();
    crs.sort_by_key(|c| match *c { "1/8" => 0.125_f32.to_bits(), "1/4" => 0.25_f32.to_bits(), "1/2" => 0.5_f32.to_bits(), other => other.parse::<f32>().unwrap_or(99.0).to_bits() });
    crs.dedup();
    let body = html! {
        div class="page" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Bestiary", None)]))
            header class="phead phead--tight" {
                h1 class="ptitle" { "The Bestiary" }
                p class="psub" { (monsters.len()) " creatures · D&D 5e SRD 5.1 · the flumph is not among them, and never will be" }
            }
            div class="controls" {
                input id="q" class="search" type="search" placeholder="Search creatures…" autocomplete="off" aria-label="Search creatures";
                select id="cr" class="filter" data-filter="cr" aria-label="Filter by challenge rating" {
                    option value="" { "All CRs" }
                    @for c in &crs { option value=(c) { "CR " (c) } }
                }
                select id="ctype" class="filter" data-filter="ctype" aria-label="Filter by type" {
                    option value="" { "All types" }
                    @for t in &types { option value=(t) { (t) } }
                }
            }
            p id="count" class="count" data-noun="creatures" { (monsters.len()) " creatures" }
            ul class="list" id="list" {
                @for e in monsters {
                    @let m = &e.meta;
                    li class="row" data-name=(m.name.to_lowercase()) data-cr=(m.cr) data-ctype=(m.creature_type) {
                        a class="row__link" href={ "/monsters/" (e.slug) } {
                            span class="row__name" { (m.name) }
                            span class="row__meta" {
                                span class="rtag rtag--lvl" { "CR " (m.cr) }
                                span class="rtag" { (m.creature_type) }
                                span class="rtag" { (m.size) }
                            }
                        }
                    }
                }
            }
            p id="empty" class="empty" hidden { "Nothing matches. The dark keeps its secrets." }
        }
        script { (PreEscaped(LISTFILTER_JS)) }
    };
    base("Bestiary · The Afterdark", &format!("Browse {} D&D 5e SRD creatures.", monsters.len()), body)
}

/// A monster stat-block page.
pub fn monster_page(entry: &Entry<Monster>) -> Markup {
    let m = &entry.meta;
    let type_line = format!(
        "{} {}{}, {}",
        m.size,
        m.creature_type,
        m.subtype.as_ref().map(|s| format!(" ({s})")).unwrap_or_default(),
        m.alignment
    );
    let lines: Vec<(&str, String)> = [
        ("Saving Throws", m.saving_throws.join(", ")),
        ("Skills", m.skills.join(", ")),
        ("Vulnerabilities", m.vulnerabilities.join(", ")),
        ("Resistances", m.resistances.join(", ")),
        ("Immunities", m.immunities.join(", ")),
        ("Condition Immunities", m.condition_immunities.join(", ")),
        ("Senses", m.senses.clone().unwrap_or_default()),
        ("Languages", m.languages.clone().unwrap_or_default()),
    ]
    .into_iter()
    .filter(|(_, v)| !v.is_empty())
    .collect();

    let body = html! {
        article class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Bestiary", Some("/monsters")), (&m.name, None)]))
            header class="shead" {
                h1 class="ptitle" { (m.name) }
                p class="ssub" { (type_line) }
            }
            div class="vitals" {
                @if let Some(ac) = m.ac {
                    div class="vital" { span class="vital__k" { "AC" } span class="vital__v" { (ac) @if let Some(n) = &m.ac_note { " (" (n) ")" } } }
                }
                div class="vital" { span class="vital__k" { "HP" } span class="vital__v" { (m.hp) @if let Some(hd) = &m.hit_dice { " (" (hd) ")" } } }
                @if let Some(s) = &m.speed { div class="vital" { span class="vital__k" { "Speed" } span class="vital__v" { (s) } } }
                div class="vital" { span class="vital__k" { "CR" } span class="vital__v" { (m.cr) } }
                div class="vital" { span class="vital__k" { "XP" } span class="vital__v" { (m.xp) } }
            }
            div class="abilities" {
                @let sc = &m.ability_scores;
                @for (label, v) in [("STR", sc.str), ("DEX", sc.dex), ("CON", sc.con), ("INT", sc.int), ("WIS", sc.wis), ("CHA", sc.cha)] {
                    div class="ability" {
                        span class="ability__label" { (label) }
                        span class="ability__score" {
                            @if let Some(v) = v { (v) " (" (fmt_mod(modifier(v))) ")" } @else { "—" }
                        }
                    }
                }
            }
            @for (k, v) in &lines {
                p class="sheet-line" { span class="sheet-line__k" { (k) } (v) }
            }
            div class="prose prose--statblock" { (PreEscaped(&entry.body_html)) }
            footer class="pfoot" {
                a class="back" href="/monsters" { "\u{2190} back to the bestiary" }
                span class="src" { (m.source) }
            }
        }
    };
    base(
        &format!("{} · Bestiary · The Afterdark", m.name),
        &format!("{} — CR {} {}.", m.name, m.cr, m.creature_type),
        body,
    )
}

/// The magic-item vault index — searchable, filterable by rarity + category.
pub fn magic_items_index(items: &[Entry<MagicItem>]) -> Markup {
    let mut rarities: Vec<&str> = items.iter().map(|e| e.meta.rarity.as_str()).collect();
    rarities.sort();
    rarities.dedup();
    let mut cats: Vec<&str> = items.iter().map(|e| e.meta.category.as_str()).collect();
    cats.sort();
    cats.dedup();
    let body = html! {
        div class="page" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Vault", None)]))
            header class="phead phead--tight" {
                h1 class="ptitle" { "The Vault" }
                p class="psub" { (items.len()) " magic items · D&D 5e SRD 5.2.1" }
            }
            div class="controls" {
                input id="q" class="search" type="search" placeholder="Search items…" autocomplete="off" aria-label="Search items";
                select id="rarity" class="filter" data-filter="rarity" aria-label="Filter by rarity" {
                    option value="" { "All rarities" }
                    @for r in &rarities { option value=(r) { (r) } }
                }
                select id="cat" class="filter" data-filter="cat" aria-label="Filter by category" {
                    option value="" { "All categories" }
                    @for c in &cats { option value=(c) { (c) } }
                }
            }
            p id="count" class="count" data-noun="items" { (items.len()) " items" }
            ul class="list" id="list" {
                @for e in items {
                    @let it = &e.meta;
                    li class="row" data-name=(it.name.to_lowercase()) data-rarity=(it.rarity) data-cat=(it.category) {
                        a class="row__link" href={ "/magic-items/" (e.slug) } {
                            span class="row__name" { (it.name) }
                            span class="row__meta" {
                                span class="rtag rtag--lvl" { (it.rarity) }
                                span class="rtag" { (it.category) }
                                @if it.attunement { span class="rtag rtag--c" { "A" } }
                            }
                        }
                    }
                }
            }
            p id="empty" class="empty" hidden { "No items match." }
        }
        script { (PreEscaped(LISTFILTER_JS)) }
    };
    base("The Vault · The Afterdark", &format!("Browse {} D&D 5e SRD magic items.", items.len()), body)
}

/// A magic-item page.
pub fn magic_item_page(entry: &Entry<MagicItem>) -> Markup {
    let it = &entry.meta;
    let body = html! {
        article class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("Vault", Some("/magic-items")), (&it.name, None)]))
            header class="shead" {
                h1 class="ptitle" { (it.name) }
                p class="ssub" { (it.category) " · " (it.rarity) @if it.attunement { " · requires attunement" } }
            }
            div class="prose" { (PreEscaped(&entry.body_html)) }
            footer class="pfoot" {
                a class="back" href="/magic-items" { "\u{2190} back to the vault" }
                span class="src" { (it.source) }
            }
        }
    };
    base(
        &format!("{} · The Vault · The Afterdark", it.name),
        &format!("{} — {} {}.", it.name, it.rarity, it.category),
        body,
    )
}

/// The login page — direct passkey + password on our own page (auth.js),
/// with the hosted flow as fallback.
pub fn login_page() -> Markup {
    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Sign in", None)]))
            header class="phead" {
                h1 class="ptitle" { "Enter the Afterdark" }
                p class="psub" { "Passkeys preferred; the dark dislikes passwords." }
            }
            section class="section" {
                p id="err" class="auth-err" hidden {}
                p { button id="passkey-btn" class="btn-link btn-link--big" type="button" { "Sign in with a passkey \u{1F511}" } }
                form id="pw-form" class="auth-form" {
                    label class="auth-label" for="email" { "Email" }
                    input id="email" class="search" type="email" name="username" autocomplete="username webauthn" required;
                    label class="auth-label" for="password" { "Password" }
                    input id="password" class="search" type="password" name="password" autocomplete="current-password";
                    button class="btn-link" type="submit" { "Sign in" }
                }
                p class="note" {
                    "First time? Use the temporary password from your invitation — you'll set a real one, then "
                    a href="/settings/passkeys" { "enroll a passkey" } "."
                }
                p class="note" { a href="/auth/login" { "Or use the hosted sign-in \u{2192}" } }
            }
            footer class="pfoot" { a class="back" href="/" { "\u{2190} back to the dark" } }
        }
        script type="module" { (PreEscaped(LOGIN_JS)) }
    };
    base("Sign in · The Afterdark", "Sign in to the Afterdark table.", body)
}

/// Passkey management — list, enroll, remove (session required).
pub fn passkeys_page() -> Markup {
    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("The Table", Some("/table")), ("Passkeys", None)]))
            header class="phead" {
                h1 class="ptitle" { "Passkeys" }
                p class="psub" { "One touch to enter the dark. Enroll one per device." }
            }
            section class="section" {
                p id="pk-status" class="note" { "Checking your session\u{2026}" }
                ul id="pk-list" class="plist" {}
                p { button id="pk-add" class="btn-link" type="button" { "Enroll this device \u{1F511}" } }
            }
            footer class="pfoot" { a class="back" href="/table" { "\u{2190} the table" } }
        }
        script type="module" { (PreEscaped(PASSKEYS_JS)) }
    };
    base("Passkeys · The Afterdark", "Manage your Afterdark passkeys.", body)
}

/// The Flumph's Dream Journal — HIDDEN gallery of every /conjure image
/// (unlisted, noindex; the hidden-door tradition). Renders the S3 manifest
/// client-side so dreams appear without a site rebuild.
pub fn dreams_page() -> Markup {
    let body = html! {
        div class="page" {
            header class="phead" {
                h1 class="ptitle" { "The Dream Journal" }
                p class="psub" { "Everything the flumph has dreamt. It does not explain them. It simply keeps them." }
            }
            div id="dreams" class="dreams" { p class="note" { "Leafing through\u{2026}" } }
            footer class="pfoot" { a class="back" href="/flumph" { "\u{2190} the dreamer" } }
        }
        (ambience("motes"))
        script { (PreEscaped(DREAMS_JS)) }
    };
    base_hidden("Dream Journal \u{00b7} The Afterdark", "The flumph's dream journal.", body)
}

/// The Table Screen — a TV or spare laptop at the physical table. Read-only,
/// huge type, polls the live table. Log in once on the device (any member).
pub fn screen_page() -> Markup {
    let body = html! {
        div class="tscreen" {
            header id="darkness" class="tscreen__dark" data-mood="dark" {
                h1 id="dark-word" class="tscreen__word" { "DARKNESS" }
                p id="dark-detail" class="tscreen__detail" { "\u{2026}" }
            }
            main id="party" class="tscreen__party" {}
            footer class="tscreen__foot" {
                div id="treasury" class="tscreen__treasury" { "\u{1fa99} \u{2026}" }
                div id="ticker" class="tscreen__ticker" {}
            }
        }
        (ambience("embers"))
        script type="module" { (PreEscaped(SCREEN_JS)) }
    };
    base("Table Screen \u{00b7} The Afterdark", "The live war-room display for the table.", body)
}

/// The DM board — every character, live, act on anyone (gm-gated client-side;
/// the API enforces gm server-side).
pub fn dm_page() -> Markup {
    let body = html! {
        div class="page" {
            (crumb(&[("The Afterdark", Some("/")), ("The Table", Some("/table")), ("DM Board", None)]))
            header class="phead" {
                h1 class="ptitle" { "The DM Board" }
                p class="psub" {
                    "The whole party, live. Deal damage, set conditions, call rests — it lands on their sheet."
                    " " span id="sync" class="sync" { "○ connecting…" }
                }
            }
            div id="grid" class="dmgrid" { p class="note" { "Gathering the party…" } }
            footer class="pfoot" { a class="back" href="/table" { "\u{2190} the table" } }
        }
        script type="module" { (PreEscaped(DM_JS)) }
    };
    base("DM Board · The Afterdark", "The live party status board for the DM.", body)
}

/// The Table — session-aware landing (who you are, your character, sign out).
pub fn table_page(indexed: usize) -> Markup {
    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("The Table", None)]))
            header class="phead" {
                h1 class="ptitle" { "The Table" }
                p class="psub" { "Where the party gathers between descents." }
            }
            section class="section" {
                div id="who" { p class="who__line" { "Checking the guest list\u{2026}" } }
                p id="actions" {}
            }
            section class="section" {
                h2 class="section__title" { "Tools" }
                ul class="plist" {
                    li { a class="plist__link" href="/sheet/" { span class="plist__name" { "Interactive Sheet" } span class="plist__meta" { "Radek, live" } } }
                    li { a class="plist__link" href="/darkness/" { span class="plist__name" { "The Darkness Clock" } span class="plist__meta" { "light is a resource" } } }
                    li { a class="plist__link" href="/party" { span class="plist__name" { "The Academy" } span class="plist__meta" { "training notes & a card each" } } }
                    li { a class="plist__link" href="/sheets" { span class="plist__name" { "Model Sheets" } span class="plist__meta" { "the faces the comics are drawn from" } } }
                    li { a class="plist__link" href="/search" { span class="plist__name" { "Search" } span class="plist__meta" { (indexed) " pages" } } }
                    li { a class="plist__link" href="/sessions" { span class="plist__name" { "The Chronicle" } span class="plist__meta" { "the tale so far" } } }
                    li { a class="plist__link" href="/dm" { span class="plist__name" { "DM Board" } span class="plist__meta" { "live party status" } } }
                    li { a class="plist__link" href="/settings/passkeys" { span class="plist__name" { "Passkeys" } span class="plist__meta" { "one-touch sign-in" } } }
                }
            }
            footer class="pfoot" { a class="back" href="/" { "\u{2190} back to the dark" } }
        }
        script { (PreEscaped(TABLE_JS)) }
    };
    base("The Table · The Afterdark", "The Afterdark table — sign in, your character, the tools.", body)
}

/// One row of the site-wide search index, emitted as /search-index.json.
#[derive(serde::Serialize)]
pub struct SearchEntry {
    pub title: String,
    pub path: String,
    pub kind: &'static str,
    pub text: String,
}

/// The site-wide search page — filters the build-time index client-side.
pub fn search_page(indexed: usize) -> Markup {
    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Search", None)]))
            header class="phead phead--tight" {
                h1 class="ptitle" { "Search" }
                p class="psub" { "Everything in the codex, the library, the bestiary, and the vault." }
            }
            div class="controls" {
                input id="q" class="search" type="search" placeholder="Search the dark…" autocomplete="off" aria-label="Search the site";
            }
            p id="count" class="count" { (indexed) " pages indexed — type to search" }
            ul class="list" id="results" {}
            footer class="pfoot" {
                a class="back" href="/reference" { "\u{2190} reference" }
            }
        }
        script { (PreEscaped(SEARCH_JS)) }
    };
    base("Search · The Afterdark", "Search everything in the Afterdark.", body)
}

/// Minimal dark 404 — port of 404.astro. Served by CloudFront as /404.html.
pub fn not_found_page() -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "Lost in the dark · The Afterdark" }
                meta name="robots" content="noindex";
                meta name="theme-color" content="#07070c";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                style { (PreEscaped(r#"
html, body { margin: 0; padding: 0; }
body { min-height: 100vh; display: grid; place-items: center; background: radial-gradient(120% 90% at 50% 20%, #0c0b16 0%, #07070c 60%); color: #ded8cb; font-family: 'Iowan Old Style', 'Palatino Linotype', 'Book Antiqua', Palatino, Georgia, serif; text-align: center; }
.lost { padding: 2rem; }
.lost__code { margin: 0; font-family: 'Didot', 'Bodoni 72', 'Playfair Display', Georgia, serif; font-size: clamp(3.5rem, 14vw, 7rem); letter-spacing: 0.1em; color: #a9c4d9; opacity: 0.6; }
.lost__title { margin: 0.5rem 0 1rem; font-family: 'Didot', 'Bodoni 72', 'Playfair Display', Georgia, serif; font-weight: 400; font-size: clamp(1.6rem, 5vw, 2.4rem); }
.lost__text { margin: 0 0 2rem; color: #8b869a; font-style: italic; }
.lost__link { color: #a9c4d9; text-decoration: none; letter-spacing: 0.08em; border-bottom: 1px solid rgba(169, 196, 217, 0.3); padding-bottom: 0.15rem; transition: border-color 0.3s ease; }
.lost__link:hover { border-color: #a9c4d9; }
"#)) }
            }
            body {
                main class="lost" {
                    p class="lost__code" { "404" }
                    h1 class="lost__title" { "Lost in the dark" }
                    p class="lost__text" { "There is nothing here. Not yet, anyway." }
                    a class="lost__link" href="/" { "Return to the light \u{2192}" }
                }
            }
        }
    }
}

/// The flumph meme page — self-contained, own aesthetic (port of flumph.astro).
pub fn flumph_page() -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "The Flumph · Feywild Crossing Capture Contract, LLC" }
                meta name="description" content="Lawful Good. Psychic. Deeply ugly. Possibly your only friend down there. Capture Contract available — 500 gp, 250 up front.";
                meta name="theme-color" content="#05100c";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                style { (PreEscaped(FLUMPH_CSS)) }
            }
            body data-mood="calm" {
                div class="green" aria-hidden="true" {}
                main class="scene" {
                    p class="kicker" { "Feywild\u{a0}Crossing Capture\u{a0}Contract, LLC presents" }
                    h1 class="wordmark" { "THE FLUMPH" }
                    p class="tagline" { "Lawful Good · Psychic · Deeply Ugly · Possibly Your Only Friend Down\u{a0}There" }
                    button id="flumph" class="flumph" type="button" aria-label="Commune with the flumph" {
                        span class="flumph__aura" aria-hidden="true" {}
                        span class="flumph__dome" aria-hidden="true" {
                            span class="eye e1" {} span class="eye e2" {} span class="eye e3" {}
                        }
                        span class="flumph__tendrils" aria-hidden="true" { i {} i {} i {} i {} i {} i {} i {} }
                    }
                    p id="thought" class="thought" aria-live="polite" { "\u{2026}it is telepathic. Give it a poke." }
                    div class="contract" {
                        p class="contract__head" { "CAPTURE CONTRACT" }
                        dl class="contract__rows" {
                            div { dt { "Subject" } dd { "One (1) Flumph, live & ungrappled" } }
                            div { dt { "Fee" } dd { "500 gp " span class="muted" { "(250 gp up front)" } } }
                            div { dt { "Broker" } dd { "Feywild Crossing Capture Contract, LLC" } }
                            div { dt { "Terms" } dd { "Do not eat it. Do not trust anything. Look beyond the surface." } }
                        }
                        button id="detect" class="detect" type="button" { "Detect evil" }
                        p class="fineprint" { "The ugly thing may save you. Results not guaranteed. LLC not liable for psychic residue." }
                    }
                    nav class="exits" {
                        a class="back" href="/" { "\u{2190} back to the dark" }
                        a class="back" href="/characters/flumph" { "the flumph's dossier \u{2192}" }
                    }
                }
                script { (PreEscaped(FLUMPH_JS)) }
            }
        }
    }
}


/// The chronicle index — the tale so far, newest first.
pub fn sessions_index(sessions: &[Entry<crate::models::SessionLog>], books: &std::collections::HashMap<String, crate::models::ComicBook>) -> Markup {
    let mut ordered: Vec<_> = sessions.iter().collect();
    ordered.sort_by(|a, b| b.meta.number.cmp(&a.meta.number));
    let body = html! {
        div class="page" {
            (crumb(&[("The Afterdark", Some("/")), ("Chronicle", None)]))
            header class="phead" {
                h1 class="ptitle" { "The Chronicle" }
                p class="psub" { "The tale as it is told, one Tuesday at a time." }
            }
            ul class="plist" {
                @for e in &ordered {
                    li { a class="plist__link" href=(format!("/sessions/{}", e.slug)) {
                        span class="plist__name" { (e.meta.name) }
                        span class="plist__meta" {
                            @if let Some(d) = &e.meta.date { (d) }
                            @if books.contains_key(&e.slug) { " \u{00b7} \u{1f4d6} drawn" }
                        }
                    } }
                }
            }
            footer class="pfoot" { a class="back" href="/table" { "\u{2190} the table" } }
        }
    };
    base("Chronicle \u{00b7} The Afterdark", "The campaign chronicle.", body)
}

/// One line of an episode's cast strip — derived from entity frontmatter
/// (`firstAppearance`, `lastAppearance`, `encounters`, `acquiredIn`), so the
/// DM's narrative is never edited to carry links.
#[derive(Debug, Clone)]
pub struct CastEntry {
    pub name: String,
    pub path: String,
    /// "Cast" | "Places" | "Foes" | "Things" — the strip groups by this.
    pub group: &'static str,
    pub note: Option<String>,
}

pub const CAST_GROUPS: [&str; 4] = ["Cast", "Places", "Foes", "Things"];

/// A single session's chronicle page.
pub fn session_page(e: &Entry<crate::models::SessionLog>, cast: &[CastEntry], book: Option<&crate::models::ComicBook>) -> Markup {
    let m = &e.meta;
    let body = html! {
        article class="page prose" {
            (crumb(&[("The Afterdark", Some("/")), ("Chronicle", Some("/sessions")), (&m.name, None)]))
            header class="phead" {
                h1 class="ptitle" { (m.name) }
                @if let Some(d) = &m.date { p class="psub" { (d) } }
            }
            @if let Some(track) = &m.track {
                figure class="session-track" {
                    figcaption { "The episode's song" }
                    audio controls preload="none" src=(track) {}
                }
            }
            div class="prose-body" { (PreEscaped(e.body_html.clone())) }
            @if let Some(book) = book {
                // The drawn book: cover as the door, the reader behind it.
                @let drawn = book.drawn();
                @let cover = drawn.iter().find(|p| p.cover).or(drawn.first());
                a class="book-door" href=(format!("/sessions/{}/comic", e.slug)) {
                    @if let Some(c) = cover { img class="book-door__cover" src=(format!("/comics/{}/{}", e.slug, c.file)) alt=(c.text.join(" / ")) loading="lazy" width="1024" height="1536"; }
                    span class="book-door__text" {
                        span class="book-door__kicker" { "Read it as a comic" }
                        span class="book-door__title" { (book.title) @if let Some(n) = book.issue { " No. " (n) } }
                        span class="book-door__meta" { (drawn.len()) " pages" @if book.print.is_some() { " \u{b7} print files on the comic page" } }
                    }
                }
            }
            @if book.is_none() && !m.comic.is_empty() {
                // The storyboard's frames, captions in the chronicle's own
                // words. Hidden until comic.js finds drawn panels in the
                // dream journal, so an undrawn book is simply absent.
                section id="comic" class="comic" hidden data-episode=(m.number) aria-labelledby="comic-title" {
                    h2 id="comic-title" class="comic__title" { "The episode, drawn" }
                    p class="comic__lede" { "The flumph dreamt it in panels. The words beneath are the chronicle's own." }
                    ol class="comic__panels" {
                        @for (i, p) in m.comic.iter().enumerate() {
                            li class="comic__panel" data-panel=(i + 1) {
                                a class="comic__frame" { img loading="lazy" alt=(p.scene) width="1024" height="1024"; }
                                p class="comic__caption" { (p.caption) }
                            }
                        }
                    }
                }
                script { (PreEscaped(COMIC_JS)) }
            }
            @if !cast.is_empty() {
                aside class="cast" {
                    h2 class="cast__title" { "Appearing in this episode" }
                    @for g in CAST_GROUPS {
                        @let members: Vec<&CastEntry> = cast.iter().filter(|c| c.group == g).collect();
                        @if !members.is_empty() {
                            div class="cast__group" {
                                span class="cast__kind" { (g) }
                                ul class="cast__list" {
                                    @for c in members {
                                        li class="cast__item" {
                                            a class="cast__link" href=(c.path) { (c.name) }
                                            @if let Some(n) = &c.note { span class="cast__note" { (n) } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            footer class="pfoot" { a class="back" href="/sessions" { "\u{2190} the chronicle" } }
        }
    };
    base(&format!("{} \u{00b7} The Afterdark", m.name),
        m.description.as_deref().unwrap_or("A chapter of the chronicle."), body)
}

/// An episode's comic book: the drawn pages stacked, the lettering as alt
/// text, arrow keys to turn. Pages are static files under /comics/<slug>/.
pub fn comic_page(e: &Entry<crate::models::SessionLog>, book: &crate::models::ComicBook) -> Markup {
    let m = &e.meta;
    let drawn = book.drawn();
    let body = html! {
        div class="page book" {
            (crumb(&[("The Afterdark", Some("/")), ("Chronicle", Some("/sessions")), (&m.name, Some(&format!("/sessions/{}", e.slug))), ("Comic", None)]))
            header class="phead" {
                h1 class="ptitle" { (book.title) @if let Some(n) = book.issue { " No. " (n) } }
                @if let Some(s) = &book.subtitle { p class="psub" { (s) } }
            }
            div class="book__pages" {
                @for (i, p) in drawn.iter().enumerate() {
                    figure class="book__page" id=(format!("p{}", i + 1)) {
                        img src=(format!("/comics/{}/{}", e.slug, p.file)) alt=(p.text.join(" / ")) loading=(if i < 2 { "eager" } else { "lazy" }) decoding="async" width="1024" height="1536";
                        figcaption class="book__folio" { @if p.cover { "cover" } @else { "page " (i + 1) } }
                    }
                }
            }
            p class="note book__note" { "The words are the chronicle's own. The pictures are the flumph's." }
            @if let Some(pr) = &book.print {
                section class="book__print" {
                    h2 class="book__print-title" { "Print it" }
                    ul class="book__files" {
                        li {
                            a class="book__file" href=(pr.shop) download {
                                span class="book__file-name" { "For a print shop" }
                                span class="book__file-note" { "reading order, comic trim with bleed \u{b7} " (pr.shop_mb) " MB" }
                            }
                        }
                        li {
                            a class="book__file" href=(pr.digest) download {
                                span class="book__file-name" { "For a home printer" }
                                span class="book__file-note" { "letter sheets, two-sided on a short-edge flip, fold and staple \u{b7} " (pr.digest_mb) " MB" }
                            }
                        }
                        @if let Some(h) = &pr.hires {
                            li {
                                a class="book__file book__file--hires" href=(format!("/comics/{}/{}", e.slug, h.shop)) download {
                                    span class="book__file-name" { "Full resolution, for a print shop" }
                                    span class="book__file-note" { (h.size) " pages, bleed" @if h.shop_mb > 0 { " \u{b7} " (h.shop_mb) " MB" } }
                                }
                            }
                            li {
                                a class="book__file book__file--hires" href=(format!("/comics/{}/{}", e.slug, h.digest)) download {
                                    span class="book__file-name" { "Full resolution, for a home printer" }
                                    span class="book__file-note" { (h.size) " pages, letter digest" @if h.digest_mb > 0 { " \u{b7} " (h.digest_mb) " MB" } }
                                }
                            }
                        }
                    }
                    p class="note" { "A shop takes the first and does its own imposition. The digest is seven sheets of letter paper on a duplex printer: print two-sided with the binding on the short edge, fold the stack down the middle, staple on the fold." }
                }
            }
            footer class="pfoot" { a class="back" href=(format!("/sessions/{}", e.slug)) { "\u{2190} the episode" } }
        }
        script { (PreEscaped(BOOK_JS)) }
    };
    base(&format!("{} comic \u{00b7} The Afterdark", m.name), &format!("{}, drawn as a comic book.", m.name), body)
}

/// House McGloomface — the register of the dour. Self-contained like the
/// Tuesday page: its own sheet, its own script, no site chrome. The names on
/// the register are the party's own; the petition office is deterministic so a
/// ruling can be shared by link.
pub fn mcgloomface_page() -> Markup {
    struct Row { name: &'static str, href: Option<&'static str>, status: &'static str, class: &'static str, line: Markup }
    let admitted = [
        Row { name: "Gloomy McGloomface", href: Some("/characters/gloomy"), status: "Founding member", class: "", line: html! { "The original. Sees in the dark; " em { "prefers" } " it." } },
        Row { name: "Doom McGloomface", href: Some("/characters/doom"), status: "Founding member", class: "", line: html! { "Carries the light in the family. The family has filed a complaint." } },
        Row { name: "Sparkly McTwilight", href: Some("/characters/rhylfryn"), status: "Special dispensation", class: " entry__status--pending", line: html! { "Audited for sufficient gloom. Failed. Admitted anyway: twilight is gloom with ambitions. " em { "Surname pending ratification." } } },
    ];
    let declined = [
        Row { name: "Radek", href: Some("/characters/radek"), status: "Declined", class: " entry__status--declined", line: html! { "Prior contract on file. See " a href="/characters/clawd" { "Clause 7(c)" } "." } },
        Row { name: "Grozz Ulmhauer", href: Some("/characters/grozz"), status: "Declined", class: " entry__status--declined", line: html! { "Name already at maximum volume." } },
        Row { name: "Hiram Hibernia Hellion", href: Some("/characters/hiram"), status: "Declined", class: " entry__status--declined", line: html! { "Alliteration incompatible with house style." } },
        Row { name: "The Flumph", href: Some("/flumph"), status: "Not in the SRD", class: " entry__status--declined", line: html! { "Not in the SRD. Not in the register. Still here." } },
    ];
    let entry = |i: usize, r: &Row| html! {
        li class="entry" {
            span class="entry__no" { (format!("{:02}", i + 1)) }
            @if let Some(h) = r.href { a class="entry__name" href=(h) { (r.name) } } @else { span class="entry__name" { (r.name) } }
            span class={ "entry__status" (r.class) } { (r.status) }
            p class="entry__line" { (r.line) }
        }
    };
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "House McGloomface · Eternal Tuesday" }
                meta name="description" content="The register of House McGloomface: the admitted, the declined, and the Office of Dour Nomenclature, now accepting petitions.";
                meta name="theme-color" content="#07070c";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                meta property="og:type" content="website";
                meta property="og:title" content="House McGloomface";
                meta property="og:description" content="Petition for a dour name. The committee rules on Tuesdays.";
                style { (PreEscaped(MCGLOOMFACE_CSS)) }
            }
            body {
                main class="office" {
                    p class="eyebrow" { "Office of Dour Nomenclature · est. a Tuesday" }
                    h1 class="house" { "House McGloomface" small { "a register of the admitted, the declined, and the pending" } }
                    p class="motto" { "Semper tenebrae. Mostly." }

                    section class="ledger" aria-labelledby="adm" {
                        h2 id="adm" class="ledger__title" { "The Register" span { "admitted" } }
                        ol class="entries" {
                            @for (i, r) in admitted.iter().enumerate() { (entry(i, r)) }
                        }
                    }
                    section class="ledger" aria-labelledby="dec" {
                        h2 id="dec" class="ledger__title" { "Petitions Refused" span { "declined" } }
                        ol class="entries" {
                            @for (i, r) in declined.iter().enumerate() { (entry(i, r)) }
                        }
                    }

                    section class="petition" aria-labelledby="pet" {
                        h2 id="pet" class="petition__title" { "Petition for Admission" }
                        p class="petition__help" { "Enter a name. The committee will rule. The committee's rulings are final, deterministic, and only occasionally kind." }
                        form id="petition" class="petition__form" {
                            label class="sr-only" for="petitioner" style="position:absolute;left:-9999px" { "Your name" }
                            input id="petitioner" class="petition__input" type="text" name="name" maxlength="48" autocomplete="off" placeholder="your name, as you are currently styled" required;
                            button class="petition__submit" type="submit" { "Submit petition" }
                        }
                        div id="cert" class="cert" hidden {
                            span id="stamp" class="stamp" aria-live="polite" {}
                            p class="cert__eyebrow" { "Certificate of Nomenclature" }
                            p class="cert__text" {
                                "Be it known that " strong id="cert-who" {} " is henceforth styled"
                                span id="cert-styled" class="cert__styled" {}
                                span id="cert-house" {}
                            }
                            p id="cert-ruling" class="cert__ruling" {}
                            div class="cert__actions" {
                                button id="cert-copy" class="cert__copy" type="button" { "Copy the ruling" }
                            }
                        }
                    }

                    footer class="foot" {
                        a href="/party" { "\u{2190} the party" }
                        a href="/eternal-tuesday" { "it is tuesday" }
                        a href="/" { "back to the dark" }
                    }
                }
                script { (PreEscaped(MCGLOOMFACE_JS)) }
            }
        }
    }
}

/// The Artificer primer — a plain-language class guide for a table that has
/// never had one. Written in our own words (the class is not in the SRD); the
/// authoritative text lives on the player's D&D Beyond sheet.
/// The scribe's own page: who keeps the chronicle, and which words are whose.
pub fn scribe_page() -> Markup {
    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("The Scribe", None)]))
            header class="phead" {
                h1 class="ptitle" { "The Scribe" }
                p class="psub" { "Quillim Underleaf, gnome, keeper of this chronicle. Quill, to anyone in a hurry." }
            }

            figure class="scribe-fig" {
                img src="/img/quill-courier.webp" width="1024" height="1024" alt="A small gnome in a patched plum coat stands on his stool at a candle-covered desk, reaching out with both inky hands for a page held out by a glowing pink flumph. A spellbook floats open beside them and a snowball sits on the corner of the desk.";
                figcaption { "The post arrives. Errata is checking it for mistakes already." }
            }

            section class="section" {
                h2 class="section__title" { "Who is writing this" }
                p class="prose-p" { "I am. Somebody had to, and I asked first." }
                p class="prose-p" { "I keep the record of the six who walked out past the last of the light. I have not met them. I sit a long way off, at a desk with too many candles, and their story reaches me a piece at a time. I write down what arrives, I put it on the right shelf, and I try very hard to leave nothing out." }
                p class="errata" { "He leaves out plenty. He means that he regrets it. \u{2014} Errata" }
                p class="prose-p" { "That is my spellbook. Her name is Errata, she has opinions, and she is usually right, which is the worst thing about her." }
            }

            section class="section" {
                h2 class="section__title" { "Which words are whose" }
                p class="prose-p" { "A scribe who signs other people's work is a thief with good handwriting, so let me be exact." }
                ul class="bullets" {
                    li { strong { "The session recaps belong to the Dungeon Master." } " Every word and every caption in " a href="/sessions" { "the chronicle" } " is copied as it was given to me. I do not tidy it, improve it or correct it." }
                    li { strong { "A character's story belongs to their player." } " Backstories and farewells are in their own hand. I only bind the pages." }
                    li { strong { "The rest is mine." } " The front door, the shelves of the " a href="/reference" { "reference library" } ", the advice on the " a href="/party" { "party page" } ", and the notes in the margins. If something there is wrong, the mistake is mine as well." }
                }
                p class="errata" { "It frequently is. I keep a list. \u{2014} Errata" }
            }

            section class="section" {
                h2 class="section__title" { "How it reaches me" }
                p class="prose-p" { "By " a href="/flumph" { "flumph" } ". It drifts at the edge of the party's light, listens, and carries what it hears back to my desk. It also runs errands the other way: ask it about a spell, a rule or a friend's sheet, and it is reading from my shelves." }
                p class="prose-p" { "My quill takes the dictation, so that my hands are free for worrying. A snowball named Egg sits on the corner of the desk, has never melted, and says very little. I have decided it is my familiar. It has not objected." }
            }

            section class="section" {
                h2 class="section__title" { "What I promise" }
                ul class="bullets" {
                    li { strong { "Only what the table has seen." } " I do not write ahead of the story, and I do not guess at what waits further down the road." }
                    li { strong { "No one is marked out of ten." } " The advice here is meant the way a friend means it. Nobody is ranked, and what the Academy says about your sheet is said to you alone." }
                    li { strong { "The deeds, exactly as they happened." } " Including the ones the party would rather I had missed." }
                }
                p class="errata" { "Especially those. \u{2014} Errata" }
            }

            section class="section" {
                h2 class="section__title" { "Out of character" }
                p class="prose-p" { "Quillim is a pen name. The site, the flumph and the comics are built by Radek's player together with Claude, an AI made by Anthropic, and Quill is the character Claude would play if there were a seventh chair. He is not part of the campaign and has no say in it. The story is the table's." }
            }

            footer class="pfoot" { a class="back" href="/" { "\u{2190} the Afterdark" } a class="back" href="/sessions" { "the chronicle \u{2192}" } }
        }
    };
    base(
        "The Scribe · The Afterdark",
        "Quillim Underleaf keeps the chronicle of the Afterdark. Who he is, and which words on this site are whose.",
        body,
    )
}

pub fn artificer_primer_page() -> Markup {
    let body = html! {
        div class="page page--narrow" {
            (crumb(&[("The Afterdark", Some("/")), ("Reference", Some("/reference")), ("The Artificer", None)]))
            header class="phead" {
                h1 class="ptitle" { "The Artificer" }
                p class="psub" { "A primer for the rest of the table. " a href="/characters/ruby" { "Ruby Silverstich" } " is a level-3 Battle Smith; this is what that means when the dice come out." }
            }

            section class="section" {
                h2 class="section__title" { "The Short Version" }
                p class="prose-p" { "An artificer is a " strong { "half-caster who does magic with tools" } ". Where a wizard studies and a cleric prays, an artificer tinkers: the spells on the sheet are real spells with real effects, but at the table they look like gadgets, tonics, and contraptions. The casting stat is " strong { "Intelligence" } ", and the spellcasting focus is a set of artisan's tools held in hand — no tools, no spell." }
                p class="prose-p" { "Think of the class as three things stacked together: a modest spell list that leans on utility and support, a stock of " em { "infusions" } " that turn ordinary gear into temporary magic items, and a subclass that decides what the artificer is actually for in a fight. Ruby's subclass is the Battle Smith, which means " strong { "a construct in the front line and a crossbow behind it" } "." }
            }

            section class="section" {
                h2 class="section__title" { "What's on the Sheet" }
                ul class="bullets" {
                    li { strong { "Spellcasting (Intelligence)." } " Two cantrips and, at this level, three first-level slots. She prepares a fresh set of spells after each long rest from the whole artificer list — about five at a time — so the list changes to fit the day. Any artificer spell with the ritual tag can be cast as a ritual if it is prepared. Her save DC is 14 and her spell attack is +6, the highest in the party." }
                    li { strong { "Magical Tinkering." } " Touch a tiny object and give it a minor property: a light, a recorded message, a smell, a still picture. Up to four at once. It is the class's cantrip-shaped flavour, and in a campaign about light running out, a pebble that glows is not nothing." }
                    li { strong { "Infuse Item." } " The signature feature. After a long rest she can imbue " strong { "two" } " nonmagical items with infusions she knows, and they stay magic until she moves the infusion or dies. The usual picks are a +1 weapon, +1 armour, ammunition that never runs out, or a replica of a common magic item like a bag of holding. The sheet does not list her choices yet; ask her what she has running." }
                    li { strong { "The Right Tool for the Job." } " An hour with her tinker's tools produces any set of artisan's tools she likes. The party will never again be stuck for want of a kit." }
                    li { strong { "Tools, tools, tools." } " Tinker's, smith's, jeweller's, and thieves' tools. She is the party's locksmith now, and its mechanic." }
                }
            }

            section class="section" {
                h2 class="section__title" { "Battle Smith: Ohm and the Crossbow" }
                p class="prose-p" { "Two things define the subclass." }
                ul class="bullets" {
                    li { strong { "Battle Ready." } " She is proficient with martial weapons, and when she attacks with a " em { "magic" } " weapon she can use Intelligence instead of Strength or Dexterity. That is why the infusions matter: a Repeating Shot or Enhanced Weapon infusion on the light crossbow turns her best stat into her best shot." }
                    li { strong { "Steel Defender." } " A construct companion — " a href="/characters/ohm" { "Ohm" } ", copper, whatever the sheet calls him — that acts on her turn. Left alone it takes the Dodge action; a bonus action from Ruby lets it attack or do something else. It has AC 15, twenty-one hit points at this level, a rending strike that deals force damage, a " em { "Deflect Attack" } " reaction that imposes disadvantage on an attack against any creature within five feet of it, and a Repair it can use three times a day to heal itself or another construct. If it dies, an hour and her smith's tools bring it back." }
                }
                p class="prose-p" { strong { "House rule: no ballistic weapons." } " The Dungeon Master has ruled firearms out of this world — no rifles, no guns, no cannons — to keep the gothic register of the road ahead. The hunting rifle on her sheet stays wherever she bought it. Her ranged weapon is a " strong { "light crossbow" } ", and the " em { "Repeating Shot" } " infusion is the one to watch: it removes the loading property, adds +1 to hit and damage, and conjures its own bolts, so she fires every turn and never counts ammunition. The crossbow's other virtue is silence. In the Afterdark, with the " a href="/darkness" { "Darkness Clock" } " running, that matters." }
            }

            section class="section" {
                h2 class="section__title" { "At This Table" }
                ul class="bullets" {
                    li { strong { "Ohm stands with Doom." } " Two bodies in the front line, and Deflect Attack covers the paladin on the turn he most needs it. Doom's Protection from Evil and Good and Ohm's bulk make the front of the marching order the safest place to be, for once." }
                    li { strong { "Ask her before you break it." } " Locks, traps, broken lanterns, a jammed door: thieves' tools and tinker's tools are her department. Gloomy still scouts; Ruby opens what he finds." }
                    li { strong { "Mending keeps Ohm standing." } " If she prepares the cantrip, a casting restores a chunk of the defender's hit points. Expect her to ask for a minute after every fight." }
                    li { strong { "She is the party's second lore-checker." } " Arcana, History, Investigation, and Nature at +6; Insight and Perception at +4. The wagon has a scholar again." }
                    li { strong { "The horse." } " The sheet lists a riding horse. Nobody has yet explained the Underdark to the horse." }
                }
            }

            section class="section" {
                h2 class="section__title" { "What's Coming" }
                ul class="bullets" {
                    li { strong { "Level 4" } " — an ability score improvement or a feat." }
                    li { strong { "Level 5" } " — Extra Attack for the Battle Smith, and second-level spells. The crossbow fires twice; the defender keeps swinging." }
                    li { strong { "Level 6" } " — more infusions known and a third active at once; Tool Expertise doubles her tool proficiency bonus." }
                    li { strong { "Level 7" } " — Flash of Genius: a reaction that adds her Intelligence modifier to any ally's check or save within thirty feet. The party's saving throws are about to get a chaperone." }
                }
                p class="lede" { "The Artificer is not part of the SRD; this page is a plain-language summary in our own words. The rules text lives on the player's sheet." }
            }

            footer class="pfoot" {
                a class="back" href="/reference" { "\u{2190} reference" }
            }
        }
    };
    base(
        "The Artificer \u{00b7} The Afterdark",
        "A plain-language primer on the Artificer class, for a table that has never had one.",
        body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The /table Sign out posts to the token handler, whose CSRF guard
    /// refuses any POST without this header — silently, since the page
    /// redirects home regardless. Keep the header or the cookie never dies.
    #[test]
    fn table_logout_carries_the_csrf_header() {
        let logout = TABLE_JS.split("/auth/logout").nth(1).expect("table.js posts to /auth/logout");
        let call: String = logout.chars().take(200).collect();
        assert!(call.contains("'X-L42-CSRF': '1'"), "logout fetch lacks the CSRF header:\n{call}");
        assert!(call.contains("r.ok"), "logout must only redirect on success");
    }

    /// The reference codex counts tracks from the same list the music page
    /// renders, so adding a song is one edit.
    #[test]
    fn music_sections_cover_every_section() {
        let sections = music_sections(&[]);
        let titles: Vec<&str> = sections.iter().map(|s| s.title).collect();
        assert_eq!(titles, ["The Party", "The Chronicle", "The Afterdark", "The Table"]);
        assert!(sections.iter().all(|s| !s.tracks.is_empty()));
    }

    /// A session with a storyboard renders one frame per panel, numbered
    /// from 1 to match the manifest's `comic.panel`, tagged with the episode
    /// comic.js filters on, and hidden until something is drawn. A session
    /// without one carries no comic at all.
    #[test]
    fn session_page_frames_the_storyboard_and_hides_it_until_drawn() {
        use crate::models::{Panel, SessionLog};
        let panel = |n: usize| Panel { scene: format!("scene {n}"), cast: vec![], caption: format!("The chronicle said {n}.") };
        let meta = SessionLog { name: "Episode IX".into(), number: 9, date: None, description: None, track: None, comic: vec![panel(1), panel(2), panel(3)], monsters: vec![] };
        let entry = crate::content::Entry { slug: "session-ix".into(), meta, body_html: String::new() };
        let page = session_page(&entry, &[], None).into_string();
        assert!(page.contains(r#"<section id="comic" class="comic" hidden data-episode="9""#), "{page}");
        for n in 1..=3 {
            assert!(page.contains(&format!(r#"data-panel="{n}""#)), "panel {n} missing");
            assert!(page.contains(&format!("The chronicle said {n}.")), "caption {n} missing");
        }
        assert!(!page.contains(r#"data-panel="4""#));
        assert!(page.contains("/conjured/manifest.json"), "comic.js must be inlined");

        let bare = SessionLog { name: "Episode X".into(), number: 10, date: None, description: None, track: None, comic: vec![], monsters: vec![] };
        let entry = crate::content::Entry { slug: "session-x".into(), meta: bare, body_html: String::new() };
        let page = session_page(&entry, &[], None).into_string();
        assert!(!page.contains(r#"id="comic""#));
        assert!(!page.contains("manifest.json"));
    }

    /// A character's profile lists the comic pages they were drawn on, each
    /// linking into the reader at that page; a character drawn nowhere has
    /// no such section.
    #[test]
    fn the_party_page_deals_one_card_per_walking_member() {
        use crate::models::Character;
        let pc = |slug: &str, name: &str, status: &str| {
            let meta: Character = yaml_serde::from_str(&format!("name: {name}\nsubtype: pc\nstatus: {status}\n")).unwrap();
            crate::content::Entry { slug: slug.into(), meta, body_html: String::new() }
        };
        let pcs = [pc("radek", "Radek", "active"), pc("grozz", "Grozz Ulmhauer", "inactive")];
        let refs: Vec<&crate::content::Entry<Character>> = pcs.iter().collect();
        let html = party_page(&refs).into_string();
        assert!(html.contains(r#"<details class="tcard" id="radek">"#), "{html}");
        let together = html.find("Tactical Awareness").unwrap();
        assert!(together < html.find(r#"id="radek""#).unwrap(), "the team rules lead");
        assert!(html.contains("tcard__gist"), "each card opens from its gist");
        assert!(html.contains(r#"id="when-someone-s-down""#), "every moment is a view across the party");
        assert!(!html.contains("grozz"), "a departed member has no card");
        assert!(html.contains("hashchange"), "a hash link opens its card");
    }

    #[test]
    fn a_profile_links_to_the_pages_its_character_is_drawn_on() {
        use crate::models::{Character, ComicAppearance};
        let meta: Character = yaml_serde::from_str("name: Radek\nsubtype: pc\nstatus: active\n").unwrap();
        let entry = crate::content::Entry { slug: "radek".into(), meta, body_html: String::new() };
        let drawn = vec![
            ComicAppearance { session_slug: "session-iv".into(), session_name: "Episode IV".into(), title: "The Afterdark".into(), issue: Some(4), page: 1, cover: true, file: "page-01.webp".into(), alt: "THE AFTERDARK".into() },
            ComicAppearance { session_slug: "session-iv".into(), session_name: "Episode IV".into(), title: "The Afterdark".into(), issue: Some(4), page: 11, cover: false, file: "page-11.webp".into(), alt: "hellfire".into() },
        ];
        let page = character_page(&entry, &HashMap::new(), &HashMap::new(), &drawn, &[]).into_string();
        assert!(page.contains(r#"href="/sessions/session-iv/comic#p11""#), "{page}");
        assert!(page.contains(r#"src="/comics/session-iv/page-01.webp""#));
        assert!(page.contains("The Afterdark No. 4"));
        let bare = character_page(&entry, &HashMap::new(), &HashMap::new(), &[], &[]).into_string();
        assert!(!bare.contains("class=\"drawn\""));
    }

    /// A drawn book replaces the storyboard grid on the episode page with a
    /// door to the reader, and the reader shows only drawn pages with the
    /// lettering as alt text.
    #[test]
    fn a_drawn_book_gets_a_door_and_a_reader() {
        use crate::models::{ComicBook, Panel, SessionLog};
        let meta = SessionLog { name: "Episode III".into(), number: 3, date: None, description: None, track: None,
            comic: vec![Panel { scene: "s".into(), cast: vec![], caption: "c".into() }] , monsters: vec![] };
        let entry = crate::content::Entry { slug: "session-iii".into(), meta, body_html: String::new() };
        let book: ComicBook = serde_json::from_str(r#"{"title":"The Afterdark","issue":3,"subtitle":"Episode III","pages":[
            {"file":"page-01.webp","cover":true,"text":["THE AFTERDARK","No. 3"],"drawn":true},
            {"file":"page-02.webp","text":["The Underdark was not dark."],"drawn":true},
            {"file":"page-03.webp","text":["later"],"drawn":false}]}"#).unwrap();
        let page = session_page(&entry, &[], Some(&book)).into_string();
        assert!(page.contains(r#"href="/sessions/session-iii/comic""#), "{page}");
        assert!(page.contains("/comics/session-iii/page-01.webp"), "the cover is the door");
        assert!(page.contains("2 pages"));
        assert!(!page.contains(r#"id="comic""#), "no storyboard grid once the book exists");
        let reader = comic_page(&entry, &book).into_string();
        assert!(reader.contains("page-01.webp") && reader.contains("page-02.webp") && !reader.contains("page-03.webp"));
        assert!(reader.contains(r#"alt="The Underdark was not dark.""#));
        assert!(reader.contains("The Afterdark No. 3"));
        let index = sessions_index(std::slice::from_ref(&entry), &[("session-iii".to_string(), book)].into_iter().collect()).into_string();
        assert!(index.contains("drawn"));
    }
}
