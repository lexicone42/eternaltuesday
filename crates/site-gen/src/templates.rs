//! Maud templates — typed ports of the Astro pages.
//!
//! Every field access below is checked by rustc against models.rs. The CSS is
//! the Astro site's design system: theme tokens are read from the Astro app's
//! stylesheet at build time (one source of truth), page styles live in
//! assets/site.css (the union of the .astro scoped styles, deduped).

use crate::content::Entry;
use crate::models::{Character, CharacterSubtype, Faction, Location, Status};
use maud::{DOCTYPE, Markup, PreEscaped, html};
use std::collections::HashMap;

pub const SITE_CSS: &str = include_str!("../assets/site.css");
const EGG_JS: &str = include_str!("../assets/egg.js");
const FLUMPH_CSS: &str = include_str!("../assets/flumph.css");
const FLUMPH_JS: &str = include_str!("../assets/flumph.js");

/// slug -> (display name, path) for cross-entity links.
pub type Lookup = HashMap<String, (String, String)>;

fn sigil(name: &str) -> String {
    let n = name.strip_prefix("The ").unwrap_or(name);
    n.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

/// Base layout: the port of BaseLayout.astro.
pub fn base(title: &str, description: &str, body: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) }
                meta name="description" content=(description);
                meta name="theme-color" content="#07070c";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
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
pub fn index_page(pcs: &[&Entry<Character>]) -> Markup {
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
                    @for e in pcs {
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
            }
            footer class="land-foot" {
                p class="foot__line" { "The tale begins soon." }
                p class="foot__mark" {
                    a class="foot__link" href="/music" { "music" }
                    " · " a class="foot__link" href="/reference" { "reference" }
                    " · " span { "MMXXVI · forged in Rust" }
                }
            }
        }
    };
    base(
        "The Afterdark · Eternal Tuesday",
        "Ondergang — the first campaign of Eternal Tuesday. Five souls walk out past the last of the light.",
        body,
    )
}

/// A character page — port of characters/[slug].astro (sheet summary, not the
/// full mechanical suite; that ports after player sheets stabilize).
pub fn character_page(entry: &Entry<Character>, lookup: &Lookup) -> Markup {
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
                div class="ehead__portrait" data-egg=[c.egg.as_deref()] {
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

            @if let Some(scores) = &c.ability_scores {
                section class="sheet-summary" {
                    div class="abilities" {
                        @for (label, v) in [("STR", scores.str), ("DEX", scores.dex), ("CON", scores.con),
                                            ("INT", scores.int), ("WIS", scores.wis), ("CHA", scores.cha)] {
                            div class="ability" {
                                span class="ability__label" { (label) }
                                span class="ability__score" { @if let Some(v) = v { (v) } @else { "—" } }
                            }
                        }
                    }
                    @if let Some(combat) = &c.combat {
                        div class="vitals" {
                            @if let Some(ac) = combat.ac { div class="vital" { span class="vital__k" { "AC" } span class="vital__v" { (ac) } } }
                            @if let (Some(hp), Some(max)) = (combat.hp, combat.max_hp) {
                                div class="vital" { span class="vital__k" { "HP" } span class="vital__v" { (hp) "/" (max) } }
                            }
                            @if let Some(s) = combat.speed { div class="vital" { span class="vital__k" { "Speed" } span class="vital__v" { (s) " ft" } } }
                            @if let Some(pb) = combat.proficiency_bonus { div class="vital" { span class="vital__k" { "Prof" } span class="vital__v" { "+" (pb) } } }
                        }
                    }
                    p class="sheet-note" { "Full sheet on the main site — the Rust port renders the summary for now." }
                }
            } @else {
                p class="pending" { "The sheet is not yet unsealed. Check back as the campaign unfolds." }
            }

            div class="prose" { (PreEscaped(&entry.body_html)) }

            @if !c.relationships.is_empty() {
                aside class="rels" {
                    h2 class="rels__title" { "Kin & Bonds" }
                    ul class="rels__list" {
                        @for rel in &c.relationships {
                            li class="rel" {
                                span class="rel__type" { (rel.kind) }
                                @if let Some((name, path)) = lookup.get(&rel.entity) {
                                    a class="rel__ent" href=(path) { (name) }
                                } @else {
                                    span class="rel__ent" { (rel.entity) }
                                }
                                @if let Some(n) = &rel.note { span class="rel__note" { (n) } }
                            }
                        }
                    }
                }
            }
            footer class="efoot" { a class="back" href="/" { "\u{2190} back to the party" } }
        }
        @if let Some(egg) = &c.egg {
            audio id="egg-audio" src=(egg) preload="none" {}
            script { (PreEscaped(EGG_JS)) }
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
    details: &[(&str, Option<String>)],
    tags: &[String],
    body_html: &str,
) -> Markup {
    let shown: Vec<(&str, &String)> = details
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

pub fn location_page(entry: &Entry<Location>) -> Markup {
    let l = &entry.meta;
    entity_page(
        &l.name,
        "Location",
        &l.subtype,
        l.status,
        l.description.as_deref(),
        &[
            ("Terrain", l.terrain.clone()),
            ("Climate", l.climate.clone()),
            ("Population", l.population.clone()),
            ("Controlled by", l.controlled_by.clone()),
        ],
        &l.tags,
        &entry.body_html,
    )
}

pub fn faction_page(entry: &Entry<Faction>) -> Markup {
    let f = &entry.meta;
    entity_page(
        &f.name,
        "Faction",
        &f.subtype,
        f.status,
        f.description.as_deref(),
        &[
            ("Leader", f.leader.clone()),
            ("Headquarters", f.headquarters.clone()),
            ("Motto", f.motto.clone()),
        ],
        &f.tags,
        &entry.body_html,
    )
}

/// Reference page — port of reference.astro (codex + cast + hidden flumph door).
pub fn reference_page(
    pcs: &[&Entry<Character>],
    npcs: &[&Entry<Character>],
    locations: &[Entry<Location>],
    factions: &[Entry<Faction>],
    spell_count: usize,
    glossary_count: usize,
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
                    div class="card-flat" {
                        span class="card__count" { (spell_count) }
                        span class="card__title" { "Spellbook" }
                        span class="card__blurb" { "Every SRD spell — porting to Rust next." }
                    }
                    div class="card-flat" {
                        span class="card__count" { (glossary_count) }
                        span class="card__title" { "Rules Glossary" }
                        span class="card__blurb" { "Conditions, actions, and rules terms — porting next." }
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
                }
                p class="note" { "The codex fills in as the chronicle is written." }
            }
            footer class="pfoot" {
                a class="back" href="/" { "\u{2190} back to the party" }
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

/// Music page — port of music.astro, track list derived from character eggs.
pub fn music_page(characters: &[Entry<Character>]) -> Markup {
    let by_slug: HashMap<&str, &Character> =
        characters.iter().map(|e| (e.slug.as_str(), &e.meta)).collect();
    let credit = |slug: &str| -> (String, String) {
        by_slug
            .get(slug)
            .map(|c| (c.name.clone(), format!("/characters/{slug}")))
            .unwrap_or_else(|| (slug.to_string(), format!("/characters/{slug}")))
    };

    struct Track {
        title: &'static str,
        src: &'static str,
        credits: Vec<(String, String)>,
        gloss: Option<&'static str>,
        page: Option<String>,
    }
    let party = [
        Track { title: "Doom and Gloom", src: "/audio/doom-and-gloom.mp3", credits: vec![credit("doom"), credit("gloomy")], gloss: Some("the McGloomface brothers"), page: Some("/characters/doom".into()) },
        Track { title: "Night-Kin", src: "/audio/night-kin.mp3", credits: vec![credit("doom"), credit("gloomy")], gloss: Some("the kin, by night"), page: None },
        Track { title: "Mighty Grozz", src: "/audio/mighty-grozz.mp3", credits: vec![credit("grozz")], gloss: None, page: Some("/characters/grozz".into()) },
        Track { title: "Keep It Mellow", src: "/audio/keep-it-mellow.mp3", credits: vec![credit("hiram")], gloss: None, page: Some("/characters/hiram".into()) },
        Track { title: "Brother Radek", src: "/audio/brother-radek.mp3", credits: vec![credit("radek")], gloss: None, page: Some("/characters/radek".into()) },
    ];
    // One track per episode, as the tale is told.
    let chronicle = [
        Track { title: "Into the Dark", src: "/audio/into-the-dark.mp3", credits: vec![], gloss: Some("Episode I"), page: None },
    ];
    let afterdark = [
        Track { title: "Ondergang", src: "/audio/ondergang.mp3", credits: vec![], gloss: Some("the downfall"), page: None },
        Track { title: "Ondergang (Reprise)", src: "/audio/ondergang-reprise.mp3", credits: vec![], gloss: Some("and again"), page: None },
    ];
    let table = [
        Track { title: "It Is Tuesday", src: "/audio/eternal-tuesday.mp3", credits: vec![], gloss: Some("the anthem"), page: None },
    ];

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
            section class="section" {
                h2 class="section__title" { "The Party" }
                ul class="tracks" { @for t in &party { (track_li(t)) } }
            }
            section class="section" {
                h2 class="section__title" { "The Chronicle" }
                p class="lede" { "One track per episode, as the tale is told." }
                ul class="tracks" { @for t in &chronicle { (track_li(t)) } }
            }
            section class="section" {
                h2 class="section__title" { "The Afterdark" }
                p class="lede" { "The theme of the campaign itself. " em { "Ondergang" } " — the downfall." }
                ul class="tracks" { @for t in &afterdark { (track_li(t)) } }
            }
            section class="section" {
                h2 class="section__title" { "The Table" }
                ul class="tracks" { @for t in &table { (track_li(t)) } }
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

