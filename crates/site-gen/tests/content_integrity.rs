//! Content-integrity tests: run against the REAL campaign content.
//!
//! These are deploy gates — `cargo test` runs in CI before the site ships,
//! so a typo'd spell name, a dead relationship link, or an egg pointing at a
//! missing audio file blocks the deploy instead of 404ing in production.

use site_gen::content::{Entry, load_collection};
use site_gen::models::{Character, Enemy, Faction, GlossaryTerm, Item, Location, MagicItem, Monster, SessionLog, Spell};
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
    enemies: Vec<Entry<Enemy>>,
    items: Vec<Entry<Item>>,
    sessions: Vec<Entry<SessionLog>>,
    spells: Vec<Entry<Spell>>,
    glossary: Vec<Entry<GlossaryTerm>>,
    public: PathBuf,
}

fn load() -> World {
    let root = repo_root();
    let content = root.join("content");
    World {
        characters: load_collection(&content.join("characters")).expect("characters parse"),
        locations: load_collection(&content.join("locations")).expect("locations parse"),
        factions: load_collection(&content.join("factions")).expect("factions parse"),
        enemies: load_collection(&content.join("enemies")).expect("enemies parse"),
        items: load_collection(&content.join("items")).expect("items parse"),
        sessions: load_collection(&content.join("sessions")).expect("sessions parse"),
        spells: load_collection(&content.join("spells")).expect("spells parse"),
        glossary: load_collection(&content.join("glossary")).expect("glossary parse"),
        public: root.join("public"),
    }
}

impl World {
    fn entity_slugs(&self) -> HashSet<&str> {
        self.characters
            .iter()
            .map(|e| e.slug.as_str())
            .chain(self.locations.iter().map(|e| e.slug.as_str()))
            .chain(self.factions.iter().map(|e| e.slug.as_str()))
            .chain(self.enemies.iter().map(|e| e.slug.as_str()))
            .chain(self.items.iter().map(|e| e.slug.as_str()))
            .collect()
    }

    fn session_slugs(&self) -> HashSet<&str> {
        self.sessions.iter().map(|e| e.slug.as_str()).collect()
    }

    /// A site-absolute asset path like /audio/x.mp3 must exist under public/.
    fn assert_asset(&self, path: &str, owner: &str) {
        let rel = path.strip_prefix('/').unwrap_or(path);
        assert!(
            self.public.join(rel).is_file(),
            "{owner}: asset {path} does not exist under public"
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
    let content = root.join("content");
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
    let check = |owner: &str, rels: &[site_gen::models::Relationship]| {
        for r in rels {
            assert!(
                slugs.contains(r.entity.as_str()),
                "{owner}: relationship target '{}' is not a known entity",
                r.entity
            );
        }
    };
    for e in &w.characters { check(&e.slug, &e.meta.relationships); }
    for e in &w.locations { check(&e.slug, &e.meta.relationships); }
    for e in &w.enemies { check(&e.slug, &e.meta.relationships); }
    for e in &w.items { check(&e.slug, &e.meta.relationships); }
}

/// Every episode an entity claims to appear in must be a real chronicle
/// page — the cast strip on /sessions/<slug> is built from these.
#[test]
fn appearances_point_at_real_episodes() {
    let w = load();
    let sessions = w.session_slugs();
    let slugs = w.entity_slugs();
    let check = |owner: &str, field: &str, val: &str| {
        assert!(sessions.contains(val), "{owner}: {field} '{val}' is not a chronicle episode");
    };
    for e in &w.characters {
        if let Some(s) = &e.meta.first_appearance { check(&e.slug, "firstAppearance", s); }
        if let Some(s) = &e.meta.last_appearance { check(&e.slug, "lastAppearance", s); }
    }
    for e in &w.locations {
        if let Some(s) = &e.meta.first_appearance { check(&e.slug, "firstAppearance", s); }
        if let Some(s) = &e.meta.last_appearance { check(&e.slug, "lastAppearance", s); }
    }
    for e in &w.factions {
        if let Some(s) = &e.meta.first_appearance { check(&e.slug, "firstAppearance", s); }
        if let Some(s) = &e.meta.last_appearance { check(&e.slug, "lastAppearance", s); }
    }
    for e in &w.enemies {
        let m = &e.meta;
        if let Some(s) = &m.first_appearance { check(&e.slug, "firstAppearance", s); }
        if let Some(s) = &m.last_appearance { check(&e.slug, "lastAppearance", s); }
        for s in &m.encounters { check(&e.slug, "encounters", s); }
        for d in &m.defeats {
            check(&e.slug, "defeats.session", &d.session);
            for who in &d.defeated_by {
                assert!(slugs.contains(who.as_str()), "{}: defeatedBy '{who}' is not a known entity", e.slug);
            }
        }
        if let Some(l) = &m.lair { assert!(slugs.contains(l.as_str()), "{}: lair '{l}' unknown", e.slug); }
        if let Some(x) = &m.master { assert!(slugs.contains(x.as_str()), "{}: master '{x}' unknown", e.slug); }
    }
    for e in &w.items {
        let m = &e.meta;
        if let Some(s) = &m.first_appearance { check(&e.slug, "firstAppearance", s); }
        if let Some(s) = &m.last_appearance { check(&e.slug, "lastAppearance", s); }
        for o in &m.ownership_history {
            assert!(slugs.contains(o.owner.as_str()), "{}: owner '{}' is not a known entity", e.slug, o.owner);
            if let Some(s) = &o.acquired_in { check(&e.slug, "acquiredIn", s); }
            if let Some(s) = &o.lost_in { check(&e.slug, "lostIn", s); }
        }
        if let Some(o) = &m.current_owner { assert!(slugs.contains(o.as_str()), "{}: currentOwner '{o}' unknown", e.slug); }
        if let Some(l) = &m.location { assert!(slugs.contains(l.as_str()), "{}: location '{l}' unknown", e.slug); }
    }
}

#[test]
fn episode_monsters_are_in_the_bestiary() {
    let w = load();
    let monsters: Vec<Entry<Monster>> = load_collection(&repo_root().join("content/monsters")).unwrap();
    let slugs: HashSet<&str> = monsters.iter().map(|m| m.slug.as_str()).collect();
    for s in &w.sessions {
        for m in &s.meta.monsters {
            assert!(slugs.contains(m.as_str()), "{}: monster '{m}' is not in content/monsters", s.slug);
        }
    }
}

#[test]
fn comic_casts_are_characters_with_captions() {
    let w = load();
    // Storyboards ship in the bot pack, so a cast member must be a PUBLIC
    // character: a GM-only one would leak by name.
    let public: std::collections::HashSet<&str> = w.characters.iter()
        .filter(|e| e.meta.visibility == site_gen::models::Visibility::Public)
        .map(|e| e.slug.as_str()).collect();
    for s in &w.sessions {
        for (i, p) in s.meta.comic.iter().enumerate() {
            assert!(!p.scene.trim().is_empty() && !p.caption.trim().is_empty(), "{}: panel {} is blank", s.slug, i + 1);
            for c in &p.cast {
                assert!(public.contains(c.as_str()), "{}: panel {} casts {c}, which is not a public character", s.slug, i + 1);
            }
        }
    }
}

/// Every cast member in a comic script credits a real public character or
/// foe (through `character:` when the cast key differs), so profiles can
/// link to the pages they are drawn on and no GM-only name reaches a script.
#[test]
fn comic_script_casts_are_public_characters() {
    let w = load();
    let public: HashSet<&str> = w.characters.iter()
        .filter(|e| e.meta.visibility == site_gen::models::Visibility::Public)
        .map(|e| e.slug.as_str())
        .chain(w.enemies.iter().filter(|e| e.meta.visibility == site_gen::models::Visibility::Public).map(|e| e.slug.as_str()))
        .collect();
    let dir = repo_root().join("content/comics");
    let mut scripts = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") { continue; }
        let script: site_gen::models::ComicScript = yaml_serde::from_str(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for key in script.cast.keys() {
            let slug = script.character_slug(key);
            assert!(public.contains(slug), "{}: cast '{key}' credits '{slug}', which is not a public character", path.display());
        }
        scripts += 1;
    }
    assert!(scripts >= 3, "comic scripts vanished? ({scripts})");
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
        if let Some(l) = &f.leader {
            check(&e.slug, "leader", l);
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

/// The realm beyond the Mists is never named on the public site or in the
/// bot pack: the table learns it at the table. The names are rot13 here so
/// this file does not spell them either. Delete this test when the party
/// crosses over.
#[test]
fn the_realm_beyond_the_mists_is_never_named() {
    fn rot13(s: &str) -> String {
        s.chars().map(|c| match c {
            'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
            'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
            _ => c,
        }).collect()
    }
    let banned: Vec<String> = ["onebivn", "fgenuq", "gnebxxn", "eniraybsg"].iter().map(|w| rot13(w)).collect();
    let campaign_initials = "PbF";

    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(p);
            }
        }
    }
    let root = repo_root();
    let mut files = Vec::new();
    walk(&root.join("content"), &mut files);
    files.push(root.join("crates/flumph/content.json"));
    assert!(files.len() > 100, "the content tree should be here: {}", files.len());

    let initials = rot13(campaign_initials);
    let mut leaks = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let lower = text.to_lowercase();
        for w in &banned {
            if lower.contains(w.as_str()) {
                leaks.push(format!("{}: {}", f.display(), w));
            }
        }
        // The campaign's initials, as a standalone word (case-sensitive).
        if text.split(|c: char| !c.is_alphanumeric()).any(|t| t == initials) {
            leaks.push(format!("{}: initials", f.display()));
        }
    }
    assert!(leaks.is_empty(), "the Mists parted early:\n{}", leaks.join("\n"));
}

/// The same line, held across the whole repository: code, comments, docs,
/// scripts and file names, now that the players and their assistants work
/// here too. These are FNV-1a hashes of the words, so nothing in this file
/// spells them. If this fails, a word on the list is in the file it names:
/// take the word out, do not weaken the test.
#[test]
fn nor_is_it_named_anywhere_else_in_the_repository() {
    const UNSPOKEN: [u64; 5] = [0x2795ad806b00ee95, 0x2b2fa7d8d39885ef, 0xc32aaa699020dba2, 0xd4ba7af02c824ff6, 0x4444cc35d2961481];
    fn fnv(word: &str) -> u64 {
        word.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let skip = ["target", "node_modules", "dist-rusty", ".git", "cdk.out"];
    let mut read = 0;
    for entry in walkdir::WalkDir::new(&root).into_iter().filter_entry(|e| !skip.contains(&e.file_name().to_str().unwrap_or(""))) {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_file() { continue; }
        // File names count too.
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default().to_lowercase();
        read += 1;
        for word in name.split(|c: char| !c.is_alphabetic()).chain(text.split(|c: char| !c.is_alphabetic())) {
            assert!(word.is_empty() || !UNSPOKEN.contains(&fnv(word)), "{}: names what lies beyond the Mists", entry.path().display());
        }
    }
    assert!(read > 500, "the walk found only {read} files; is the root right?");
}

/// The keepalive workflow touches the build caches so they do not expire
/// between sessions, and it fails outright on a miss. Its keys are copies
/// of the deploy workflow's, and a copy drifts: the keepalive ran red for
/// weeks in 2026 after one side changed. Each cache's key must be
/// character-for-character the same in both files.
#[test]
fn the_keepalive_restores_the_caches_the_deploy_writes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let deploy = std::fs::read_to_string(root.join("deploy-afterdark.yml")).unwrap();
    let keepalive = std::fs::read_to_string(root.join("cache-keepalive.yml")).unwrap();
    for cache in ["bins", "lambda", "wasm"] {
        let key_in = |text: &str| -> Vec<String> {
            let mut found: Vec<String> = text.match_indices(&format!("{cache}-v")).filter_map(|(i, _)| {
                let rest = &text[i..];
                let end = rest.find("}}")?;
                rest[..end].contains("hashFiles(").then(|| rest[..end + 2].to_string())
            }).collect();
            found.sort();
            found.dedup();
            found
        };
        let (d, k) = (key_in(&deploy), key_in(&keepalive));
        assert_eq!(d.len(), 1, "the deploy workflow should define one {cache} key");
        assert_eq!(d, k, "the keepalive's {cache} key has drifted from the deploy's");
    }
    // The list of paths is part of a cache's identity too: the same key with
    // a shorter list is a miss. Every list of Lambda zips, in either file,
    // must name all three in the same order.
    for (name, text) in [("deploy-afterdark.yml", &deploy), ("cache-keepalive.yml", &keepalive)] {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let mut lists = 0;
        for (i, line) in lines.iter().enumerate() {
            if *line == "target/lambda/l42-token-handler/bootstrap.zip" {
                lists += 1;
                assert_eq!(lines.get(i + 1), Some(&"target/lambda/api/bootstrap.zip"), "{name}:{}", i + 2);
                assert_eq!(lines.get(i + 2), Some(&"target/lambda/flumph/bootstrap.zip"), "{name}:{}: a Lambda zip list without the bot's", i + 3);
            }
        }
        assert!(lists >= 1, "{name} should list the Lambda zips");
    }
}

/// A newcomer's first act is to copy a template. Every template must parse
/// against today's schema as written: in 2026 all six had drifted, and each
/// failed the moment it was dropped into its folder.
#[test]
fn every_template_parses_as_written() {
    fn parses<T: serde::de::DeserializeOwned>(template: &str) {
        let src = repo_root().join("content/_templates").join(template);
        let dir = std::env::temp_dir().join(format!("afterdark-template-{}-{}", std::process::id(), template.replace('.', "-")));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&src, dir.join("zz-template.md")).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
        let loaded = load_collection::<T>(&dir);
        std::fs::remove_dir_all(&dir).ok();
        let entries = loaded.unwrap_or_else(|e| panic!("content/_templates/{template} no longer matches its schema: {e}"));
        assert_eq!(entries.len(), 1, "{template} should load as one entry");
    }
    parses::<Character>("character-pc.md");
    parses::<Character>("character-npc.md");
    parses::<Enemy>("enemy.md");
    parses::<Item>("item.md");
    parses::<Location>("location.md");
    parses::<Faction>("faction.md");
}
