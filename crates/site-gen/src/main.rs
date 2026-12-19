//! The Afterdark static site generator.
//!
//! Reads the SAME content directory as the Astro site (one source of truth,
//! two generators) and emits a static site to `dist-rusty/`.
//!
//! Usage: site-gen [--content DIR] [--public DIR] [--out DIR]

use site_gen::templates;
use site_gen::content::{Entry, load_collection};
use site_gen::models;
use site_gen::models::{Character, CharacterSubtype, ComicAppearance, ComicBook, ComicScript, Enemy, Faction, GlossaryTerm, Item, Location, MagicItem, Monster, SessionLog, Spell, Visibility};
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn arg(name: &str, default: &str) -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default))
}

fn write_page(out: &Path, route: &str, markup: maud::Markup) -> Result<(), Box<dyn Error>> {
    let dir = if route.is_empty() { out.to_path_buf() } else { out.join(route) };
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("index.html"), markup.into_string())?;
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<usize, Box<dyn Error>> {
    let mut n = 0;
    for entry in walkdir::WalkDir::new(from) {
        let entry = entry?;
        if entry.file_type().is_file() {
            let rel = entry.path().strip_prefix(from)?;
            let dest = to.join(rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &dest)?;
            n += 1;
        }
    }
    Ok(n)
}

fn main() -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    let content = arg("--content", "content");
    let public = arg("--public", "public");
    let out = arg("--out", "dist-rusty");

    // ---- Load + validate (any malformed frontmatter fails the build) ----
    // gm-only entities are dropped here, once, so nothing downstream — pages,
    // search index, cast strips, link lookup, music, the bot pack — can leak
    // one by forgetting a filter. (Enemies and items keep their full lists
    // for the same reason their pages never did: both are filtered below.)
    let mut characters: Vec<Entry<Character>> = load_collection(&content.join("characters"))?;
    characters.retain(|e| e.meta.visibility == Visibility::Public);
    let mut locations: Vec<Entry<Location>> = load_collection(&content.join("locations"))?;
    locations.retain(|e| e.meta.visibility == Visibility::Public);
    let mut factions: Vec<Entry<Faction>> = load_collection(&content.join("factions"))?;
    factions.retain(|e| e.meta.visibility == Visibility::Public);
    let mut spells: Vec<Entry<Spell>> = load_collection(&content.join("spells"))?;
    spells.sort_by(|a, b| a.meta.level.cmp(&b.meta.level).then(a.meta.name.cmp(&b.meta.name)));
    let sessions: Vec<Entry<SessionLog>> = load_collection(&content.join("sessions"))?;
    let mut glossary: Vec<Entry<GlossaryTerm>> = load_collection(&content.join("glossary"))?;
    glossary.sort_by(|a, b| a.meta.name.cmp(&b.meta.name));
    let mut monsters: Vec<Entry<Monster>> = load_collection(&content.join("monsters"))?;
    monsters.sort_by(|a, b| a.meta.name.cmp(&b.meta.name));
    let mut magic_items: Vec<Entry<MagicItem>> = load_collection(&content.join("magic-items"))?;
    magic_items.sort_by(|a, b| a.meta.name.cmp(&b.meta.name));
    // The chronicle's own foes and things (not the SRD bestiary/vault).
    // Only public ones get pages, search entries, or a place in a cast strip.
    let all_enemies: Vec<Entry<Enemy>> = load_collection(&content.join("enemies"))?;
    let enemies: Vec<&Entry<Enemy>> = all_enemies.iter().filter(|e| e.meta.visibility == Visibility::Public).collect();
    let all_items: Vec<Entry<Item>> = load_collection(&content.join("items"))?;
    let items: Vec<&Entry<Item>> = all_items.iter().filter(|e| e.meta.visibility == Visibility::Public).collect();

    let mut pcs: Vec<&Entry<Character>> = characters
        .iter()
        .filter(|e| e.meta.subtype == CharacterSubtype::Pc)
        .collect();
    pcs.sort_by(|a, b| a.meta.name.cmp(&b.meta.name));
    let mut npcs: Vec<&Entry<Character>> = characters
        .iter()
        .filter(|e| e.meta.subtype == CharacterSubtype::Npc)
        .collect();
    npcs.sort_by(|a, b| a.meta.name.cmp(&b.meta.name));

    // Cross-entity link lookup — PUBLIC entities only (see the loads above),
    // so a reference to a gm-only entity renders as a placeholder, never a name.
    let mut lookup = templates::Lookup::new();
    for e in &characters {
        lookup.insert(e.slug.clone(), (e.meta.name.clone(), format!("/characters/{}", e.slug)));
    }
    for e in &factions {
        lookup.insert(e.slug.clone(), (e.meta.name.clone(), format!("/factions/{}", e.slug)));
    }
    for e in &locations {
        lookup.insert(e.slug.clone(), (e.meta.name.clone(), format!("/locations/{}", e.slug)));
    }
    for e in &enemies {
        lookup.insert(e.slug.clone(), (e.meta.name.clone(), format!("/enemies/{}", e.slug)));
    }
    for e in &items {
        lookup.insert(e.slug.clone(), (e.meta.name.clone(), format!("/items/{}", e.slug)));
    }
    // Session slug -> (episode name, path), for "met in" / "found in" links.
    let session_lookup: templates::Lookup = sessions
        .iter()
        .map(|e| (e.slug.clone(), (e.meta.name.clone(), format!("/sessions/{}", e.slug))))
        .collect();

    // ---- Episode cast strips, derived from entity frontmatter ----
    // The DM's narrative is never edited to carry links; instead every entity
    // says which episodes it appeared in, and the episode page lists them.
    let mut cast: HashMap<String, Vec<templates::CastEntry>> = HashMap::new();
    {
        let mut add = |session: &Option<String>, name: &str, path: String, group: &'static str, note: Option<String>| {
            if let Some(sl) = session {
                let list = cast.entry(sl.clone()).or_default();
                if !list.iter().any(|c| c.path == path) {
                    list.push(templates::CastEntry { name: name.to_string(), path, group, note });
                }
            }
        };
        for e in &characters {
            let note = e.meta.race.clone().filter(|_| e.meta.subtype == CharacterSubtype::Npc);
            for s in [&e.meta.first_appearance, &e.meta.last_appearance] {
                add(s, &e.meta.name, format!("/characters/{}", e.slug), "Cast", note.clone());
            }
        }
        for e in &locations {
            for s in [&e.meta.first_appearance, &e.meta.last_appearance] {
                add(s, &e.meta.name, format!("/locations/{}", e.slug), "Places", Some(e.meta.subtype.replace('-', " ")));
            }
        }
        for e in &factions {
            for s in [&e.meta.first_appearance, &e.meta.last_appearance] {
                add(s, &e.meta.name, format!("/factions/{}", e.slug), "Cast", Some("faction".into()));
            }
        }
        for e in &enemies {
            let note = e.meta.defeats.iter().find_map(|d| d.method.clone());
            let mentions = e.meta.encounters.iter().cloned().map(Some)
                .chain([e.meta.first_appearance.clone(), e.meta.last_appearance.clone()]);
            for s in mentions {
                add(&s, &e.meta.name, format!("/enemies/{}", e.slug), "Foes", note.clone());
            }
        }
        // Bestiary monsters the episode names: a Foes entry each, beside
        // the named enemies.
        for s in &sessions {
            for slug in &s.meta.monsters {
                if let Some(m) = monsters.iter().find(|m| m.slug == *slug) {
                    add(&Some(s.slug.clone()), &m.meta.name, format!("/monsters/{}", m.slug), "Foes", Some(format!("{} {}", m.meta.size.to_lowercase(), m.meta.creature_type)));
                }
            }
        }
        for e in &items {
            let mentions = e.meta.ownership_history.iter().filter_map(|o| o.acquired_in.clone()).map(Some)
                .chain([e.meta.first_appearance.clone(), e.meta.last_appearance.clone()]);
            for s in mentions {
                add(&s, &e.meta.name, format!("/items/{}", e.slug), "Things", e.meta.description.clone().map(|d| d.chars().take(80).collect()));
            }
        }
    }
    for list in cast.values_mut() {
        list.sort_by(|a, b| a.name.cmp(&b.name));
    }
    // Spell display-name -> slug, for linking sheet spells into the spellbook.
    // Keyed by normalized name so DDB-imported straight apostrophes match the
    // SRD's curly ones (e.g. Hunter's Mark vs Hunter’s Mark).
    let spell_slugs: HashMap<String, String> = spells
        .iter()
        .map(|e| (site_gen::content::normalize_name(&e.meta.name), e.slug.clone()))
        .collect();
    // Glossary data-slug -> entry slug, for see-also links.
    let gloss_by_slug: HashMap<String, String> =
        glossary.iter().map(|e| (e.meta.slug.clone(), e.slug.clone())).collect();

    // ---- Search index (title/path/kind/text for every page) ----
    let mut search: Vec<templates::SearchEntry> = Vec::new();
    for e in &characters {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/characters/{}", e.slug), kind: "character", text: e.meta.description.clone().unwrap_or_default() });
    }
    for e in &locations {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/locations/{}", e.slug), kind: "location", text: e.meta.description.clone().unwrap_or_default() });
    }
    for e in &factions {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/factions/{}", e.slug), kind: "faction", text: e.meta.description.clone().unwrap_or_default() });
    }
    for e in &enemies {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/enemies/{}", e.slug), kind: "foe", text: e.meta.description.clone().unwrap_or_default() });
    }
    for e in &items {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/items/{}", e.slug), kind: "thing", text: e.meta.description.clone().unwrap_or_default() });
    }
    for e in &spells {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/spells/{}", e.slug), kind: "spell", text: format!("{} {} — {}", e.meta.level_label(), e.meta.school, e.meta.description.chars().take(140).collect::<String>()) });
    }
    for e in &glossary {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/glossary/{}", e.slug), kind: "rule", text: e.meta.description.chars().take(140).collect() });
    }
    for e in &monsters {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/monsters/{}", e.slug), kind: "monster", text: format!("CR {} {} · {} · AC {} HP {}", e.meta.cr, e.meta.creature_type, e.meta.size, e.meta.ac.unwrap_or(0), e.meta.hp) });
    }
    for e in &magic_items {
        search.push(templates::SearchEntry { title: e.meta.name.clone(), path: format!("/magic-items/{}", e.slug), kind: "magic item", text: format!("{} · {}", e.meta.rarity, e.meta.category) });
    }
    for (t, p, k, x) in [
        ("The Party", "/party", "page", "Roles, combos, tactics, and subclass paths."),
        ("Music", "/music", "page", "Character themes, the chronicle, the Ondergang, the anthem."),
        ("Reference", "/reference", "page", "The codex and the whole of the SRD."),
        ("The Flumph", "/flumph", "page", "Lawful good. Psychic. Deeply ugly. Capture contract available."),
        ("Interactive Sheet", "/sheet/", "page", "Radek, live — HP, slots, conditions, death saves. WASM."),
        ("The Darkness Clock", "/darkness/", "page", "Light is a resource: torches, oil, Dancing Lights — the page darkens as they burn."),
        ("The Table", "/table", "page", "Sign in — your character, your tools, the DM chair."),
    ] {
        search.push(templates::SearchEntry { title: t.into(), path: p.into(), kind: k, text: x.into() });
    }

    // ---- Character-state seed (initial live-table state per PC) ----
    // Written only when --seed-out is passed (the API bootstrap uses it);
    // never served, so it's not part of dist.
    if let Some(seed_path) = std::env::args().position(|a| a == "--seed-out").and_then(|i| std::env::args().nth(i + 1)) {
        let seed: Vec<sheet_model::SheetState> = pcs.iter().map(|e| {
            let c = &e.meta;
            let max_hp = c.combat.as_ref().and_then(|x| x.max_hp).unwrap_or(1);
            let mut st = sheet_model::SheetState::new(e.slug.clone(), c.name.clone(), max_hp);
            st.class_line = [c.race.clone(), c.class.clone(), c.level.map(|l| format!("Lvl {l}"))]
                .into_iter().flatten().collect::<Vec<_>>().join(" ");
            if let Some(sc) = &c.spellcasting {
                if let Some(p) = &sc.pact_slots {
                    st.pact = Some(sheet_model::PactSlots { level: p.level, total: p.total, expended: 0 });
                } else {
                    st.spell_slots = sc.spell_slots.iter()
                        .map(|s| sheet_model::SlotLevel { level: s.level, total: s.total, expended: 0 })
                        .collect();
                }
            }
            st.counters = c.counters.iter().map(|d| {
                // The darkness clock singleton is the party's burn authority;
                // a per-character copy would double-count with no writer link.
                let lower = d.name.to_lowercase();
                for banned in ["torch", "oil", "lamp"] {
                    assert!(!lower.contains(banned),
                        "{}: '{}' belongs to the darkness clock, not a character counter", e.slug, d.name);
                }
                sheet_model::Counter { name: d.name.trim().to_string(), max: d.max, used: 0, recharge: d.recharge }
            }).collect();
            st.away = c.status != site_gen::models::Status::Active;
            sheet_model::sync_legacy_mirror(&mut st);
            st
        }).collect();
        std::fs::write(&seed_path, serde_json::to_vec_pretty(&seed)?)?;
        eprintln!("wrote {} character seeds -> {}", seed.len(), seed_path);
    }

    // ---- Model sheets: the drawings every comic page is matched against ----
    // content/comics/sheets/<key>.webp (design), <key>-poses.webp, and outfit
    // variants <key>--<variant>[-poses].webp. Cast keys map to site slugs
    // through the scripts' `character:` lines.
    let mut cast_to_slug: HashMap<String, String> = HashMap::new();
    if let Ok(rd) = fs::read_dir(Path::new(&content).join("comics")) {
        for ent in rd.flatten() {
            let path = ent.path();
            if path.extension().and_then(|x| x.to_str()) != Some("yaml") { continue; }
            let Ok(raw) = fs::read_to_string(&path) else { continue };
            let Ok(script) = yaml_serde::from_str::<ComicScript>(&raw) else { continue };
            for key in script.cast.keys() { cast_to_slug.insert(key.clone(), script.character_slug(key).to_string()); }
        }
    }
    let sheets_dir = Path::new(&content).join("comics").join("sheets");
    let mut sheets_for: HashMap<String, Vec<models::ModelSheet>> = HashMap::new();
    if let Ok(rd) = fs::read_dir(&sheets_dir) {
        let mut files: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().map(String::from)).filter(|n| n.ends_with(".webp")).collect();
        files.sort();
        for name in files {
            let stem = name.trim_end_matches(".webp");
            let (stem, poses) = match stem.strip_suffix("-poses") { Some(st) => (st, true), None => (stem, false) };
            let (key, variant) = match stem.split_once("--") { Some((k, v)) => (k, Some(v.replace('-', " "))), None => (stem, None) };
            let slug = cast_to_slug.get(key).cloned().unwrap_or_else(|| key.to_string());
            sheets_for.entry(slug).or_default().push(models::ModelSheet { file: format!("/img/sheets/{name}"), poses, variant });
        }
    }
    // Design first, poses second, variants after, each with its poses.
    for v in sheets_for.values_mut() {
        v.sort_by_key(|m| (m.variant.clone().unwrap_or_default(), m.poses));
    }
    // The design turnaround; for a character who has only been drawn in
    // poses, that sheet (it sorts second, so the design wins when both exist).
    let design_url = |slug: &str| sheets_for.get(slug).and_then(|v| v.iter().find(|m| m.variant.is_none()))
        .map(|m| format!("https://ondergang.eternaltuesday.com{}", m.file));

    // ---- Bot content pack (crates/flumph) ----
    // Player-safe by construction: spells + glossary + PUBLIC entities, and
    // the named foes as a name and a look to draw from.
    // Monsters and magic items are deliberately absent — the table doesn't
    // get to scry the bestiary. Written only when --bot-content is passed.
    if let Some(bot_path) = std::env::args().position(|a| a == "--bot-content").and_then(|i| std::env::args().nth(i + 1)) {
        fn trunc(s: &str, n: usize) -> String {
            if s.chars().count() <= n { return s.to_string(); }
            let cut: String = s.chars().take(n).collect();
            format!("{}\u{2026}", cut.trim_end())
        }
        let pack = serde_json::json!({
            "spells": spells.iter().map(|e| serde_json::json!({
                "name": e.meta.name,
                "level": e.meta.level,
                "school": e.meta.school,
                "casting_time": e.meta.casting_time,
                "range": e.meta.range,
                "duration": e.meta.duration,
                "components": e.meta.components.join(", "),
                "concentration": e.meta.concentration,
                "ritual": e.meta.ritual,
                "summary": trunc(&e.meta.description, 350),
                "url": format!("https://ondergang.eternaltuesday.com/spells/{}", e.slug),
            })).collect::<Vec<_>>(),
            "glossary": glossary.iter().map(|e| serde_json::json!({
                "name": e.meta.name,
                "category": e.meta.category,
                "summary": trunc(&e.meta.description, 350),
                "url": format!("https://ondergang.eternaltuesday.com/glossary/{}", e.meta.slug),
            })).collect::<Vec<_>>(),
            // Storyboards for /comic: public recaps only, cast as names the
            // bot can ground on, in episode order.
            "comics": sessions.iter()
                .filter(|e| !e.meta.comic.is_empty())
                .map(|e| serde_json::json!({
                    "number": e.meta.number,
                    "name": e.meta.name,
                    "slug": e.slug,
                    "panels": e.meta.comic.iter().map(|p| serde_json::json!({
                        "scene": p.scene,
                        // `characters` is already the PUBLIC set: a slug that
                        // does not resolve is dropped, never echoed.
                        "cast": p.cast.iter().filter_map(|slug| characters.iter()
                            .find(|c| &c.slug == slug)
                            .map(|c| c.meta.name.clone())).collect::<Vec<_>>(),
                        "caption": p.caption,
                    })).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            "entities": characters.iter()
                .map(|e| serde_json::json!({
                    "name": e.meta.name, "kind": "character",
                    "summary": trunc(e.meta.description.as_deref().unwrap_or(""), 350),
                    "url": format!("https://ondergang.eternaltuesday.com/characters/{}", e.slug),
                    "portrait": e.meta.portrait.as_ref().map(|p| format!("https://ondergang.eternaltuesday.com{p}")),
                    "sheet": design_url(&e.slug),
                    "ddb_id": e.meta.ddb_id,
                    "appearance": e.meta.appearance,
                    // Outfit sheets from the comics, by name ("full plate").
                    "looks": sheets_for.get(&e.slug).into_iter().flatten()
                        .filter(|m| !m.poses)
                        .filter_map(|m| m.variant.as_ref().map(|v| serde_json::json!({
                            "name": v, "sheet": format!("https://ondergang.eternaltuesday.com{}", m.file),
                        }))).collect::<Vec<_>>(),
                    // Everyone at the table, for "the whole party".
                    "party": e.meta.subtype == CharacterSubtype::Pc && e.meta.status == models::Status::Active,
                    // Who travels with them: public characters tagged
                    // `companion` whose bonds point here (Ohm, to Ruby).
                    "companions": characters.iter()
                        .filter(|c| c.meta.tags.iter().any(|t| t == "companion") && c.meta.relationships.iter().any(|r| r.entity == e.slug))
                        .map(|c| c.meta.name.clone()).collect::<Vec<_>>(),
                }))
                .chain(factions.iter().map(|e| serde_json::json!({
                    "name": e.meta.name, "kind": "faction",
                    "summary": trunc(e.meta.description.as_deref().unwrap_or(""), 350),
                    "url": format!("https://ondergang.eternaltuesday.com/factions/{}", e.slug),
                })))
                .chain(locations.iter().map(|e| serde_json::json!({
                    "name": e.meta.name, "kind": "location",
                    "summary": trunc(e.meta.description.as_deref().unwrap_or(""), 350),
                    "url": format!("https://ondergang.eternaltuesday.com/locations/{}", e.slug),
                    "sheet": design_url(&e.slug),
                })))
                .collect::<Vec<_>>(),
            // The named foes the party has met, for the painter only: a
            // name, the look from their public page, and a sheet if one is
            // drawn. No numbers, and no unnamed creatures ("the hook
            // horror" is a kind of monster, and the bestiary stays shut).
            // The bot's lookups read `entities` and never this list.
            "foes": enemies.iter()
                .filter(|e| e.meta.subtype != "creature")
                .map(|e| serde_json::json!({
                    "name": e.meta.name, "kind": "enemy",
                    "summary": trunc(e.meta.description.as_deref().unwrap_or(""), 350),
                    "url": format!("https://ondergang.eternaltuesday.com/enemies/{}", e.slug),
                    "sheet": design_url(&e.slug),
                })).collect::<Vec<_>>(),
        });
        std::fs::write(&bot_path, serde_json::to_vec(&pack)?)?;
        eprintln!("bot content pack -> {bot_path}");
    }

    // ---- Render ----
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out)?;
    let mut pages = 0;

    // Comic books live beside their pages in public/comics/<slug>/; a book
    // with nothing drawn yet is no book.
    let mut books: HashMap<String, ComicBook> = sessions.iter().filter_map(|e| {
        let raw = fs::read(Path::new(&public).join("comics").join(&e.slug).join("book.json")).ok()?;
        let book: ComicBook = serde_json::from_slice(&raw).ok()?;
        (!book.drawn().is_empty()).then(|| (e.slug.clone(), book))
    }).collect();
    // A complete book gets its print files: the shop's reading-order PDF
    // with bleed and the home printer's letter digest, built from the
    // site's own pages; and, when print.json says they were uploaded, the
    // full-resolution pair on S3.
    for (slug, book) in books.iter_mut().filter(|(_, b)| b.complete()) {
        let dir = Path::new(&public).join("comics").join(slug);
        let Ok(raw) = fs::read(dir.join("book.json")) else { continue };
        let Ok(cb) = serde_json::from_slice::<comic::Book>(&raw) else { continue };
        let out_dir = out.join("comics").join(slug);
        fs::create_dir_all(&out_dir)?;
        let shop = comic::print::PrintOptions { reading: true, bleed: true, ..Default::default() };
        let digest = comic::print::PrintOptions { sheet: comic::print::Sheet::Letter, ..Default::default() };
        let mut files = models::PrintFiles::default();
        for (opts, name, path, mb) in [
            (shop, format!("{slug}-print.pdf"), &mut files.shop, &mut files.shop_mb),
            (digest, format!("{slug}-digest.pdf"), &mut files.digest, &mut files.digest_mb),
        ] {
            match comic::print::print_book(&dir, &cb, &opts) {
                Ok((bytes, _)) => {
                    *mb = (bytes.len() as u64).div_ceil(1 << 20);
                    fs::write(out_dir.join(&name), bytes)?;
                    *path = format!("/comics/{slug}/{name}");
                }
                Err(e) => eprintln!("{slug}: no print file: {e}"),
            }
        }
        if let Ok(raw) = fs::read(dir.join("print.json")) {
            match serde_json::from_slice::<models::HiResPrint>(&raw) {
                Ok(h) => files.hires = Some(h),
                Err(e) => eprintln!("{slug}: print.json: {e}"),
            }
        }
        if !files.shop.is_empty() { book.print = Some(files); }
    }
    let drawn_pages: usize = books.values().map(|b| b.drawn().len()).sum();
    let latest_session = sessions.iter().max_by_key(|e| e.meta.number);
    write_page(&out, "", templates::index_page(&pcs, latest_session, sessions.len(), drawn_pages, spells.len(), glossary.len()))?;
    pages += 1;

    // Comic appearances: every page a character is drawn on, from the
    // script's cast lists joined to the book's drawn pages.
    let mut drawn_in: HashMap<String, Vec<ComicAppearance>> = HashMap::new();
    for e in &sessions {
        let script_path = Path::new(&content).join("comics").join(format!("{}.yaml", e.slug));
        let book_path = Path::new(&public).join("comics").join(&e.slug).join("book.json");
        let (Ok(script_raw), Ok(book_raw)) = (fs::read_to_string(&script_path), fs::read(&book_path)) else { continue };
        let script: ComicScript = yaml_serde::from_str(&script_raw).map_err(|err| format!("{}: {err}", script_path.display()))?;
        let book: ComicBook = serde_json::from_slice(&book_raw)?;
        let drawn = book.drawn();
        for (i, cast) in script.cast_by_page().into_iter().enumerate() {
            let Some(page) = book.pages.get(i).filter(|p| p.drawn) else { continue };
            let Some(pos) = drawn.iter().position(|p| p.file == page.file) else { continue };
            for slug in cast {
                drawn_in.entry(slug).or_default().push(ComicAppearance {
                    session_slug: e.slug.clone(), session_name: e.meta.name.clone(),
                    title: book.title.clone(), issue: book.issue, page: pos + 1,
                    cover: page.cover, file: page.file.clone(), alt: page.text.join(" / "),
                });
            }
        }
    }
    for list in drawn_in.values_mut() {
        list.sort_by_key(|a| (a.session_slug.clone(), a.page));
    }
    // Whoever no page's cast names (a place, a baby, a thing in the cellar)
    // still gets the book of the episode it appeared in, by its cover.
    let covers: HashMap<String, ComicAppearance> = sessions.iter().filter_map(|e| {
        let raw = fs::read(Path::new(&public).join("comics").join(&e.slug).join("book.json")).ok()?;
        let book: ComicBook = serde_json::from_slice(&raw).ok()?;
        let pos = book.drawn().iter().position(|p| p.cover)?;
        let page = book.drawn()[pos];
        Some((e.slug.clone(), ComicAppearance {
            session_slug: e.slug.clone(), session_name: e.meta.name.clone(),
            title: book.title.clone(), issue: book.issue, page: pos + 1,
            cover: true, file: page.file.clone(), alt: page.text.join(" / "),
        }))
    }).collect();
    let mut book_of = |slug: &str, first: &Option<String>, last: &Option<String>| {
        if drawn_in.contains_key(slug) { return; }
        let mut list: Vec<ComicAppearance> = vec![];
        for s in [first, last].into_iter().flatten() {
            if let Some(c) = covers.get(s).filter(|c| !list.iter().any(|a| a.session_slug == c.session_slug)) { list.push(c.clone()); }
        }
        if !list.is_empty() { drawn_in.insert(slug.to_string(), list); }
    };
    for e in &characters { book_of(&e.slug, &e.meta.first_appearance, &e.meta.last_appearance); }
    for e in &locations { book_of(&e.slug, &e.meta.first_appearance, &e.meta.last_appearance); }
    for e in &enemies { book_of(&e.slug, &e.meta.first_appearance, &e.meta.last_appearance); }
    for e in &characters {
        let drawn = drawn_in.get(&e.slug).map(Vec::as_slice).unwrap_or(&[]);
        let sheets = sheets_for.get(&e.slug).map(Vec::as_slice).unwrap_or(&[]);
        write_page(&out, &format!("characters/{}", e.slug), templates::character_page(e, &lookup, &spell_slugs, drawn, sheets))?;
        pages += 1;
    }
    for e in &locations {
        let sheets = sheets_for.get(&e.slug).map(Vec::as_slice).unwrap_or(&[]);
        write_page(&out, &format!("locations/{}", e.slug), templates::location_page(e, &lookup, drawn_in.get(&e.slug).map(Vec::as_slice).unwrap_or(&[]), sheets))?;
        pages += 1;
    }
    for e in &factions {
        write_page(&out, &format!("factions/{}", e.slug), templates::faction_page(e, &lookup))?;
        pages += 1;
    }
    for e in &enemies {
        let drawn = drawn_in.get(&e.slug).map(Vec::as_slice).unwrap_or(&[]);
        let sheets = sheets_for.get(&e.slug).map(Vec::as_slice).unwrap_or(&[]);
        write_page(&out, &format!("enemies/{}", e.slug), templates::enemy_page(e, &lookup, &session_lookup, drawn, sheets))?;
        pages += 1;
    }
    // The gallery of every model sheet, by character, in roster order.
    {
        let mut gallery: Vec<(String, String, Vec<models::ModelSheet>)> = vec![];
        for e in &characters {
            if let Some(v) = sheets_for.get(&e.slug) { gallery.push((e.meta.name.clone(), format!("/characters/{}", e.slug), v.clone())); }
        }
        for e in &enemies {
            if let Some(v) = sheets_for.get(&e.slug) { gallery.push((e.meta.name.clone(), format!("/enemies/{}", e.slug), v.clone())); }
        }
        for e in &locations {
            if let Some(v) = sheets_for.get(&e.slug) { gallery.push((e.meta.name.clone(), format!("/locations/{}", e.slug), v.clone())); }
        }
        write_page(&out, "sheets", templates::sheets_page(&gallery))?;
        pages += 1;
    }
    for e in &items {
        write_page(&out, &format!("items/{}", e.slug), templates::item_page(e, &lookup, &session_lookup))?;
        pages += 1;
    }
    for e in &spells {
        write_page(&out, &format!("spells/{}", e.slug), templates::spell_page(e))?;
        pages += 1;
    }
    for e in &glossary {
        write_page(&out, &format!("glossary/{}", e.slug), templates::glossary_page(e, &gloss_by_slug))?;
        pages += 1;
    }
    for e in &monsters {
        write_page(&out, &format!("monsters/{}", e.slug), templates::monster_page(e))?;
        pages += 1;
    }
    for e in &magic_items {
        write_page(&out, &format!("magic-items/{}", e.slug), templates::magic_item_page(e))?;
        pages += 1;
    }
    write_page(&out, "monsters", templates::monsters_index(&monsters))?;
    write_page(&out, "magic-items", templates::magic_items_index(&magic_items))?;
    pages += 2;
    write_page(&out, "spells", templates::spells_index(&spells))?;
    write_page(&out, "glossary", templates::glossary_index(&glossary))?;
    write_page(&out, "party", templates::party_page(&pcs))?;
    write_page(&out, "eternal-tuesday", templates::tuesday_page())?;
    write_page(&out, "grand-slime", templates::slime_page())?;
    write_page(&out, "mcgloomface", templates::mcgloomface_page())?;
    write_page(&out, "scribe", templates::scribe_page())?;
    write_page(&out, "search", templates::search_page(search.len()))?;
    write_page(&out, "login", templates::login_page())?;
    write_page(&out, "table", templates::table_page(search.len()))?;
    write_page(&out, "settings/passkeys", templates::passkeys_page())?;
    write_page(&out, "dm", templates::dm_page())?;
    write_page(&out, "screen", templates::screen_page())?;
    write_page(&out, "dreams", templates::dreams_page())?;
    write_page(&out, "sessions", templates::sessions_index(&sessions, &books))?;
    for e in &sessions {
        let strip = cast.get(&e.slug).map(Vec::as_slice).unwrap_or(&[]);
        let book = books.get(&e.slug);
        write_page(&out, &format!("sessions/{}", e.slug), templates::session_page(e, strip, book))?;
        pages += 1;
        if let Some(book) = book {
            write_page(&out, &format!("sessions/{}/comic", e.slug), templates::comic_page(e, book))?;
            pages += 1;
        }
    }
    write_glance_content(&out, &pcs, &spells)?;
    pages += 12;
    fs::write(out.join("search-index.json"), serde_json::to_vec(&search)?)?;

    let spell_count = spells.len();
    let glossary_count = glossary.len();
    let music_count = templates::music_sections(&characters).iter().map(|s| s.tracks.len()).sum();

    write_page(
        &out,
        "reference",
        templates::reference_page(&pcs, &npcs, &locations, &factions, &enemies, &items, spell_count, glossary_count, monsters.len(), magic_items.len(), music_count),
    )?;
    pages += 1;
    write_page(&out, "reference/artificer", templates::artificer_primer_page())?;
    pages += 1;
    write_page(&out, "music", templates::music_page(&characters))?;
    pages += 1;
    write_page(&out, "flumph", templates::flumph_page())?;
    pages += 1;
    // Flat 404.html — CloudFront's custom error responsePagePath.
    fs::write(out.join("404.html"), templates::not_found_page().into_string())?;
    pages += 1;

    // ---- Assets ----
    let css_dir = out.join("css");
    fs::create_dir_all(&css_dir)?;
    fs::write(css_dir.join("theme.css"), templates::THEME_CSS)?;
    fs::write(css_dir.join("site.css"), templates::SITE_CSS)?;
    let mut assets = copy_tree(&public, &out)?;
    if sheets_dir.exists() { assets += copy_tree(&sheets_dir, &out.join("img").join("sheets"))?; }

    println!(
        "built {pages} pages + {assets} assets -> {} in {:.0?} ({} characters, {} locations, {} factions, {spell_count} spells, {glossary_count} glossary, {} monsters, {} magic items)",
        out.display(),
        started.elapsed(),
        characters.len(),
        locations.len(),
        factions.len(),
        monsters.len(),
        magic_items.len(),
    );
    Ok(())
}

/// Epoch seconds -> "YYYY-MM-DD" (Howard Hinnant's civil-date algorithm).
fn build_date() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs / 86_400 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// The glance card: per-PC combat-reference JSON emitted into the site
/// (docs/design-sheets-v2.md wave b). Static by design — regenerates on every
/// deploy, cacheable offline, no wire or seed coupling.
fn write_glance_content(
    out: &std::path::Path,
    pcs: &[&Entry<Character>],
    spellbook: &[Entry<Spell>],
) -> Result<(), Box<dyn std::error::Error>> {
    // Spell-name -> mini card, joined from the site's own spellbook so the
    // sheet can answer "what does Hex do again?" without a page hop.
    // Same normaliser as the spellbook links, so SRD renames (Tasha's
    // Hideous Laughter -> Hideous Laughter) resolve here too.
    let norm = |s: &str| site_gen::content::normalize_name(s).to_lowercase();
    let by_name: std::collections::HashMap<String, &Entry<Spell>> =
        spellbook.iter().map(|e| (norm(&e.meta.name), e)).collect();
    let mini = |name: &str| -> serde_json::Value {
        match by_name.get(&norm(name)) {
            Some(e) => {
                let sp = &e.meta;
                let mut summary: String = sp.description.chars().take(160).collect();
                if sp.description.chars().count() > 160 { summary.push('\u{2026}'); }
                serde_json::json!({
                    "name": sp.name, "level": sp.level, "school": sp.school,
                    "time": sp.casting_time, "range": sp.range, "duration": sp.duration,
                    "concentration": sp.concentration, "ritual": sp.ritual,
                    "slug": e.slug, "summary": summary,
                })
            }
            None => serde_json::json!({ "name": name }),
        }
    };
    let dir = out.join("sheet-content");
    std::fs::create_dir_all(&dir)?;
    let stamp = build_date();
    let modifier = |score: Option<u8>| score.map(|s| (s as i64 - 10).div_euclid(2));
    let mut slugs: Vec<&str> = Vec::new();

    for e in pcs {
        let c = &e.meta;
        let Some(ab) = &c.ability_scores else { continue };
        slugs.push(&e.slug);
        let prof = c.combat.as_ref().and_then(|x| x.proficiency_bonus).unwrap_or(2) as i64;
        let abilities: Vec<serde_json::Value> = [
            ("STR", ab.str), ("DEX", ab.dex), ("CON", ab.con),
            ("INT", ab.int), ("WIS", ab.wis), ("CHA", ab.cha),
        ].iter().map(|(k, v)| serde_json::json!({
            "key": k, "score": v, "mod": modifier(*v),
        })).collect();
        let saves: Vec<serde_json::Value> = {
            let st = c.saving_throws.clone().unwrap_or_default();
            [
                ("STR", ab.str, st.str), ("DEX", ab.dex, st.dex), ("CON", ab.con, st.con),
                ("INT", ab.int, st.int), ("WIS", ab.wis, st.wis), ("CHA", ab.cha, st.cha),
            ].iter().map(|(k, score, p)| serde_json::json!({
                "key": k,
                "bonus": modifier(*score).map(|m| m + if *p { prof } else { 0 }),
                "proficient": p,
            })).collect()
        };
        let class_line = [c.race.clone(), c.class.clone(), c.level.map(|l| format!("Lvl {l}"))]
            .into_iter().flatten().collect::<Vec<_>>().join(" ");
        let glance = serde_json::json!({
            "slug": e.slug,
            "name": c.name,
            "class_line": class_line,
            "ac": c.combat.as_ref().and_then(|x| x.ac),
            "speed": c.combat.as_ref().and_then(|x| x.speed),
            "initiative": c.combat.as_ref().and_then(|x| x.initiative),
            "proficiency": prof,
            "hit_dice": c.combat.as_ref().and_then(|x| x.hit_dice.clone()),
            "abilities": abilities,
            "saves": saves,
            "skills": c.skills.iter().map(|s| serde_json::json!({
                "name": s.name, "bonus": s.bonus, "expertise": s.expertise,
            })).collect::<Vec<_>>(),
            "attacks": c.attacks.iter().map(|a| serde_json::json!({
                "name": a.name, "bonus": a.bonus, "damage": a.damage,
            })).collect::<Vec<_>>(),
            "passive_perception": c.senses.as_ref().and_then(|s| s.passive_perception),
            "darkvision": c.senses.as_ref().and_then(|s| s.darkvision),
            "spell": c.spellcasting.as_ref().map(|sc| serde_json::json!({
                "ability": sc.ability,
                "dc": sc.spell_save_dc,
                "attack": sc.spell_attack_bonus,
                "cantrips": sc.cantrips.iter().map(|n| mini(n)).collect::<Vec<_>>(),
                "prepared": sc.prepared_spells.iter().map(|n| mini(n)).collect::<Vec<_>>(),
                "known": sc.known_spells.iter().map(|n| mini(n)).collect::<Vec<_>>(),
            })),
            "coin": c.equipment.as_ref().map(|eq| {
                let cur = eq.currency.clone().unwrap_or_default();
                serde_json::json!({ "pp": cur.pp, "gp": cur.gp, "sp": cur.sp, "cp": cur.cp })
            }),
            "gear": c.equipment.as_ref().map(|eq| eq.mundane.iter().map(|i| serde_json::json!({
                "name": i.name, "qty": i.quantity,
            })).collect::<Vec<_>>()).unwrap_or_default(),
            "imported": stamp,
        });
        std::fs::write(dir.join(format!("{}.json", e.slug)), serde_json::to_vec(&glance)?)?;
    }
    std::fs::write(dir.join("index.json"), serde_json::to_vec(&slugs)?)?;
    eprintln!("glance content -> {} sheets", slugs.len());
    Ok(())
}
