//! flumph — the Afterdark's Discord familiar.
//!
//! A serverless Discord bot via the INTERACTIONS ENDPOINT model: Discord
//! POSTs slash-command payloads to this Lambda's Function URL; we verify the
//! ed25519 signature and answer from content BAKED INTO THE BINARY at build
//! time (crates/flumph/content.json, emitted by `site-gen --bot-content`).
//! No gateway connection, no idle cost, no runtime content fetch.
//!
//! Player-safe by construction: the pack holds spells, glossary, and PUBLIC
//! entities only. Monsters never enter this binary — the table does not get
//! to scry the bestiary. (A DM-only DM-channel mode can come later.)
//!
//! Commands: /spell <name> · /lore <term> · /entity <name>
//!
//! Local mode: `flumph register --app-id <id> --bot-token <token>` PUTs the
//! command definitions to Discord (global commands; ~1h to propagate).

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use lambda_http::{Body, Error, Request, Response};
use serde_json::{Value, json};

const CONTENT: &str = include_str!("../content.json");

fn content() -> &'static Value {
    use std::sync::OnceLock;
    static PACK: OnceLock<Value> = OnceLock::new();
    PACK.get_or_init(|| serde_json::from_str(CONTENT).expect("baked content.json"))
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("register") {
        return register(&args).await;
    }
    lambda_http::run(lambda_http::service_fn(handle)).await
}

// ---------- the Lambda handler ----------

async fn handle(req: Request) -> Result<Response<Body>, Error> {
    let body = match req.body() {
        Body::Text(t) => t.as_bytes().to_vec(),
        Body::Binary(b) => b.clone(),
        Body::Empty => Vec::new(),
    };

    if !verify_signature(&req, &body) {
        return respond(401, json!({"error": "invalid request signature"}));
    }

    let interaction: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return respond(400, json!({"error": "bad payload"})),
    };
    // Log the diagnostic subset ONLY: the raw payload carries the interaction
    // token (15-minute follow-up credential) and user profile data — neither
    // belongs in CloudWatch.
    eprintln!(
        "interaction in: type={} cmd={} options={} install={}",
        interaction["type"], interaction["data"]["name"], interaction["data"]["options"], interaction["authorizing_integration_owners"]
    );

    match interaction["type"].as_u64() {
        // PING -> PONG (Discord's endpoint validation)
        Some(1) => respond(200, json!({"type": 1})),
        // APPLICATION_COMMAND
        Some(2) => {
            let name = interaction["data"]["name"].as_str().unwrap_or("");
            let query = interaction["data"]["options"][0]["value"].as_str().unwrap_or("").trim();
            let rich = guild_context(&interaction);
            let reply = match name {
                "spell" => spell_reply(query, rich),
                "lore" => lore_reply(query, rich),
                "entity" => entity_reply(query, rich),
                _ => json!({"content": "The flumph tilts, puzzled. Unknown command."}),
            };
            respond(200, json!({"type": 4, "data": reply}))
        }
        // MESSAGE_COMPONENT: a did-you-mean button was clicked; custom_id
        // is "<kind>|<exact name>" and the reply posts the full card.
        Some(3) => {
            let cid = interaction["data"]["custom_id"].as_str().unwrap_or("");
            let rich = guild_context(&interaction);
            let reply = match cid.split_once('|') {
                Some(("s", n)) => spell_reply(n, rich),
                Some(("l", n)) => lore_reply(n, rich),
                Some(("e", n)) => entity_reply(n, rich),
                _ => json!({"content": "The flumph blinks at the unfamiliar button.", "flags": 64}),
            };
            respond(200, json!({"type": 4, "data": reply}))
        }
        // APPLICATION_COMMAND_AUTOCOMPLETE: suggest as they type.
        Some(4) => {
            let name = interaction["data"]["name"].as_str().unwrap_or("");
            let query = focused_value(&interaction);
            let items = match name {
                "spell" => content()["spells"].as_array().unwrap(),
                "lore" => content()["glossary"].as_array().unwrap(),
                "entity" => content()["entities"].as_array().unwrap(),
                _ => return respond(200, json!({"type": 8, "data": {"choices": []}})),
            };
            let choices: Vec<Value> = suggest(items, query, 25)
                .into_iter()
                .map(|n| json!({"name": n, "value": n}))
                .collect();
            respond(200, json!({"type": 8, "data": {"choices": choices}}))
        }
        _ => respond(200, json!({"type": 4, "data": {"content": "The flumph pulses politely but cannot parse that."}})),
    }
}

/// True when the interaction arrives via the GUILD install (key "0"):
/// rich embeds render there. User-install context ("1" only) suppresses
/// embeds into empty messages — those get the markdown card.
fn guild_context(interaction: &Value) -> bool {
    // Post-mortem: the "embeds render empty" saga was the OBSERVER's Discord
    // client setting (Chat -> "Embeds and link previews" off) — embeds were
    // fine the whole time. The two-tier renderer stays because it costs
    // nothing: rich embeds in guild context when FLUMPH_RICH_EMBEDS is set
    // (it is, in prod), markdown elsewhere. If a blank-render report ever
    // comes in again: check the REPORTER's client settings and a second
    // client before touching the server.
    std::env::var("FLUMPH_RICH_EMBEDS").is_ok()
        && interaction["authorizing_integration_owners"].get("0").is_some()
}

/// The option currently being typed (focused) in an autocomplete interaction.
fn focused_value(interaction: &Value) -> &str {
    interaction["data"]["options"]
        .as_array()
        .and_then(|opts| {
            opts.iter()
                .find(|o| o["focused"].as_bool().unwrap_or(false))
                .or_else(|| opts.first())
        })
        .and_then(|o| o["value"].as_str())
        .unwrap_or("")
        .trim()
}

/// Discord requires ed25519 over (timestamp || raw body) against the app's
/// public key. Reject anything else BEFORE parsing.
fn verify_signature(req: &Request, body: &[u8]) -> bool {
    let key_hex = match std::env::var("DISCORD_PUBLIC_KEY") {
        Ok(k) => k,
        Err(_) => return false,
    };
    let (Some(sig), Some(ts)) = (
        req.headers().get("x-signature-ed25519").and_then(|v| v.to_str().ok()),
        req.headers().get("x-signature-timestamp").and_then(|v| v.to_str().ok()),
    ) else {
        return false;
    };
    let Ok(key_bytes) = hex::decode(&key_hex) else { return false };
    let Ok(key_arr) = <[u8; 32]>::try_from(key_bytes.as_slice()) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&key_arr) else { return false };
    let Ok(sig_bytes) = hex::decode(sig) else { return false };
    let Ok(sig_arr) = <[u8; 64]>::try_from(sig_bytes.as_slice()) else { return false };
    let mut msg = ts.as_bytes().to_vec();
    msg.extend_from_slice(body);
    key.verify(&msg, &Signature::from_bytes(&sig_arr)).is_ok()
}

fn respond(status: u16, body: Value) -> Result<Response<Body>, Error> {
    eprintln!("response out ({status}): {body}");
    Ok(Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .body(Body::Text(body.to_string()))?)
}

// ---------- lookup + fuzzy matching ----------

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Exact -> prefix -> contains; ties broken by shortest name. Returns the
/// match plus up to three "did you mean" alternatives.
fn find<'a>(items: &'a [Value], query: &str) -> (Option<&'a Value>, Vec<&'a str>) {
    let q = norm(query);
    if q.is_empty() {
        return (None, vec![]);
    }
    let mut exact = None;
    let mut prefix: Vec<&Value> = vec![];
    let mut contains: Vec<&Value> = vec![];
    for it in items {
        let name = norm(it["name"].as_str().unwrap_or(""));
        if name == q {
            exact = Some(it);
        } else if name.starts_with(&q) {
            prefix.push(it);
        } else if name.contains(&q) {
            contains.push(it);
        }
    }
    let by_len = |a: &&Value, b: &&Value| {
        a["name"].as_str().unwrap_or("").len().cmp(&b["name"].as_str().unwrap_or("").len())
    };
    prefix.sort_by(by_len);
    contains.sort_by(by_len);
    let hit = exact.or_else(|| prefix.first().copied()).or_else(|| contains.first().copied());
    let alts: Vec<&str> = prefix.iter().chain(contains.iter())
        .filter(|v| !std::ptr::eq(**v, hit.unwrap_or(&Value::Null)))
        .filter_map(|v| v["name"].as_str())
        .take(3)
        .collect();
    (hit, alts)
}

/// Ranked name suggestions for autocomplete: exact, then prefix, then
/// contains — shortest first within each band. Empty query lists the start.
fn suggest<'a>(items: &'a [Value], query: &str, n: usize) -> Vec<&'a str> {
    let q = norm(query);
    let mut exact: Vec<&Value> = vec![];
    let mut prefix: Vec<&Value> = vec![];
    let mut contains: Vec<&Value> = vec![];
    for it in items {
        let name = norm(it["name"].as_str().unwrap_or(""));
        if q.is_empty() || name == q {
            exact.push(it);
        } else if name.starts_with(&q) {
            prefix.push(it);
        } else if name.contains(&q) {
            contains.push(it);
        }
    }
    let by_len = |a: &&Value, b: &&Value| {
        a["name"].as_str().unwrap_or("").len().cmp(&b["name"].as_str().unwrap_or("").len())
    };
    prefix.sort_by(by_len);
    contains.sort_by(by_len);
    exact.into_iter().chain(prefix).chain(contains)
        .filter_map(|v| v["name"].as_str())
        .take(n)
        .collect()
}

fn miss(kind: &str, prefix: char, query: &str, alts: &[&str]) -> Value {
    // Ephemeral (flags 64): typos never spam the channel. Alternatives are
    // clickable buttons whose custom_id routes back through handle().
    let mut data = json!({
        "content": format!("The flumph finds no {kind} called \u{201c}{query}\u{201d} in its memory.{}",
            if alts.is_empty() { "" } else { " Perhaps you meant\u{2026}" }),
        "flags": 64
    });
    if !alts.is_empty() {
        let buttons: Vec<Value> = alts.iter().take(5).map(|name| json!({
            "type": 2, "style": 2, "label": name, "custom_id": format!("{prefix}|{name}")
        })).collect();
        data["components"] = json!([{ "type": 1, "components": buttons }]);
    }
    data
}

/// Markdown content, not a rich embed: user-installed apps' embeds are
/// suppressed in guilds where the bot isn't a member (discovered live —
/// embeds posted as EMPTY messages). Markdown renders everywhere, always.
/// <url> in angle brackets suppresses the link preview.
const FLUMPH_ICON: &str = "https://ondergang.eternaltuesday.com/img/flumph-icon.png";
/// IS_COMPONENTS_V2: the message is a component LAYOUT — no content/embeds.
const V2: u64 = 1 << 15;

/// Rich mode renders a Components V2 card: a Container (17, green accent)
/// holding a Section (9) whose accessory is a Thumbnail (11), Text Displays
/// (10), Separators (14), and — when `image` is given — a Media Gallery (12)
/// with the full-width art. Fallback is the markdown card.
fn render_card(rich: bool, emoji: &str, title: &str, subtitle: String, body: &str, url: &str, image: Option<&str>) -> Value {
    if rich {
        let mut inner = vec![
            json!({"type": 9,
                "accessory": {"type": 11, "media": {"url": FLUMPH_ICON}},
                "components": [
                    {"type": 10, "content": format!("## {emoji} {title}")},
                    {"type": 10, "content": format!("-# {subtitle}")}
                ]}),
            json!({"type": 14, "divider": true, "spacing": 1}),
            json!({"type": 10, "content": body}),
        ];
        if let Some(img) = image {
            inner.push(json!({"type": 12, "items": [{"media": {"url": img}, "description": title}]}));
        }
        inner.push(json!({"type": 14, "divider": true, "spacing": 1}));
        inner.push(json!({"type": 10,
            "content": format!("-# [The Afterdark \u{2197}](<{url}>) \u{00b7} the ugly thing may save you")}));
        json!({
            "flags": V2,
            "components": [{"type": 17, "accent_color": 0x77dd77, "components": inner}]
        })
    } else {
        // Markdown card: ### header + -# subtext render in Discord messages.
        json!({"content": format!(
            "### {emoji} {title}\n-# {subtitle}\n{body}\n-# [The Afterdark \u{2197}](<{url}>)"
        )})
    }
}

fn school_emoji(school: &str) -> &'static str {
    match school.to_lowercase().as_str() {
        "abjuration" => "\u{1f6e1}\u{fe0f}",
        "conjuration" => "\u{1f300}",
        "divination" => "\u{1f52e}",
        "enchantment" => "\u{1f4ab}",
        "evocation" => "\u{1f525}",
        "illusion" => "\u{1f3ad}",
        "necromancy" => "\u{1f480}",
        "transmutation" => "\u{2697}\u{fe0f}",
        _ => "\u{2728}",
    }
}

fn spell_reply(query: &str, rich: bool) -> Value {
    let spells = content()["spells"].as_array().unwrap();
    let (hit, alts) = find(spells, query);
    let Some(s) = hit else { return miss("spell", 's', query, &alts) };
    let level = s["level"].as_u64().unwrap_or(0);
    let level_label = if level == 0 { "Cantrip".to_string() } else { format!("Level {level}") };
    let mut tags = vec![];
    if s["concentration"].as_bool().unwrap_or(false) { tags.push("concentration"); }
    if s["ritual"].as_bool().unwrap_or(false) { tags.push("ritual"); }
    let subtitle = format!("{level_label} {}{}",
        s["school"].as_str().unwrap_or(""),
        if tags.is_empty() { String::new() } else { format!(" *({})*", tags.join(", ")) });
    let stats = format!("{} \u{00b7} {} \u{00b7} {} \u{00b7} {}",
        s["casting_time"].as_str().unwrap_or("?"),
        s["range"].as_str().unwrap_or("?"),
        s["duration"].as_str().unwrap_or("?"),
        s["components"].as_str().unwrap_or("?"));
    let body = format!("{stats}\n{}", s["summary"].as_str().unwrap_or(""));
    render_card(rich, school_emoji(s["school"].as_str().unwrap_or("")),
        s["name"].as_str().unwrap_or("?"), subtitle, &body, s["url"].as_str().unwrap_or(""), None)
}

fn lore_reply(query: &str, rich: bool) -> Value {
    let terms = content()["glossary"].as_array().unwrap();
    let (hit, alts) = find(terms, query);
    let Some(t) = hit else { return miss("lore entry", 'l', query, &alts) };
    let subtitle = t["category"].as_str().unwrap_or("lore").to_string();
    render_card(rich, "\u{1f4d6}", t["name"].as_str().unwrap_or("?"), subtitle,
        t["summary"].as_str().unwrap_or(""), t["url"].as_str().unwrap_or(""), None)
}

fn entity_reply(query: &str, rich: bool) -> Value {
    let entities = content()["entities"].as_array().unwrap();
    let (hit, alts) = find(entities, query);
    let Some(e) = hit else { return miss("one", 'e', query, &alts) };
    let kind = e["kind"].as_str().unwrap_or("?");
    let emoji = match kind {
        "character" => "\u{1f465}",
        "faction" => "\u{2694}\u{fe0f}",
        "location" => "\u{1f5fa}\u{fe0f}",
        _ => "\u{2728}",
    };
    render_card(rich, emoji, e["name"].as_str().unwrap_or("?"), kind.to_string(),
        e["summary"].as_str().unwrap_or(""), e["url"].as_str().unwrap_or(""),
        e["portrait"].as_str())
}

// ---------- register (local, one-time per command change) ----------

async fn register(args: &[String]) -> Result<(), Error> {
    let get = |name: &str| {
        args.iter().position(|a| a == name)
            .and_then(|i| args.get(i + 1).cloned())
            .ok_or_else(|| Error::from(format!("missing {name}")))
    };
    let app_id = get("--app-id")?;
    let token = get("--bot-token")?;

    let opt = |desc: &str| json!([{ "type": 3, "name": "name", "description": desc, "required": true, "autocomplete": true }]);
    // integration_types: 0 = guild install, 1 = USER install (works in servers
    // where nobody has Manage Server to invite the bot). contexts: usable in
    // guilds, bot DMs, and group DMs.
    let cmd = |name: &str, desc: &str, opt_desc: &str| json!({
        "name": name, "description": desc, "options": opt(opt_desc),
        "integration_types": [0, 1], "contexts": [0, 1, 2],
    });
    let commands = json!([
        cmd("spell", "Look up a spell from the Afterdark reference", "Spell name"),
        cmd("lore", "Look up a rules/lore term from the glossary", "Term"),
        cmd("entity", "Who or what is that? Characters, factions, places", "Name"),
    ]);

    let resp = reqwest::Client::new()
        .put(format!("https://discord.com/api/v10/applications/{app_id}/commands"))
        .header("Authorization", format!("Bot {token}"))
        .json(&commands)
        .send()
        .await
        .map_err(|e| Error::from(e.to_string()))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(Error::from(format!("register failed: {status} {body}")));
    }
    eprintln!("registered {} global commands (allow up to an hour to propagate)", 3);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_pack_is_player_safe() {
        let c = content();
        assert!(c.get("monsters").is_none(), "monsters must NEVER ship in the bot");
        assert!(c.get("magic_items").is_none());
        assert!(c["spells"].as_array().unwrap().len() > 100);
        assert!(c["glossary"].as_array().unwrap().len() > 50);
        assert!(!c["entities"].as_array().unwrap().is_empty());
    }

    #[test]
    fn fuzzy_find_works() {
        let spells = content()["spells"].as_array().unwrap();
        let (hit, _) = find(spells, "Acid Splash");
        assert_eq!(hit.unwrap()["name"], "Acid Splash");
        let (hit, alts) = find(spells, "acid");
        assert_eq!(hit.unwrap()["name"], "Acid Arrow", "prefix match, shortest wins");
        assert!(alts.contains(&"Acid Splash"), "runner-up offered as did-you-mean");
        let (hit, alts) = find(spells, "zzzz-no-such-spell");
        assert!(hit.is_none() && alts.is_empty());
    }

    #[test]
    fn user_context_gets_markdown_never_embeds() {
        // User-install embeds render EMPTY in guilds — markdown only there.
        let r = spell_reply("acid splash", false);
        let c = r["content"].as_str().unwrap();
        assert!(c.contains("Acid Splash"));
        assert!(c.contains("(<https://"));
        assert!(r.get("embeds").is_none());
    }

    #[test]
    fn guild_context_gets_a_components_v2_card() {
        let r = spell_reply("acid splash", true);
        assert_eq!(r["flags"], 1u64 << 15, "IS_COMPONENTS_V2 flag required");
        assert!(r.get("content").is_none() && r.get("embeds").is_none(),
            "v2 messages must not carry content/embeds");
        let container = &r["components"][0];
        assert_eq!(container["type"], 17);
        assert_eq!(container["accent_color"], 0x77dd77);
        let section = &container["components"][0];
        assert_eq!(section["type"], 9);
        assert_eq!(section["accessory"]["type"], 11);
        assert!(section["components"][0]["content"].as_str().unwrap().contains("Acid Splash"));
    }

    #[test]
    fn character_card_carries_the_portrait_gallery() {
        let r = entity_reply("Radek", true);
        let comps = r["components"][0]["components"].as_array().unwrap();
        let gallery = comps.iter().find(|c| c["type"] == 12).expect("media gallery");
        assert!(gallery["items"][0]["media"]["url"].as_str().unwrap().contains("/img/"));
    }

    #[test]
    fn embeds_are_env_gated_off_by_default() {
        // Without FLUMPH_RICH_EMBEDS, guild context stays markdown. The
        // env gate is a kill switch for rendering surprises (the original
        // "empty embeds" turned out to be a client setting, but the switch
        // costs nothing and ten-second mitigation beats a redeploy).
        let g: Value = serde_json::from_str(r#"{"authorizing_integration_owners":{"0":"123"}}"#).unwrap();
        assert!(!guild_context(&g), "default must be markdown");
    }

    #[test]
    fn unknown_gets_a_polite_ephemeral_miss() {
        let r = spell_reply("definitely not a spell zzz", false);
        assert!(r["content"].as_str().unwrap().contains("no spell"));
        assert_eq!(r["flags"], 64, "misses must be ephemeral");
    }

    #[test]
    fn miss_with_relatives_offers_buttons() {
        let r = miss("spell", 's', "acid zzz", &["Acid Arrow", "Acid Splash"]);
        assert_eq!(r["flags"], 64);
        let btn = &r["components"][0]["components"][0];
        assert_eq!(btn["type"], 2);
        assert_eq!(btn["custom_id"], "s|Acid Arrow");
    }

    #[test]
    fn suggest_ranks_prefix_first() {
        let spells = content()["spells"].as_array().unwrap();
        let sug = suggest(spells, "fire", 25);
        assert!(!sug.is_empty() && sug.len() <= 25);
        assert!(sug[0].to_lowercase().starts_with("fire"), "prefix band first: {sug:?}");
        let all = suggest(spells, "", 25);
        assert_eq!(all.len(), 25, "empty query lists the first page");
    }
}
