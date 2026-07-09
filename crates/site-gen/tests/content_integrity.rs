//! Content-integrity tests: run against the REAL campaign content.
//!
//! These are deploy gates — `cargo test` runs in CI before the site ships,
//! so a typo'd spell name, a dead relationship link, or an egg pointing at a
//! missing audio file blocks the deploy instead of 404ing in production.

use site_gen::content::{Entry, load_collection};
use site_gen::models::{Character, Faction, GlossaryTerm, Location, MagicItem, Monster, Spell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    // crates/site-gen -> repo root
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

struct World {
    characters: Vec<Entry<Character>>,
    locations: Vec<Entry<Location>>,
    factions: Vec<Entry<Faction>>,
    spells: Vec<Entry<Spell>>,
    glossary: Vec<Entry<GlossaryTerm>>,
    public: PathBuf,
}

fn load() -> World {
    let root = repo_root();
    let content = root.join("apps/afterdark/src/content");
    World {
        characters: load_collection(&content.join("characters")).expect("characters parse"),
        locations: load_collection(&content.join("locations")).expect("locations parse"),
        factions: load_collection(&content.join("factions")).expect("factions parse"),
        spells: load_collection(&content.join("spells")).expect("spells parse"),
        glossary: load_collection(&content.join("glossary")).expect("glossary parse"),
        public: root.join("apps/afterdark/public"),
    }
}

impl World {
    fn entity_slugs(&self) -> HashSet<&str> {
        self.characters
            .iter()
            .map(|e| e.slug.as_str())
            .chain(self.locations.iter().map(|e| e.slug.as_str()))
            .chain(self.factions.iter().map(|e| e.slug.as_str()))
            .collect()
    }

    /// A site-absolute asset path like /audio/x.mp3 must exist under public/.
    fn assert_asset(&self, path: &str, owner: &str) {
        let rel = path.strip_prefix('/').unwrap_or(path);
        assert!(
            self.public.join(rel).is_file(),
            "{owner}: asset {path} does not exist under apps/afterdark/public"
        );
    }
}

#[test]
fn all_collections_parse_strict() {
    let w = load();
    // Parsing already happened in load(); assert expected shape so an
    // accidentally-emptied directory fails loudly.
    assert!(w.characters.len() >= 7, "characters vanished?");
    assert!(w.spells.len() >= 300, "spellbook vanished?");
    assert!(w.glossary.len() >= 150, "glossary vanished?");
}

#[test]
fn srd_reference_collections_parse_strict() {
    let root = repo_root();
    let content = root.join("apps/afterdark/src/content");
    let monsters: Vec<Entry<Monster>> =
        load_collection(&content.join("monsters")).expect("monsters parse strict");
    let items: Vec<Entry<MagicItem>> =
        load_collection(&content.join("magic-items")).expect("magic items parse strict");
    assert!(monsters.len() >= 300, "bestiary vanished? ({})", monsters.len());
    assert!(items.len() >= 250, "vault vanished? ({})", items.len());
    // Every monster has a sane stat line.
    for m in &monsters {
        assert!(m.meta.hp > 0, "{}: nonpositive hp", m.slug);
        assert!(!m.meta.cr.is_empty(), "{}: empty CR", m.slug);
    }
}

#[test]
fn eggs_and_portraits_point_at_real_files() {
    let w = load();
    for e in &w.characters {
        if let Some(egg) = &e.meta.egg {
            w.assert_asset(egg, &e.slug);
        }
        if let Some(p) = &e.meta.portrait {
            w.assert_asset(p, &e.slug);
        }
    }
}

#[test]
fn relationships_resolve() {
    let w = load();
    let slugs = w.entity_slugs();
    for e in &w.characters {
        for r in &e.meta.relationships {
            assert!(
                slugs.contains(r.entity.as_str()),
                "{}: relationship target '{}' is not a known entity",
                e.slug,
                r.entity
            );
        }
    }
}

#[test]
fn location_and_faction_refs_resolve() {
    let w = load();
    let slugs = w.entity_slugs();
    let check = |owner: &str, field: &str, val: &str| {
        assert!(
            slugs.contains(val),
            "{owner}: {field} '{val}' is not a known entity slug"
        );
    };
    for e in &w.locations {
        let l = &e.meta;
        if let Some(p) = &l.parent_location {
            check(&e.slug, "parentLocation", p);
        }
        for c in &l.child_locations {
            check(&e.slug, "childLocations", c);
        }
        if let Some(c) = &l.controlled_by {
            check(&e.slug, "controlledBy", c);
        }
    }
    for e in &w.factions {
        let f = &e.meta;
        if let Some(h) = &f.headquarters {
            check(&e.slug, "headquarters", h);
        }
        for t in &f.territory {
            check(&e.slug, "territory", t);
        }
        for a in &f.allies {
            check(&e.slug, "allies", a);
        }
        for x in &f.enemies {
            check(&e.slug, "enemies", x);
        }
    }
}

#[test]
fn sheet_spells_exist_in_spellbook() {
    use site_gen::content::normalize_name;
    let w = load();
    let names: HashSet<String> = w.spells.iter().map(|e| normalize_name(&e.meta.name)).collect();
    for e in &w.characters {
        let Some(sc) = &e.meta.spellcasting else { continue };
        for list in [&sc.cantrips, &sc.prepared_spells, &sc.known_spells, &sc.spellbook] {
            for spell in list {
                assert!(
                    names.contains(&normalize_name(spell)),
                    "{}: spell '{}' not found in the spellbook (typo, or missing SRD file?)",
                    e.slug,
                    spell
                );
            }
        }
    }
}

#[test]
fn glossary_see_also_resolves() {
    let w = load();
    let slugs: HashSet<&str> = w.glossary.iter().map(|e| e.meta.slug.as_str()).collect();
    for e in &w.glossary {
        for r in &e.meta.see_also {
            assert!(
                slugs.contains(r.as_str()),
                "{}: seeAlso '{}' is not a known glossary slug",
                e.slug,
                r
            );
        }
    }
}
