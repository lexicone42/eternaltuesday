//! Content schemas, ported from apps/afterdark/src/content.config.ts.
//!
//! Where the Astro site validates frontmatter with zod at build time, here the
//! schema IS the type: `yaml_serde::from_str::<Character>` fails the build on
//! any malformed file, and every template field access is checked by rustc.
//! Defaults mirror the zod `.default(...)` calls.
//!
//! Many fields are parsed but not yet rendered — they exist so the FULL schema
//! validates today, ahead of the templates that will use them.
#![allow(dead_code)]

use serde::Deserialize;

fn default_true_visibility() -> Visibility {
    Visibility::Public
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Active,
    Inactive,
    Dead,
    Destroyed,
    Unknown,
    Missing,
    Transformed,
    Dormant,
    Retired,
}

impl Default for Status {
    fn default() -> Self {
        Status::Active
    }
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Inactive => "inactive",
            Status::Dead => "dead",
            Status::Destroyed => "destroyed",
            Status::Unknown => "unknown",
            Status::Missing => "missing",
            Status::Transformed => "transformed",
            Status::Dormant => "dormant",
            Status::Retired => "retired",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Visibility {
    Public,
    GmOnly,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Relationship {
    pub entity: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub since: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CharacterSubtype {
    Pc,
    Npc,
    Deity,
    Historical,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct AbilityScores {
    pub str: Option<u8>,
    pub dex: Option<u8>,
    pub con: Option<u8>,
    pub int: Option<u8>,
    pub wis: Option<u8>,
    pub cha: Option<u8>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CombatStats {
    pub ac: Option<i32>,
    pub hp: Option<i32>,
    pub max_hp: Option<i32>,
    pub temp_hp: Option<i32>,
    pub speed: Option<i32>,
    pub initiative: Option<i32>,
    pub proficiency_bonus: Option<i32>,
    pub hit_dice: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SavingThrows {
    #[serde(default)]
    pub str: bool,
    #[serde(default)]
    pub dex: bool,
    #[serde(default)]
    pub con: bool,
    #[serde(default)]
    pub int: bool,
    #[serde(default)]
    pub wis: bool,
    #[serde(default)]
    pub cha: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Skill {
    pub name: String,
    #[serde(default)]
    pub proficient: bool,
    #[serde(default)]
    pub expertise: bool,
    #[serde(default)]
    pub bonus: Option<i32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Senses {
    pub darkvision: Option<u32>,
    pub passive_perception: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Origin {
    pub species: Option<String>,
    pub background: Option<String>,
    pub size: Option<String>,
    pub origin_feat: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PactSlots {
    pub level: u8,
    pub total: u8,
    #[serde(default)]
    pub expended: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpellSlot {
    pub level: u8,
    pub total: u8,
    #[serde(default)]
    pub expended: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CounterDef {
    pub name: String,
    pub max: u8,
    /// Reuses the live-model enum (wire values: long, short_all, short_one,
    /// none) so frontmatter and DynamoDB can never disagree on semantics.
    #[serde(default)]
    pub recharge: sheet_model::Recharge,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spellcasting {
    pub ability: Option<String>,
    /// NB: not derivable from camelCase (which yields `spellSaveDc`).
    #[serde(rename = "spellSaveDC")]
    pub spell_save_dc: Option<i32>,
    pub spell_attack_bonus: Option<i32>,
    #[serde(default)]
    pub spell_slots: Vec<SpellSlot>,
    pub pact_slots: Option<PactSlots>,
    #[serde(default)]
    pub cantrips: Vec<String>,
    #[serde(default)]
    pub prepared_spells: Vec<String>,
    #[serde(default)]
    pub known_spells: Vec<String>,
    #[serde(default)]
    pub spellbook: Vec<String>,
    #[serde(default)]
    pub ritual_caster: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Feature {
    pub name: String,
    pub source: String,
    #[serde(default)]
    pub level: Option<u8>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EquippedItem {
    pub slot: String,
    pub item: String,
    #[serde(default)]
    pub attuned: bool,
    #[serde(default)]
    pub mastery: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MundaneItem {
    pub name: String,
    #[serde(default = "one")]
    pub quantity: u32,
    #[serde(default)]
    pub weight: Option<f32>,
    #[serde(default)]
    pub notes: Option<String>,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Currency {
    #[serde(default)]
    pub pp: u32,
    #[serde(default)]
    pub gp: u32,
    #[serde(default)]
    pub ep: u32,
    #[serde(default)]
    pub sp: u32,
    #[serde(default)]
    pub cp: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Equipment {
    #[serde(default)]
    pub equipped: Vec<EquippedItem>,
    #[serde(default)]
    pub mundane: Vec<MundaneItem>,
    #[serde(default)]
    pub currency: Option<Currency>,
}

/// A character — PC or NPC. Mirrors the `characters` collection schema.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Character {
    pub name: String,
    pub subtype: CharacterSubtype,
    #[serde(default)]
    pub status: Status,
    #[serde(default = "default_true_visibility")]
    pub visibility: Visibility,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub portrait: Option<String>,
    /// The easter egg: an audio track behind this character's portrait.
    #[serde(default)]
    pub egg: Option<String>,
    /// A trick the portrait does when clicked ("roll": Ohm tucks in and
    /// rolls across the page).
    #[serde(default)]
    pub trick: Option<String>,
    #[serde(default)]
    pub player: Option<String>,
    /// D&D Beyond character id — the sheet of record for upgrades/loot.
    #[serde(default)]
    pub ddb_id: Option<u64>,
    /// Literal physical description for image generation (age, build, hair,
    /// dress). Lore text drifts ("hermit" reads as old); this field wins.
    #[serde(default)]
    pub appearance: Option<String>,
    /// Optional ambience mood for this character's page (embers|motes|pact).
    #[serde(default)]
    pub ambience: Option<String>,
    #[serde(default)]
    pub race: Option<String>,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub subclass: Option<String>,
    #[serde(default)]
    pub level: Option<u8>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub alignment: Option<String>,
    /// Session slug where this entity first stepped into the chronicle
    /// (and the latest, if different). The session page builds its
    /// "appearing in this episode" strip from these.
    #[serde(default)]
    pub first_appearance: Option<String>,
    #[serde(default)]
    pub last_appearance: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,

    // Mechanical sheet (optional; presence of ability_scores marks a "real" sheet)
    #[serde(default)]
    pub ability_scores: Option<AbilityScores>,
    #[serde(default)]
    pub combat: Option<CombatStats>,
    #[serde(default)]
    pub saving_throws: Option<SavingThrows>,
    #[serde(default)]
    pub skills: Vec<Skill>,
    #[serde(default)]
    pub senses: Option<Senses>,
    #[serde(default)]
    pub origin: Option<Origin>,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub tool_proficiencies: Vec<String>,
    #[serde(default)]
    pub weapon_proficiencies: Vec<String>,
    #[serde(default)]
    pub armor_proficiencies: Vec<String>,
    #[serde(default)]
    pub attacks: Vec<Attack>,
    #[serde(default)]
    pub personality: Option<Personality>,
    #[serde(default)]
    pub spellcasting: Option<Spellcasting>,
    /// Feature/consumable use pools for the live sheet (Second Wind, Wild
    /// Shape, potions). Character-level, not under spellcasting — Grozz has
    /// counters and no spellbook. Never torches/oil/lamps (darkness clock).
    #[serde(default)]
    pub counters: Vec<CounterDef>,
    #[serde(default)]
    pub features: Vec<Feature>,
    #[serde(default)]
    pub equipment: Option<Equipment>,

    // Accepted-but-unrendered fields (kept so strict parsing still passes)
    #[serde(default, rename = "type")]
    pub entity_type: Option<String>,
    #[serde(default)]
    pub ideals: Vec<String>,
    #[serde(default)]
    pub bonds: Vec<String>,
    #[serde(default)]
    pub flaws: Vec<String>,
}

fn default_source() -> String {
    "SRD 5.2".to_string()
}

/// A spell (D&D 5e SRD 5.2). Mirrors the `spells` collection schema.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spell {
    pub name: String,
    pub level: u8, // 0 = cantrip
    pub school: String,
    pub casting_time: String,
    pub range: String,
    pub components: Vec<String>,
    #[serde(default)]
    pub material: Option<String>,
    pub duration: String,
    #[serde(default)]
    pub concentration: bool,
    #[serde(default)]
    pub ritual: bool,
    pub description: String,
    #[serde(default)]
    pub at_higher_levels: Option<String>,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub homebrew: bool,
    #[serde(default)]
    pub notes: Option<String>,
}

impl Spell {
    pub fn level_label(&self) -> String {
        if self.level == 0 { "Cantrip".into() } else { format!("Lvl {}", self.level) }
    }
}

/// A rules-glossary term. Mirrors the `glossary` collection schema.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlossaryTerm {
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub category: Option<String>,
    pub description: String,
    #[serde(default)]
    pub see_also: Vec<String>,
    #[serde(default = "default_source")]
    pub source: String,
}

/// An SRD bestiary entry (reference, distinct from campaign `enemies`).
/// Emitted by crates/srd-import from SRD 5.1 data; labeled accordingly.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Monster {
    pub name: String,
    pub size: String,
    pub creature_type: String,
    #[serde(default)]
    pub subtype: Option<String>,
    pub alignment: String,
    #[serde(default)]
    pub ac: Option<i32>,
    #[serde(default)]
    pub ac_note: Option<String>,
    pub hp: i32,
    #[serde(default)]
    pub hit_dice: Option<String>,
    #[serde(default)]
    pub speed: Option<String>,
    pub ability_scores: AbilityScores,
    #[serde(default)]
    pub saving_throws: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub vulnerabilities: Vec<String>,
    #[serde(default)]
    pub resistances: Vec<String>,
    #[serde(default)]
    pub immunities: Vec<String>,
    #[serde(default)]
    pub condition_immunities: Vec<String>,
    #[serde(default)]
    pub senses: Option<String>,
    #[serde(default)]
    pub languages: Option<String>,
    pub cr: String,
    #[serde(default)]
    pub xp: i64,
    #[serde(default = "default_source")]
    pub source: String,
}

/// An SRD magic item (reference, distinct from campaign `items`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MagicItem {
    pub name: String,
    pub category: String,
    pub rarity: String,
    #[serde(default)]
    pub attunement: bool,
    #[serde(default)]
    pub variant: bool,
    #[serde(default = "default_source")]
    pub source: String,
}

/// A location. Mirrors the `locations` collection schema.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Location {
    pub name: String,
    pub subtype: String,
    #[serde(default)]
    pub status: Status,
    #[serde(default = "default_true_visibility")]
    pub visibility: Visibility,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub parent_location: Option<String>,
    #[serde(default)]
    pub child_locations: Vec<String>,
    #[serde(default)]
    pub climate: Option<String>,
    #[serde(default)]
    pub terrain: Option<String>,
    #[serde(default)]
    pub population: Option<String>,
    #[serde(default)]
    pub controlled_by: Option<String>,
    #[serde(default)]
    pub points_of_interest: Vec<String>,
    #[serde(default)]
    pub notable_events: Vec<String>,
    /// Session slug where this entity first stepped into the chronicle
    /// (and the latest, if different). The session page builds its
    /// "appearing in this episode" strip from these.
    #[serde(default)]
    pub first_appearance: Option<String>,
    #[serde(default)]
    pub last_appearance: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
}

/// A faction. Mirrors the `factions` collection schema.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Faction {
    pub name: String,
    pub subtype: String,
    #[serde(default)]
    pub status: Status,
    #[serde(default = "default_true_visibility")]
    pub visibility: Visibility,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub leader: Option<String>,
    #[serde(default)]
    pub notable_members: Vec<String>,
    #[serde(default)]
    pub headquarters: Option<String>,
    #[serde(default)]
    pub territory: Vec<String>,
    #[serde(default)]
    pub allies: Vec<String>,
    #[serde(default)]
    pub enemies: Vec<String>,
    #[serde(default)]
    pub goals: Vec<String>,
    #[serde(default)]
    pub symbol: Option<String>,
    #[serde(default)]
    pub motto: Option<String>,
    /// Session slug where this entity first stepped into the chronicle
    /// (and the latest, if different). The session page builds its
    /// "appearing in this episode" strip from these.
    #[serde(default)]
    pub first_appearance: Option<String>,
    #[serde(default)]
    pub last_appearance: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
}

/// A named foe of the chronicle — a creature the party actually met, as
/// opposed to the SRD bestiary. Narrative only: no stat blocks live here.
/// The named ones reach the bot pack as a name and a look, so the painter
/// can draw them; a `subtype` of `creature` (a kind of monster, not a
/// person) stays out.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Enemy {
    pub name: String,
    pub subtype: String,
    #[serde(default)]
    pub status: Status,
    #[serde(default = "default_true_visibility")]
    pub visibility: Visibility,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub base_monster: Option<String>,
    #[serde(default)]
    pub cr: Option<String>,
    #[serde(default)]
    pub creature_type: Option<String>,
    #[serde(default)]
    pub customizations: Vec<String>,
    #[serde(default)]
    pub legendary_actions: Vec<String>,
    #[serde(default)]
    pub lair_actions: Vec<String>,
    #[serde(default)]
    pub faction: Option<String>,
    #[serde(default)]
    pub master: Option<String>,
    #[serde(default)]
    pub minions: Vec<String>,
    #[serde(default)]
    pub lair: Option<String>,
    #[serde(default)]
    pub territory: Vec<String>,
    /// Session slugs where the party met it.
    #[serde(default)]
    pub encounters: Vec<String>,
    #[serde(default)]
    pub defeats: Vec<Defeat>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
    #[serde(default)]
    pub first_appearance: Option<String>,
    #[serde(default)]
    pub last_appearance: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Defeat {
    pub session: String,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub defeated_by: Vec<String>,
}

/// A thing of the chronicle — found, traded, carried. Distinct from the
/// SRD magic-item vault: these are the party's own objects.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub subtype: String,
    #[serde(default)]
    pub status: Status,
    #[serde(default = "default_true_visibility")]
    pub visibility: Visibility,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub base_item: Option<String>,
    #[serde(default)]
    pub magic_item: Option<String>,
    #[serde(default)]
    pub rarity: Option<String>,
    #[serde(default)]
    pub attunement: bool,
    #[serde(default)]
    pub attunement_requirements: Option<String>,
    #[serde(default)]
    pub properties: Vec<String>,
    #[serde(default)]
    pub charges: Option<u32>,
    #[serde(default)]
    pub max_charges: Option<u32>,
    #[serde(default)]
    pub current_owner: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub ownership_history: Vec<Ownership>,
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub creation_date: Option<String>,
    #[serde(default)]
    pub significance: Option<String>,
    #[serde(default)]
    pub secrets: Vec<String>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
    #[serde(default)]
    pub first_appearance: Option<String>,
    #[serde(default)]
    pub last_appearance: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ownership {
    pub owner: String,
    #[serde(default)]
    pub acquired_in: Option<String>,
    #[serde(default)]
    pub lost_in: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
}

/// A session chronicle — the tale as told, one entry per session.
/// Body markdown is the public recap; DM-private analysis NEVER enters
/// this collection.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionLog {
    pub name: String,
    /// Ordinal, for sorting ("2" sorts after "1").
    pub number: u32,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub track: Option<String>,
    /// The comic storyboard, drawn in order by the bot's /comic. Scenes are
    /// art direction; captions are the recap's own words, never rewritten.
    #[serde(default)]
    pub comic: Vec<Panel>,
    /// Bestiary slugs the party fought this episode; the episode page lists
    /// them under Foes beside the named enemies.
    #[serde(default)]
    pub monsters: Vec<String>,
}

/// A drawn comic book, as `comic draw` writes it to
/// public/comics/<session-slug>/book.json. Read, never written, here: the
/// pages are files beside it. Unknown fields are tolerated so the CLI can
/// grow without a site change.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ComicBook {
    #[serde(skip)]
    pub print: Option<PrintFiles>,
    pub title: String,
    #[serde(default)]
    pub issue: Option<u32>,
    #[serde(default)]
    pub subtitle: Option<String>,
    pub pages: Vec<ComicPage>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ComicPage {
    pub file: String,
    #[serde(default)]
    pub cover: bool,
    /// Every word lettered on the page, in reading order.
    #[serde(default)]
    pub text: Vec<String>,
    #[serde(default)]
    pub drawn: bool,
}

impl ComicBook {
    pub fn drawn(&self) -> Vec<&ComicPage> { self.pages.iter().filter(|p| p.drawn).collect() }
    pub fn complete(&self) -> bool { !self.pages.is_empty() && self.pages.iter().all(|p| p.drawn) }
}

/// A character model sheet from content/comics/sheets: the design
/// turnaround, the poses sheet, or an outfit variant of either
/// (`<key>--<variant>.webp`, `<key>--<variant>-poses.webp`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelSheet {
    pub file: String,
    pub poses: bool,
    pub variant: Option<String>,
}

impl ModelSheet {
    pub fn label(&self) -> String {
        match (&self.variant, self.poses) {
            (None, false) => "design".into(),
            (None, true) => "poses".into(),
            (Some(v), false) => v.clone(),
            (Some(v), true) => format!("{v}, poses"),
        }
    }
}

/// The print files the comic page offers: the two the build writes from
/// the site's pages, and the full-resolution pair uploaded by hand when
/// `print.json` says so.
#[derive(Debug, Clone, Default)]
pub struct PrintFiles {
    /// Reading order, comic trim, bleed: what a shop wants.
    pub shop: String,
    pub shop_mb: u64,
    /// Letter digest, duplex short-edge, fold and staple.
    pub digest: String,
    pub digest_mb: u64,
    pub hires: Option<HiResPrint>,
}

/// public/comics/<slug>/print.json: full-resolution PDFs that live on S3
/// under comics/<slug>/print/ (protected from the sync), never in git.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HiResPrint {
    pub size: String,
    pub shop: String,
    pub digest: String,
    #[serde(default)]
    pub shop_mb: u64,
    #[serde(default)]
    pub digest_mb: u64,
}

/// The parts of a comic script (content/comics/<slug>.yaml) the site reads:
/// who is in which page, so a character's profile can show the pages they
/// were drawn on. Everything else in the script is the drawing's business;
/// unknown fields are tolerated here on purpose.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ComicScript {
    #[serde(default)]
    pub cast: std::collections::BTreeMap<String, ComicMember>,
    #[serde(default)]
    pub pages: Vec<ComicScriptPage>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ComicMember {
    /// The site's character slug when it differs from the cast key.
    #[serde(default)]
    pub character: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ComicScriptPage {
    #[serde(default)]
    pub cover: bool,
    #[serde(default)]
    pub cast: Vec<String>,
    #[serde(default)]
    pub panels: Vec<ComicScriptPanel>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ComicScriptPanel {
    #[serde(default)]
    pub cast: Vec<String>,
    #[serde(default)]
    pub say: Vec<ComicScriptLine>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ComicScriptLine {
    pub who: String,
}

impl ComicScript {
    /// Site character slug for a cast key.
    pub fn character_slug<'a>(&'a self, key: &'a str) -> &'a str {
        self.cast.get(key).and_then(|m| m.character.as_deref()).unwrap_or(key)
    }

    /// For each page (by script index), the site slugs of everyone drawn on it.
    pub fn cast_by_page(&self) -> Vec<Vec<String>> {
        self.pages.iter().map(|p| {
            let mut seen: Vec<String> = vec![];
            let mut push = |k: &str| { let s = self.character_slug(k).to_string(); if !seen.contains(&s) { seen.push(s); } };
            for k in &p.cast { push(k); }
            for panel in &p.panels { for k in &panel.cast { push(k); } for l in &panel.say { push(&l.who); } }
            seen
        }).collect()
    }
}

/// One drawn page a character appears on: the link target and the thumbnail.
#[derive(Debug, Clone)]
pub struct ComicAppearance {
    pub session_slug: String,
    pub session_name: String,
    pub title: String,
    pub issue: Option<u32>,
    /// 1-based position among the book's drawn pages (the reader's anchor).
    pub page: usize,
    pub cover: bool,
    pub file: String,
    pub alt: String,
}

/// One comic panel of a session's storyboard.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Panel {
    pub scene: String,
    /// Character slugs grounding the panel (portraits ride as references).
    #[serde(default)]
    pub cast: Vec<String>,
    pub caption: String,
}

/// A weapon or spell attack line — to-hit and damage precomputed by
/// ddb-import (finesse-aware), so the page and glance card just render.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Attack {
    pub name: String,
    pub bonus: i32,
    pub damage: String,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Personality, only what the player actually wrote.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Personality {
    #[serde(default)]
    pub traits: Option<String>,
    #[serde(default)]
    pub ideals: Option<String>,
    #[serde(default)]
    pub bonds: Option<String>,
    #[serde(default)]
    pub flaws: Option<String>,
}
