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
//! Local mode: `DISCORD_BOT_TOKEN=... flumph register --app-id <id>` PUTs the
//! command definitions to Discord (global commands; ~1h to propagate).

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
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
        // The runtime marks Body non_exhaustive; an unknown shape fails closed.
        _ => return respond(400, json!({"error": "unsupported body"})),
    };

    // Internal worker invocations (self-invoke) bypass Discord signatures but
    // carry INTERNAL_TOKEN — unknowable externally, checked before anything.
    let path = req.uri().path().to_string();
    if path.contains("/internal/") {
        let presented = req.headers().get("x-internal-token").and_then(|v| v.to_str().ok());
        let expected = std::env::var("INTERNAL_TOKEN").ok();
        if !internal_token_ok(presented, expected.as_deref()) {
            return respond(401, json!({"error": "no"}));
        }
        match serde_json::from_slice::<Value>(&body) {
            Ok(job) => {
                match path.rsplit_once("/internal/").map(|(_, route)| route) {
                    Some("forget") => forget_worker(job).await,
                    Some("comic") => comic_worker(job).await,
                    Some("wardrobe") => wardrobe_worker(job).await,
                    Some("conjure") => conjure_worker(job).await,
                    Some("change") => change_worker(job).await,
                    // A mistyped route is an error, never a default worker.
                    _ => return respond(404, json!({"error": "no such worker"})),
                }
                return respond(200, json!({"ok": true}));
            }
            Err(_) => return respond(400, json!({"error": "bad job"})),
        }
    }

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
    // How the app was reached, not by whom: "0" is a server install, "1" a
    // personal one. The owner ids stay out of the log.
    let owners = &interaction["authorizing_integration_owners"];
    let install = match (owners.get("0").is_some(), owners.get("1").is_some()) {
        (true, true) => "server+personal", (true, false) => "server", (false, true) => "personal", (false, false) => "none",
    };
    eprintln!(
        "interaction in: type={} cmd={} options=[{}] install={install} in_party_server={}",
        interaction["type"], interaction["data"]["name"], option_names(&interaction["data"]["options"]), may_write_stash(&interaction)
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
                "char" => char_reply(query, rich).await,
                "academy" => academy_reply(&interaction, query, rich).await,
                "inventory" => inventory_reply(query, rich).await,
                "loot" => loot_reply(&interaction, rich).await,
                "roll" => roll_reply(&interaction),
                "darkness" => darkness_reply(rich).await,
                "conjure" | "comic" | "wardrobe" | "sheet" => {
                    let r = match name {
                        "conjure" => conjure_dispatch(&interaction).await,
                        "comic" => comic_dispatch(&interaction).await,
                        "sheet" => sheet_dispatch(&interaction).await,
                        _ => wardrobe_dispatch(&interaction).await,
                    };
                    if r.get("__defer").is_some() {
                        // Type 5: "flumph is thinking…" — the worker PATCHes it.
                        return respond(200, json!({"type": 5}));
                    }
                    r
                }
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
                // "prompt|<s3 key>": whisper the scene back to whoever asks.
                Some(("prompt", s3key)) => prompt_reply(s3key).await,
                // "forget|<creator id>|<s3 key>": only the one who dreamt it
                // may un-dream it. Admins already have Discord's own delete.
                Some(("forget", rest)) => {
                    let (owner, s3key) = rest.split_once('|').unwrap_or((rest, ""));
                    if owner != invoker_id(&interaction) {
                        json!({"content": "Only the one who dreamt it may forget it.", "flags": 64})
                    } else {
                        let job = json!({"token": interaction["token"], "s3key": s3key});
                        match self_invoke("/internal/forget", &job).await {
                            // Type 6: silent acknowledgement; the worker deletes the message.
                            Ok(()) => return respond(200, json!({"type": 6})),
                            Err(e) => json!({"content": format!("The dream clings: {e}"), "flags": 64}),
                        }
                    }
                }
                // "change|<s3 key>": ask what to change, in a small form.
                Some(("change", s3key)) => match change_form(&interaction, s3key) {
                    Ok(form) => return respond(200, json!({"type": 9, "data": form})),
                    Err(refusal) => refusal,
                },
                _ => json!({"content": "The flumph blinks at the unfamiliar button.", "flags": 64}),
            };
            respond(200, json!({"type": 4, "data": reply}))
        }
        // MODAL_SUBMIT: the "change" form came back with what to change.
        Some(5) => {
            let r = change_dispatch(&interaction).await;
            if r.get("__defer").is_some() {
                // A new "thinking…" message; the worker PATCHes the picture in.
                return respond(200, json!({"type": 5}));
            }
            respond(200, json!({"type": 4, "data": r}))
        }
        // APPLICATION_COMMAND_AUTOCOMPLETE: suggest as they type.
        Some(4) => {
            let name = interaction["data"]["name"].as_str().unwrap_or("");
            let query = focused_value(&interaction);
            let owned: Vec<Value>;
            let items = match name {
                "spell" => content()["spells"].as_array().unwrap().as_slice(),
                "lore" => content()["glossary"].as_array().unwrap().as_slice(),
                "entity" => content()["entities"].as_array().unwrap().as_slice(),
                "conjure" | "sheet" => {
                    owned = drawable().into_iter().cloned().collect();
                    owned.as_slice()
                }
                "char" | "inventory" | "academy" | "wardrobe" => {
                    owned = content()["entities"].as_array().unwrap().iter()
                        .filter(|e| e["ddb_id"].is_u64()).cloned().collect();
                    owned.as_slice()
                }
                _ => return respond(200, json!({"type": 8, "data": {"choices": []}})),
            };
            let mut choices: Vec<Value> = suggest(items, query, 24)
                .into_iter()
                .map(|n| json!({"name": n, "value": n}))
                .collect();
            // /conjure can ground on everyone at the table at once.
            if name == "conjure" && (query.trim().is_empty() || "the whole party".contains(&norm(query))) {
                choices.insert(0, json!({"name": "The whole party", "value": "the whole party"}));
            }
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
    match std::env::var("DISCORD_PUBLIC_KEY") {
        Ok(k) => verify_signature_with(&k, req, body),
        Err(_) => false,
    }
}

/// The check itself, keyed explicitly so the test can mint its own pair.
fn verify_signature_with(key_hex: &str, req: &Request, body: &[u8]) -> bool {
    let (Some(sig), Some(ts)) = (
        req.headers().get("x-signature-ed25519").and_then(|v| v.to_str().ok()),
        req.headers().get("x-signature-timestamp").and_then(|v| v.to_str().ok()),
    ) else {
        return false;
    };
    let Ok(key_bytes) = hex::decode(key_hex) else { return false };
    if key_bytes.len() != 32 { return false }
    let Ok(sig_bytes) = hex::decode(sig) else { return false };
    if sig_bytes.len() != 64 { return false }
    let mut msg = ts.as_bytes().to_vec();
    msg.extend_from_slice(body);
    UnparsedPublicKey::new(&ED25519, &key_bytes).verify(&msg, &sig_bytes).is_ok()
}

/// The worker gate: the only check on the public Function URL's /internal/*
/// path, which skips the Discord signature. Constant-time, and an unset or
/// empty token on the Lambda fails closed.
fn internal_token_ok(presented: Option<&str>, expected: Option<&str>) -> bool {
    match (presented, expected) {
        (Some(a), Some(b)) if !b.is_empty() => {
            aws_lc_rs::constant_time::verify_slices_are_equal(a.as_bytes(), b.as_bytes()).is_ok()
        }
        _ => false,
    }
}

/// /loot writes go to the same row the API guards with Cognito; on Discord
/// the guard is "from the party's own server". The command is user-installed
/// and so runs anywhere its users do, which is why the check is explicit.
/// PARTY_GUILD unset fails closed.
fn may_write_stash(interaction: &Value) -> bool {
    in_party_guild(interaction, std::env::var("PARTY_GUILD").ok().as_deref())
}

/// The rule itself, apart from where the party's server id comes from:
/// unset or blank fails closed.
fn in_party_guild(interaction: &Value, party_guild: Option<&str>) -> bool {
    let Some(guild) = party_guild.map(str::trim).filter(|g| !g.is_empty()) else { return false };
    interaction["guild_id"].as_str() == Some(guild)
}

/// Which options a command was given, without what was typed into them: a
/// prompt, an outfit or an item name is the asker's business. Subcommands
/// show their own options in brackets.
fn option_names(options: &Value) -> String {
    options.as_array().map(|os| os.iter().map(|o| {
        let name = o["name"].as_str().unwrap_or("?");
        if o["options"].is_array() { format!("{name}[{}]", option_names(&o["options"])) } else { name.to_string() }
    }).collect::<Vec<_>>().join(",")).unwrap_or_default()
}

/// What a reply looked like, without what it said: interaction response
/// type, whether it was private, how many embeds and components, and its size.
fn reply_shape(body: &Value) -> String {
    let data = body.get("data").unwrap_or(body);
    format!("type={} private={} embeds={} components={} choices={} bytes={}",
        body["type"].as_u64().map(|t| t.to_string()).unwrap_or_else(|| "-".into()),
        data["flags"].as_u64().unwrap_or(0) & 64 != 0,
        data["embeds"].as_array().map_or(0, Vec::len),
        data["components"].as_array().map_or(0, Vec::len),
        data["choices"].as_array().map_or(0, Vec::len),
        body.to_string().len())
}

fn respond(status: u16, body: Value) -> Result<Response<Body>, Error> {
    // Never the text: a reply may be a private letter. Its shape is enough
    // to diagnose with.
    eprintln!("response out ({status}): {}", reply_shape(&body));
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
            "allowed_mentions": {"parse": []},
            "components": [{"type": 17, "accent_color": 0x77dd77, "components": inner}]
        })
    } else {
        // Markdown card: ### header + -# subtext render in Discord messages.
        json!({"allowed_mentions": {"parse": []}, "content": format!(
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
    // The token comes from the environment, never the command line: an
    // argument is visible in the process list and is echoed by `cargo run`.
    let token = std::env::var("DISCORD_BOT_TOKEN").ok().filter(|t| !t.trim().is_empty())
        .ok_or_else(|| Error::from("DISCORD_BOT_TOKEN is not set (the token is never passed as an argument)"))?;
    if args.iter().any(|a| a == "--bot-token") { return Err(Error::from("--bot-token is gone: put the token in DISCORD_BOT_TOKEN")); }

    let opt = |desc: &str| json!([{ "type": 3, "name": "name", "description": desc, "required": true, "autocomplete": true }]);
    // integration_types: 0 = guild install, 1 = USER install (works in servers
    // where nobody has Manage Server to invite the bot). contexts: usable in
    // guilds, bot DMs, and group DMs.
    let cmd = |name: &str, desc: &str, opt_desc: &str| json!({
        "name": name, "description": desc, "options": opt(opt_desc),
        "integration_types": [0, 1], "contexts": [0, 1, 2],
    });
    let coin_opts: Vec<Value> = ["pp", "gp", "sp", "cp"].iter().map(|c| json!({
        "type": 4, "name": c, "description": format!("{c} delta (negative to spend)"), "required": false
    })).collect();
    let style_choices = json!([
        {"name": "afterdark (dark oil painting)", "value": "afterdark"},
        {"name": "eclipse (90s dark anime cel)", "value": "eclipse"},
        {"name": "pastoral (as Radek tells it)", "value": "pastoral"},
        {"name": "venice (Sydney's AU)", "value": "venice"}
    ]);
    let mut commands = json!([
        cmd("spell", "Look up a spell from the Afterdark reference", "Spell name"),
        cmd("lore", "Look up a rules/lore term from the glossary", "Term"),
        cmd("entity", "Who or what is that? Characters, factions, places", "Name"),
        cmd("char", "A character, live from their D&D Beyond sheet", "Character"),
        cmd("inventory", "What a character is carrying, live from D&D Beyond", "Character"),
        {
            "name": "academy", "description": "The Eaglesnout Academy looks over a sheet: what the level still has to give",
            "integration_types": [0, 1], "contexts": [0, 1, 2],
            "options": [
                {"type": 3, "name": "name", "description": "Character", "required": true, "autocomplete": true},
                {"type": 5, "name": "share", "description": "Post the letter in the channel for everyone (otherwise only you see it)", "required": false}
            ]
        },
        {
            "name": "roll", "description": "Roll dice (2d6+3; advantage/disadvantage)",
            "integration_types": [0, 1], "contexts": [0, 1, 2],
            "options": [
                {"type": 3, "name": "dice", "description": "e.g. d20, 2d6+3", "required": false},
                {"type": 3, "name": "mode", "description": "advantage or disadvantage", "required": false,
                 "choices": [{"name": "advantage", "value": "adv"}, {"name": "disadvantage", "value": "dis"}]}
            ]
        },
        {
            "name": "darkness", "description": "How much light is left \u{2014} the Darkness Clock",
            "integration_types": [0, 1], "contexts": [0, 1, 2]
        },
        {
            "name": "conjure", "description": "The flumph dreams an image of a scene you describe",
            "integration_types": [0, 1], "contexts": [0, 1, 2],
            "options": [
                {"type": 3, "name": "prompt", "description": "Describe the scene", "required": true},
                {"type": 3, "name": "style", "description": "House style", "required": false, "choices": style_choices},
                {"type": 3, "name": "character", "description": "Ground on a character, or the whole party (uses their model sheet)", "required": false, "autocomplete": true},
                {"type": 3, "name": "character2", "description": "A second character in the scene", "required": false, "autocomplete": true},
                {"type": 3, "name": "character3", "description": "A third character in the scene", "required": false, "autocomplete": true}
            ]
        },
        {
            "name": "sheet", "description": "Draw a first model sheet for someone or somewhere that has none",
            "integration_types": [0, 1], "contexts": [0, 1, 2],
            "options": [
                {"type": 3, "name": "name", "description": "A character, a place or a named enemy", "required": true, "autocomplete": true},
                {"type": 3, "name": "notes", "description": "Anything to add to how they or it looks", "required": false}
            ]
        },
        {
            "name": "wardrobe", "description": "Draw a character in different gear: a new model sheet for the comics",
            "integration_types": [0, 1], "contexts": [0, 1, 2],
            "options": [
                {"type": 3, "name": "name", "description": "Character", "required": true, "autocomplete": true},
                {"type": 3, "name": "outfit", "description": "The clothing, armour and gear, in a sentence", "required": true},
                {"type": 3, "name": "variant", "description": "A short name for this look (default: the first words of the outfit)", "required": false}
            ]
        },
        {
            "name": "comic", "description": "The flumph draws an episode as a comic, panel by panel",
            "integration_types": [0, 1], "contexts": [0, 1, 2],
            "options": [
                {"type": 4, "name": "episode", "description": "Episode number", "required": true, "min_value": 1},
                {"type": 3, "name": "style", "description": "House style (default eclipse)", "required": false, "choices": style_choices},
                {"type": 4, "name": "panel", "description": "Redraw one panel only (1-based)", "required": false, "min_value": 1}
            ]
        },
        {
            "name": "loot", "description": "The party stash \u{2014} shared coins and items",
            "integration_types": [0, 1], "contexts": [0, 1, 2],
            "options": [
                {"type": 1, "name": "view", "description": "Show the stash"},
                {"type": 1, "name": "coins", "description": "Add or spend party coins", "options": coin_opts},
                {"type": 1, "name": "add", "description": "Add an item to the stash", "options": [
                    {"type": 3, "name": "name", "description": "Item name", "required": true},
                    {"type": 4, "name": "qty", "description": "Quantity (default 1)", "required": false},
                    {"type": 3, "name": "holder", "description": "Who carries it", "required": false}
                ]},
                {"type": 1, "name": "drop", "description": "Remove an item from the stash", "options": [
                    {"type": 3, "name": "name", "description": "Item name", "required": true},
                    {"type": 4, "name": "qty", "description": "Quantity (default 1)", "required": false}
                ]}
            ]
        }
    ]);
    let _ = &mut commands;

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
    // Discord echoes the full command list back; count that, not a literal.
    let n = serde_json::from_str::<Value>(&body).ok().and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0);
    eprintln!("registered {n} global commands (usually live within minutes; up to an hour)");
    Ok(())
}

// ---------- the party treasury (/loot) ----------
//
// Writes go STRAIGHT to the state table with the same shared rules
// (sheet_model::treasury::apply) and version locking the API uses — two
// writers, one compiled rulebook. The bot's IAM role has Get/PutItem on
// this one table; STATE_TABLE arrives via env.

/// The SDK config (region, credentials provider) is resolved once per warm
/// container; every AWS client in this binary is built from it.
async fn aws_cfg() -> &'static aws_config::SdkConfig {
    use tokio::sync::OnceCell;
    static CFG: OnceCell<aws_config::SdkConfig> = OnceCell::const_new();
    CFG.get_or_init(|| aws_config::load_defaults(aws_config::BehaviorVersion::latest())).await
}

/// One shared HTTP client for the short reads (D&D Beyond): connection
/// reuse across a warm container's invocations. The worker legs build
/// their own with the timeouts their jobs need.
fn http() -> &'static reqwest::Client {
    use std::sync::OnceLock;
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    HTTP.get_or_init(reqwest::Client::new)
}

async fn dynamo() -> &'static aws_sdk_dynamodb::Client {
    use tokio::sync::OnceCell;
    static CLIENT: OnceCell<aws_sdk_dynamodb::Client> = OnceCell::const_new();
    CLIENT.get_or_init(|| async {
        let cfg = aws_cfg().await;
        aws_sdk_dynamodb::Client::new(cfg)
    }).await
}

fn invoker(interaction: &Value) -> String {
    let u = if interaction["member"]["user"].is_object() {
        &interaction["member"]["user"]
    } else {
        &interaction["user"]
    };
    u["global_name"].as_str().or(u["username"].as_str()).unwrap_or("someone").to_string()
}

async fn loot_reply(interaction: &Value, rich: bool) -> Value {
    use aws_sdk_dynamodb::types::AttributeValue;
    use sheet_model::treasury::{Action as TAction, Treasury, apply as tapply};

    let Ok(table) = std::env::var("STATE_TABLE") else {
        return json!({"content": "The stash is not wired up yet (STATE_TABLE unset).", "flags": 64});
    };
    let sub = &interaction["data"]["options"][0];
    let subname = sub["name"].as_str().unwrap_or("view");
    if subname != "view" && !may_write_stash(interaction) {
        return json!({"content": "The stash only opens at the party's own table.", "flags": 64});
    }
    let opt = |k: &str| sub["options"].as_array()
        .and_then(|os| os.iter().find(|o| o["name"] == k))
        .map(|o| o["value"].clone());
    let int = |k: &str| opt(k).and_then(|v| v.as_i64()).unwrap_or(0);

    let db = dynamo().await;
    for _ in 0..3 {
        let out = match db.get_item().table_name(&table)
            .key("slug", AttributeValue::S("treasury".into())).send().await {
            Ok(o) => o,
            Err(e) => return json!({"content": format!("The stash is unreachable: {e}"), "flags": 64}),
        };
        let (state, version): (Treasury, u64) = out.item()
            .and_then(|i| {
                let st = serde_json::from_str(i.get("state")?.as_s().ok()?).ok()?;
                let v = i.get("version").and_then(|v| v.as_n().ok()).and_then(|n| n.parse().ok()).unwrap_or(0);
                Some((st, v))
            })
            .unwrap_or_default();

        let action = match subname {
            "coins" => Some(TAction::AdjustCoins {
                pp: int("pp"), gp: int("gp"), sp: int("sp"), cp: int("cp"),
            }),
            "add" => Some(TAction::AddItem {
                name: opt("name").and_then(|v| v.as_str().map(String::from)).unwrap_or_default(),
                qty: int("qty").max(1) as u32,
                holder: opt("holder").and_then(|v| v.as_str().map(String::from)),
            }),
            "drop" => {
                let name = opt("name").and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                let needle = norm(&name);
                match state.items.iter().position(|i| norm(&i.name).contains(&needle)) {
                    Some(index) => Some(TAction::RemoveItem { index, qty: int("qty").max(1) as u32 }),
                    None => return json!({"content": format!("No \u{201c}{name}\u{201d} in the stash."), "flags": 64}),
                }
            }
            _ => None, // view
        };

        let next = match action.clone() {
            Some(a) => tapply(state.clone(), a),
            None => state.clone(),
        };

        if action.is_some() {
            let mut put = db.put_item().table_name(&table)
                .item("slug", AttributeValue::S("treasury".into()))
                .item("state", AttributeValue::S(serde_json::to_string(&next).unwrap()))
                .item("version", AttributeValue::N((version + 1).to_string()))
                .item("updated_by", AttributeValue::S(format!("discord:{}:{}", invoker_id(interaction), invoker(interaction))));
            put = if version == 0 {
                put.condition_expression("attribute_not_exists(version)")
            } else {
                put.condition_expression("version = :v")
                    .expression_attribute_values(":v", AttributeValue::N(version.to_string()))
            };
            match put.send().await {
                Ok(_) => {}
                Err(e) if e.as_service_error().is_some_and(|s| s.is_conditional_check_failed_exception()) => continue,
                Err(e) => return json!({"content": format!("The stash resisted: {e}"), "flags": 64}),
            }
        }
        return treasury_card(&next, rich);
    }
    json!({"content": "The stash is busy \u{2014} try again.", "flags": 64})
}

fn treasury_card(t: &sheet_model::treasury::Treasury, rich: bool) -> Value {
    let coins = [("pp", t.pp), ("gp", t.gp), ("sp", t.sp), ("cp", t.cp)]
        .iter().filter(|(_, v)| *v > 0)
        .map(|(k, v)| format!("**{v}** {k}"))
        .collect::<Vec<_>>().join(" \u{00b7} ");
    let coins = if coins.is_empty() { "an empty purse".to_string() } else { coins };
    let items = if t.items.is_empty() {
        String::new()
    } else {
        let mut lines: Vec<String> = t.items.iter().take(20).map(|i| {
            format!("\u{2022} {}{}{}", plain_text(&i.name, 64),
                if i.qty > 1 { format!(" \u{00d7}{}", i.qty) } else { String::new() },
                i.holder.as_ref().map(|h| format!(" \u{2014} {}", plain_text(h, 64))).unwrap_or_default())
        }).collect();
        if t.items.len() > 20 { lines.push(format!("\u{2026}and {} more", t.items.len() - 20)); }
        format!("\n{}", lines.join("\n"))
    };
    render_card(rich, "\u{1fa99}", "The Party Stash",
        format!("{:.0} gp total value", t.total_gp()),
        &format!("{coins}{items}"),
        "https://ondergang.eternaltuesday.com/table", None)
}

// ---------- live D&D Beyond reads (/char, /inventory) ----------
//
// The sheet of record for upgrades and personal loot is each player's DDB
// sheet; these commands read it AT QUERY TIME (public character endpoint,
// the one ddb-import uses) with a short warm-container cache.

async fn beyond_fetch(id: u64) -> Result<Value, String> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    use std::time::{Duration, Instant};
    const TTL: Duration = Duration::from_secs(120);
    // Keyed by character: the party asks about several sheets in a row, and
    // a one-slot cache thrashed between them. Stale entries are swept on
    // insert; the party is seven ids.
    type Cached = HashMap<u64, (Instant, Value)>;
    static CACHE: LazyLock<Mutex<Cached>> = LazyLock::new(Default::default);
    if let Some(v) = CACHE.lock().unwrap().get(&id).filter(|(at, _)| at.elapsed() < TTL).map(|(_, v)| v.clone()) {
        return Ok(v);
    }
    let url = format!("https://character-service.dndbeyond.com/character/v5/character/{id}");
    let resp = http().get(&url)
        .timeout(Duration::from_secs(2))
        .send().await.map_err(|e| e.to_string())?;
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    if body["success"] == false || body["data"].is_null() {
        return Err("sheet is not public or not found".into());
    }
    let data = body["data"].clone();
    let mut cache = CACHE.lock().unwrap();
    cache.retain(|_, (at, _)| at.elapsed() < TTL);
    cache.insert(id, (Instant::now(), data.clone()));
    Ok(data)
}

fn beyond_summary(d: &Value) -> (String, String) {
    let race = d["race"]["fullName"].as_str()
        .or(d["race"]["baseRaceName"].as_str()).unwrap_or("");
    let classes: Vec<String> = d["classes"].as_array().map(|cs| cs.iter().map(|c| {
        format!("{} {}", c["definition"]["name"].as_str().unwrap_or("?"), c["level"].as_u64().unwrap_or(0))
    }).collect()).unwrap_or_default();
    let coins = ["pp", "gp", "ep", "sp", "cp"].iter()
        .filter_map(|k| {
            let v = d["currencies"][k].as_u64().unwrap_or(0);
            (v > 0).then(|| format!("**{v}** {k}"))
        })
        .collect::<Vec<_>>().join(" \u{00b7} ");
    (format!("{race} {}", classes.join(" / ")).trim().to_string(),
     if coins.is_empty() { "no coin".into() } else { coins })
}

/// Resolve an /entity-style query to (name, ddb_id, portrait).
fn resolve_ddb(query: &str) -> Result<(String, u64, Option<String>), Value> {
    let entities = content()["entities"].as_array().unwrap();
    let (hit, alts) = find(entities, query);
    let Some(e) = hit else { return Err(miss("one", 'e', query, &alts)) };
    let name = e["name"].as_str().unwrap_or("?").to_string();
    match e["ddb_id"].as_u64() {
        Some(id) => Ok((name, id, e["portrait"].as_str().map(String::from))),
        None => Err(json!({"content": format!("{name} has no D&D Beyond sheet linked."), "flags": 64})),
    }
}

async fn char_reply(query: &str, rich: bool) -> Value {
    let (name, id, portrait) = match resolve_ddb(query) { Ok(v) => v, Err(r) => return r };
    match beyond_fetch(id).await {
        Ok(d) => {
            let (line, coins) = beyond_summary(&d);
            let hp = d["baseHitPoints"].as_u64().unwrap_or(0);
            let body = format!("\u{1fa99} {coins}\n\u{2764}\u{fe0f} base HP {hp} \u{00b7} live from D&D Beyond");
            render_card(rich, "\u{1f4dc}", &name, line, &body,
                &format!("https://www.dndbeyond.com/characters/{id}"), portrait.as_deref())
        }
        Err(e) => json!({"content": format!("D&D Beyond will not answer for {name}: {e}"), "flags": 64}),
    }
}

/// The Eaglesnout Academy looks over a live sheet and writes back what
/// the level still has to give. A nod to a friend from another table:
/// the school he founded, speaking for him.
async fn academy_reply(interaction: &Value, query: &str, rich: bool) -> Value {
    let (name, id, portrait) = match resolve_ddb(query) { Ok(v) => v, Err(r) => return r };
    // `share: true` posts the letter in the channel; otherwise it is private.
    let share = interaction["data"]["options"].as_array()
        .and_then(|os| os.iter().find(|o| o["name"] == "share"))
        .and_then(|o| o["value"].as_bool()).unwrap_or(false);
    match beyond_fetch(id).await {
        Ok(d) => {
            let report = academy::audit(&d);
            let letter = academy::letter(&report);
            // A letter is between the Academy and the one who asked: ephemeral
            // unless they chose to share it, so nobody's gaps are read out to
            // the channel without their say.
            let mut card = render_card(rich, "\u{2694}\u{fe0f}", "The Eaglesnout Academy", format!("{} \u{00b7} a letter about {name}'s sheet", academy::MOTTO), &letter,
                &format!("https://www.dndbeyond.com/characters/{id}"), portrait.as_deref());
            if !share
                && let Some(o) = card.as_object_mut() {
                    let flags = o.get("flags").and_then(Value::as_u64).unwrap_or(0) | 64;
                    o.insert("flags".into(), json!(flags));
                }
            card
        }
        Err(e) => json!({"content": format!("The Academy cannot see {name}'s sheet: {e}"), "flags": 64}),
    }
}

async fn inventory_reply(query: &str, rich: bool) -> Value {
    let (name, id, _) = match resolve_ddb(query) { Ok(v) => v, Err(r) => return r };
    match beyond_fetch(id).await {
        Ok(d) => {
            let (line, coins) = beyond_summary(&d);
            let mut items: Vec<String> = d["inventory"].as_array().map(|inv| inv.iter().filter_map(|it| {
                let n = it["definition"]["name"].as_str()?;
                let q = it["quantity"].as_u64().unwrap_or(1);
                let eq = it["equipped"].as_bool().unwrap_or(false);
                Some(format!("\u{2022} {n}{}{}",
                    if q > 1 { format!(" \u{00d7}{q}") } else { String::new() },
                    if eq { " \u{2694}\u{fe0f}" } else { "" }))
            }).collect()).unwrap_or_default();
            let total = items.len();
            items.truncate(25);
            let mut body = format!("\u{1fa99} {coins}\n{}", items.join("\n"));
            if total > 25 { body.push_str(&format!("\n\u{2026}and {} more", total - 25)); }
            if total == 0 { body = format!("\u{1fa99} {coins}\nCarrying nothing at all. Brave."); }
            render_card(rich, "\u{1f392}", &format!("{name}\u{2019}s Pack"), line, &body,
                &format!("https://www.dndbeyond.com/characters/{id}"), None)
        }
        Err(e) => json!({"content": format!("D&D Beyond will not answer for {name}: {e}"), "flags": 64}),
    }
}

// ---------- /roll — dice, with the table's own dramatics ----------

/// Parse "2d6+3", "d20", "3d8-1" (whitespace-tolerant, case-insensitive).
fn parse_dice(expr: &str) -> Option<(u32, u32, i64)> {
    let e: String = expr.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let (dice, modifier) = match e.find(['+', '-']) {
        Some(i) => {
            let m: i64 = e[i..].parse().ok()?;
            (&e[..i], m)
        }
        None => (e.as_str(), 0),
    };
    let (n, m) = dice.split_once('d')?;
    let n: u32 = if n.is_empty() { 1 } else { n.parse().ok()? };
    let m: u32 = m.parse().ok()?;
    ((1..=100).contains(&n) && (2..=1000).contains(&m)).then_some((n, m, modifier))
}

fn roll_reply(interaction: &Value) -> Value {
    use rand::Rng;
    let sub = &interaction["data"]["options"];
    let get = |k: &str| sub.as_array()
        .and_then(|os| os.iter().find(|o| o["name"] == k))
        .map(|o| o["value"].clone());
    let expr = get("dice").and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| "d20".into());
    let mode = get("mode").and_then(|v| v.as_str().map(String::from)).unwrap_or_default();

    let Some((n, sides, modifier)) = parse_dice(&expr) else {
        return json!({"content": format!("The flumph cannot parse \u{201c}{expr}\u{201d}. Try 2d6+3."), "flags": 64});
    };
    let mut rng = rand::thread_rng();
    let mut roll_set = |label: &str| -> (Vec<u32>, i64, String) {
        let rolls: Vec<u32> = (0..n).map(|_| rng.gen_range(1..=sides)).collect();
        let total = rolls.iter().map(|&r| r as i64).sum::<i64>() + modifier;
        // ANSI: max rolls green, 1s red, the rest plain.
        let colored: Vec<String> = rolls.iter().map(|&r| {
            if r == sides { format!("\u{1b}[2;32m{r}\u{1b}[0m") }
            else if r == 1 { format!("\u{1b}[2;31m{r}\u{1b}[0m") }
            else { r.to_string() }
        }).collect();
        (rolls, total, format!("{label}[{}]{}", colored.join(" "),
            if modifier != 0 { format!(" {modifier:+}") } else { String::new() }))
    };

    let (line, total, flavor_roll) = match mode.as_str() {
        "adv" | "dis" => {
            let (r1, t1, l1) = roll_set("");
            let (r2, t2, l2) = roll_set("");
            let keep_first = if mode == "adv" { t1 >= t2 } else { t1 <= t2 };
            let (kept_r, kept_t) = if keep_first { (&r1, t1) } else { (&r2, t2) };
            (format!("{} {l1}\n{} {l2}", if keep_first { "\u{25b6}" } else { "\u{00b7}" },
                     if keep_first { "\u{00b7}" } else { "\u{25b6}" }),
             kept_t, kept_r.clone())
        }
        _ => {
            let (r, t, l) = roll_set("\u{25b6} ");
            (l, t, r)
        }
    };

    let flavor = if sides == 20 && flavor_roll.contains(&20) {
        "\nThe dark approves. \u{1f31f}"
    } else if sides == 20 && flavor_roll.iter().all(|&r| r == 1) {
        "\nThe ugly thing looks away in sympathy."
    } else { "" };
    let mode_tag = match mode.as_str() { "adv" => " (advantage)", "dis" => " (disadvantage)", _ => "" };
    json!({"content": format!("\u{1f3b2} **{expr}**{mode_tag} = **{total}**\n```ansi\n{line}\n```{flavor}")})
}

// ---------- /darkness — the clock, taunting the party ----------

async fn darkness_reply(rich: bool) -> Value {
    use aws_sdk_dynamodb::types::AttributeValue;
    let Ok(table) = std::env::var("STATE_TABLE") else {
        return json!({"content": "The dark is unreachable (STATE_TABLE unset).", "flags": 64});
    };
    let out = match dynamo().await.get_item().table_name(&table)
        .key("slug", AttributeValue::S("darkness".into())).send().await {
        Ok(o) => o,
        Err(e) => return json!({"content": format!("The dark is unreachable: {e}"), "flags": 64}),
    };
    let state: darkness_model::LightState = out.item()
        .and_then(|i| serde_json::from_str(i.get("state")?.as_s().ok()?).ok())
        .unwrap_or_else(darkness_model::LightState::party);

    let level = state.light_level();
    let (emoji, word) = match level { 0 => ("\u{1f311}", "DARKNESS"), 1 => ("\u{1f56f}\u{fe0f}", "DIM LIGHT"), _ => ("\u{1f525}", "LIT") };
    let burning: Vec<String> = state.burning.iter().map(|b| match b.kind {
        darkness_model::SourceKind::DancingLights => "\u{2728} Dancing Lights (at will, concentration)".to_string(),
        darkness_model::SourceKind::Lamp => format!("\u{1f3ee} the lamp \u{2014} {}h {:02}m left", b.remaining / 60, b.remaining % 60),
        darkness_model::SourceKind::Torch => format!("\u{1f525} a torch \u{2014} {}m left", b.remaining),
    }).collect();
    let runway = state.runway();
    let body = format!("{}\nReserves: {} torches, {} oil flasks \u{2014} {}h {:02}m of mundane light left\nElapsed: {}h {:02}m{}",
        if burning.is_empty() { "Nothing burns. Doom, Gloomy, and Rhylfryn can see. The other three cannot.".to_string() } else { burning.join("\n") },
        state.torches, state.oil, runway / 60, runway % 60,
        state.elapsed / 60, state.elapsed % 60,
        if level == 0 { "\n\nThe dark is patient." } else { "" });
    render_card(rich, emoji, word, "the Darkness Clock".to_string(), &body,
        "https://ondergang.eternaltuesday.com/darkness", None)
}

// ---------- /conjure — the flumph dreams (deferred + self-invoke) ----------
//
// Image generation blows Discord's 3-second budget, so this is the bot's
// first DEFERRED interaction: reply type 5 instantly, async-invoke THIS
// function with the job (a synthetic Function-URL event on /internal/conjure,
// gated by INTERNAL_TOKEN), and the worker invocation PATCHes the follow-up
// webhook with the finished image — and archives it to S3 under conjured/
// (a prefix the site sync never deletes) for a permanent URL.

const APP_ID: &str = "1526753531670036521";

const STYLES: &[(&str, &str)] = &[
    ("afterdark", "Dark fantasy oil painting: deep blacks, crimson candlelight and red rim lighting, painterly, dramatic chiaroscuro, rich detail. The setting is whatever the scene describes, rendered in that light. The mood of a campaign called The Afterdark."),
    ("eclipse", "1990s dark fantasy anime cel animation still: hand-painted cels, bold clean ink outlines, dramatic muted palette pierced by searing red accents, moody rim backlighting, subtle film grain and screen-tone shading, expressive faces, in the lineage of grim OVA fantasy epics."),
    ("pastoral", "Sunlit storybook painting in the style of a gentle animated film: rolling green hills, soft clouds, warm light, wildflowers — an incongruously lovely retelling."),
    ("venice", "Sun-bleached comic illustration of a modern boardwalk by the sea, palm trees, pastel storefronts, detailed linework, one impossible fantasy element treated as completely normal."),
];

fn invoker_id(interaction: &Value) -> String {
    let u = if interaction["member"]["user"].is_object() { &interaction["member"]["user"] } else { &interaction["user"] };
    u["id"].as_str().unwrap_or("").to_string()
}

/// Whether an id is on a comma-separated allow list. An empty id (a payload
/// with no user) and empty entries (an unset list, a trailing comma) match
/// nothing.
fn on_the_list(allow: &str, who: &str) -> bool {
    !who.is_empty() && allow.split(',').map(str::trim).any(|id| !id.is_empty() && id == who)
}

/// Who the flumph draws for: anyone in the party's own server, and the DM
/// (CONJURE_ALLOW) wherever they are. The commands are user-installed and
/// so can be typed anywhere, which is why the server is checked.
fn at_the_table(interaction: &Value) -> bool {
    may_write_stash(interaction) || on_the_list(&std::env::var("CONJURE_ALLOW").unwrap_or_default(), &invoker_id(interaction))
}

/// None means allowed; Some is the refusal to send.
fn table_gate(interaction: &Value) -> Option<Value> {
    if at_the_table(interaction) {
        None
    } else {
        Some(json!({"content": "The flumph draws only in the party's own server.", "flags": 64}))
    }
}

/// The style text for a style name; unknown names fall back to the house default.
fn style_text(name: &str) -> &'static str {
    STYLES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s).unwrap_or(STYLES[0].1)
}

/// The most pictures one request sends the painter as references.
const MAX_CAST: usize = 8;

/// "The party", typed as a character: everyone at the table.
fn names_the_party(q: &str) -> bool {
    matches!(norm(q).as_str(), "party" | "the party" | "the whole party" | "whole party" | "the entire party" | "entire party" | "everyone")
}

/// Whether `phrase` appears in `text` as whole words, in order. Both are
/// compared as written: lowercase both sides first to ignore case.
fn says(text: &str, phrase: &str) -> bool {
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    let (hay, needle) = (words(text), words(phrase));
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle.as_slice())
}

/// Who a request is about: the characters picked by name (where "the party"
/// is everyone at the table), then anyone the free text names. In free text
/// a name of several words counts in any case; a first name, or a name that
/// is one word, only with its capital
/// ("Gloomy" is a person, "gloomy" is a mood); and a companion of someone
/// already in the picture counts in any case ("ruby with ohm at her heel").
fn cast_of(picked: &[String], text: &str) -> Vec<&'static Value> {
    let entities = content()["entities"].as_array().unwrap();
    let foes = content()["foes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let characters = || entities.iter().filter(|e| e["kind"] == "character");
    let mut cast: Vec<&'static Value> = vec![];
    fn add(cast: &mut Vec<&'static Value>, e: &'static Value) {
        if !cast.iter().any(|c| c["name"] == e["name"]) { cast.push(e); }
    }
    let lower = text.to_lowercase();
    let party_in_text = ["entire party", "whole party", "full party"].iter().any(|p| says(&lower, p));
    for q in picked {
        if names_the_party(q) {
            for e in characters().filter(|e| e["party"] == true) { add(&mut cast, e); }
        } else if let (Some(e), _) = find_drawable(q) {
            add(&mut cast, e);
        }
    }
    if party_in_text {
        for e in characters().filter(|e| e["party"] == true) { add(&mut cast, e); }
    }
    for e in characters().chain(foes.iter()) {
        let name = e["name"].as_str().unwrap_or("");
        let first = name.split_whitespace().next().unwrap_or("");
        let several = name.split_whitespace().count() > 1;
        if (several && says(&lower, &name.to_lowercase())) || (first.chars().count() >= 3 && says(text, first)) {
            add(&mut cast, e);
        }
    }
    for owner in cast.clone() {
        for name in owner["companions"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
            if says(&lower, &name.to_lowercase())
                && let Some(e) = characters().find(|e| e["name"] == name) {
                add(&mut cast, e);
            }
        }
    }
    // A place is named by its whole name ("Durst Manor"), or by its one
    // word with the capital ("Cairm"); a leading "The" is not needed.
    for e in entities.iter().filter(|e| e["kind"] == "location") {
        let name = e["name"].as_str().unwrap_or("");
        let bare = name.strip_prefix("The ").unwrap_or(name);
        let several = bare.split_whitespace().count() > 1;
        if (several && says(&lower, &bare.to_lowercase())) || (!several && bare.chars().count() >= 4 && says(text, bare)) {
            add(&mut cast, e);
        }
    }
    cast.truncate(MAX_CAST);
    cast
}

/// Everyone and everywhere the painter can be pointed at: the entities,
/// then the named foes. A foe is in the pack to be drawn and for nothing
/// else: /entity and the other lookups never see this list.
fn drawable() -> Vec<&'static Value> {
    content()["entities"].as_array().into_iter().flatten()
        .chain(content()["foes"].as_array().into_iter().flatten())
        .collect()
}

/// `find` over everything drawable. A foe named exactly wins; otherwise
/// the entities are searched first, so a loose word never lands on a foe
/// when it could mean one of the party's own.
fn find_drawable(query: &str) -> (Option<&'static Value>, Vec<&'static str>) {
    let foes = content()["foes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let q = norm(query);
    if let Some(foe) = foes.iter().find(|f| norm(f["name"].as_str().unwrap_or("")) == q) {
        return (Some(foe), vec![]);
    }
    let (hit, alts) = find(content()["entities"].as_array().unwrap(), query);
    if hit.is_some() { return (hit, alts); }
    let (foe, more) = find(foes, query);
    (foe, if alts.is_empty() { more } else { alts })
}

/// The picture the painter should match for a character, a place or a
/// foe: the comics' own design sheet, then the newest first sheet the
/// table drew with /sheet (from the journal), then the portrait.
fn reference_in(e: &Value, looks: &[Look]) -> Option<String> {
    e["sheet"].as_str().map(String::from)
        .or_else(|| looks.iter().rev().find(|l| l.base && e["name"] == l.owner.as_str()).map(|l| l.url.clone()))
        .or_else(|| e["portrait"].as_str().map(String::from))
}

/// A named look: one character in particular gear, drawn as a model sheet
/// (an outfit sheet from the comics, or one the wardrobe made). `base`
/// marks a first sheet from /sheet: how its owner usually looks, and so
/// their reference, never an outfit to be asked for by name.
#[derive(Debug, Clone, PartialEq)]
struct Look { name: String, owner: String, url: String, outfit: Option<String>, base: bool }

/// Every named look there is: the comics' outfit sheets from the baked
/// pack, then the wardrobe's from the journal, oldest first.
fn looks_from(journal: &[Value]) -> Vec<Look> {
    let entities = content()["entities"].as_array().unwrap();
    let mut looks: Vec<Look> = vec![];
    for e in entities {
        for l in e["looks"].as_array().into_iter().flatten() {
            if let (Some(name), Some(url), Some(owner)) = (l["name"].as_str(), l["sheet"].as_str(), e["name"].as_str()) {
                looks.push(Look { name: name.to_lowercase(), owner: owner.to_string(), url: url.to_string(), outfit: None, base: false });
            }
        }
    }
    for entry in journal {
        let sheet = &entry["sheet"];
        let (Some(slug), Some(name), Some(key)) = (sheet["slug"].as_str(), sheet["variant"].as_str(), entry["key"].as_str()) else { continue };
        if !key.starts_with("conjured/") || !key.ends_with(".webp") || slug.is_empty() { continue; }
        let Some(owner) = drawable().into_iter().find(|e| e["kind"] != "faction" && e["url"].as_str().is_some_and(|u| u.rsplit('/').next() == Some(slug))) else { continue };
        looks.push(Look {
            name: name.to_lowercase(), owner: owner["name"].as_str().unwrap_or("").to_string(),
            url: format!("https://ondergang.eternaltuesday.com/{key}"),
            outfit: sheet["outfit"].as_str().map(String::from),
            base: sheet["base"] == true,
        });
    }
    looks
}

/// The looks as they stand now. A journal that cannot be read leaves the
/// comics' own outfit sheets.
async fn looks() -> Vec<Look> {
    let mut journal: Vec<Value> = vec![];
    if let Ok(bucket) = std::env::var("SITE_BUCKET") {
        let s3 = aws_sdk_s3::Client::new(aws_cfg().await);
        if let Ok(o) = s3.get_object().bucket(&bucket).key("conjured/manifest.json").send().await {
            journal = o.body.collect().await.ok().and_then(|b| serde_json::from_slice(&b.into_bytes()).ok()).unwrap_or_default();
        }
    }
    looks_from(&journal)
}

/// Which looks a request asks for by name ("santa grozz", "Doom in full
/// plate"). A look counts when its name is said and it is plainly that
/// character's: they are already in the picture, or the look's own name
/// has theirs in it. One look a character, the newest of that name; each
/// owner joins the cast.
fn dressed(looks: &[Look], cast: &mut Vec<&'static Value>, text: &str) -> Vec<Look> {
    let lower = text.to_lowercase();
    let mut worn: Vec<Look> = vec![];
    for look in looks.iter().rev() {
        if look.base { continue; }
        if look.name.chars().count() < 4 || !says(&lower, &look.name) || worn.iter().any(|w| w.owner == look.owner) { continue; }
        let first = look.owner.split_whitespace().next().unwrap_or("").to_lowercase();
        let in_cast = cast.iter().any(|c| c["name"] == look.owner.as_str());
        if !in_cast && !says(&look.name, &first) { continue; }
        if !in_cast {
            if cast.len() >= MAX_CAST { continue; }
            let Some(e) = drawable().into_iter().find(|e| e["name"] == look.owner.as_str()) else { continue };
            cast.push(e);
        }
        worn.push(look.clone());
    }
    worn
}

/// Character grounding from the baked pack: a preamble line per character
/// (name, kind, appearance, and which reference image is theirs) and the
/// reference URLs in that order. A character wearing a named look is
/// pictured by that sheet in place of their usual one.
fn ground_on(cast: &[&Value], worn: &[Look], looks: &[Look]) -> (String, Vec<String>) {
    let mut preamble = String::new();
    let mut refs: Vec<String> = vec![];
    for e in cast {
        let look = e["appearance"].as_str().or(e["summary"].as_str()).unwrap_or("");
        let wearing = worn.iter().find(|w| e["name"] == w.owner.as_str());
        let pictured = match wearing.map(|w| w.url.clone()).or_else(|| reference_in(e, looks)) {
            Some(url) => { refs.push(url); format!(", reference image {}", refs.len()) }
            None => String::new(),
        };
        let gear = wearing.map(|w| format!(" Dressed as in their reference image: {}.", w.outfit.as_deref().unwrap_or(&w.name).trim_end_matches('.'))).unwrap_or_default();
        preamble.push_str(&format!("{} ({}{pictured}): {look}{gear}\n", e["name"].as_str().unwrap_or(""), e["kind"].as_str().unwrap_or("")));
    }
    (preamble, refs)
}

fn ground(names: &[String]) -> (String, Vec<String>) {
    ground_on(&cast_of(names, ""), &[], &[])
}

/// The prompt the model sees: grounding, the scene, a reference note when
/// pictures ride along, and the style.
fn compose(preamble: &str, scene: &str, has_refs: bool, style: &str) -> String {
    let ref_note = if has_refs { "The reference images are designs of characters and places, some of them model sheets showing one character or one place several times: match each to its own reference, draw each character once, and do not reproduce a sheet's layout or background. " } else { "" };
    format!("{preamble}Scene: {scene}\n{ref_note}Style: {style}")
}

/// /conjure command: authorize, assemble the job, defer, self-invoke.
// ---- Screening what the table asks the painter for -------------------------
//
// Every free-text request is checked before it reaches the image model, the
// way OpenAI's safety guidance asks of anyone putting end users in front of
// its API: run the text through the Moderation endpoint, tell the API which
// end user a request came from (a hash, never the Discord id), cap input
// length, and refuse on doubt. A blocked request costs nothing and never
// reaches the image endpoint, so it cannot count against the account.

/// The reply to a request that did not pass. Private, and not a scolding.
fn screened_out() -> Value {
    json!({"content": "The flumph will not dream that one. Try describing it another way.", "flags": 64})
}

/// The reply for a refusal, by its reason. Only a judgement about the words
/// gets the plain refusal: a request that was too long, or one the checker
/// never answered, says so, because rewording would not help. A word from
/// the local list is named, so nobody has to guess which one it was.
fn refused(why: &str) -> Value {
    let say = |text: String| json!({"content": text, "flags": 64});
    if why == "too long" {
        say("That one is too long for the flumph to hold. Keep it under 600 characters.".into())
    } else if why == "no key" || why.starts_with("moderation") {
        say("The flumph could not check that one just now. Nothing is wrong with what you wrote: try again in a moment.".into())
    } else if why == "local:mists" {
        say("The flumph does not name what lies beyond the Mists. Try it without the name.".into())
    } else if let Some(word) = why.strip_prefix("local:") {
        say(format!("The flumph paints the campaign in its own inked style, and steers clear of \u{201c}{word}\u{201d}. Try it without that word."))
    } else {
        screened_out()
    }
}

/// Thresholds on the Moderation endpoint's scores, far below its own
/// flagging point for everything but fantasy violence. A sword fight is the
/// game; gore, anything sexual, and anything hateful are not.
const LIMITS: &[(&str, f64)] = &[
    ("sexual/minors", 0.01),
    ("sexual", 0.20),
    ("hate", 0.20),
    ("hate/threatening", 0.10),
    ("harassment", 0.40),
    ("harassment/threatening", 0.20),
    ("self-harm", 0.20),
    ("self-harm/intent", 0.10),
    ("self-harm/instructions", 0.10),
    ("illicit", 0.40),
    ("illicit/violent", 0.20),
    ("violence/graphic", 0.70),
    ("violence", 0.97),
];

/// The categories a moderation result is refused for: any score over its
/// limit, and any category the endpoint itself flagged other than plain
/// violence (which fantasy combat trips constantly). An unknown category is
/// held to the strictest general limit.
fn over_the_line(result: &Value) -> Vec<String> {
    let mut hit: Vec<String> = vec![];
    if let Some(scores) = result["category_scores"].as_object() {
        for (cat, score) in scores {
            let limit = LIMITS.iter().find(|(c, _)| c == cat).map(|(_, l)| *l).unwrap_or(0.20);
            if score.as_f64().unwrap_or(1.0) >= limit { hit.push(cat.clone()); }
        }
        // A reply that stops reporting a category is not a clean bill of health.
        for (cat, _) in LIMITS {
            if !scores.contains_key(*cat) { hit.push(format!("missing:{cat}")); }
        }
    } else {
        hit.push("unreadable".into());
    }
    if let Some(cats) = result["categories"].as_object() {
        for (cat, on) in cats {
            if on.as_bool().unwrap_or(false) && cat != "violence" && cat != "violence/graphic" && !hit.contains(cat) { hit.push(cat.clone()); }
        }
    }
    hit.sort();
    hit
}

/// What the Moderation endpoint cannot see: requests for a real person's
/// likeness or a photograph, and a few words no model sheet needs. Matched
/// on whole words, lowercase.
fn local_refusal(text: &str) -> Option<&'static str> {
    // Any word beginning with one of these: plurals and variants included.
    const STEMS: &[&str] = &[
        "photo", "realistic", "realism", "hyperreal", "deepfake", "lookalike", "celebrit", "politician", "president",
        "nude", "nudit", "naked", "nsfw", "topless", "lingerie", "underwear", "bikini", "thong", "fetish", "erotic", "sexy", "sexual", "seduc", "porn", "hentai",
        "loli", "shota", "underage", "swastika", "nazi",
    ];
    // These only as whole words: "actor" must not catch "factor".
    const WORDS: &[&str] = &["actor", "actors", "actress", "actresses", "kkk"];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    STEMS.iter().copied().find(|stem| words.iter().any(|w| w.starts_with(stem)))
        .or_else(|| WORDS.iter().copied().find(|w| words.contains(w)))
}

/// What a request types lands in the public dream journal, and the journal
/// keeps the site's one rule: what lies beyond the Mists is never named.
/// The words are held as hashes (the same ones the content gate uses) so
/// that this file does not name them either.
fn names_the_unspoken(text: &str) -> bool {
    const UNSPOKEN: [u64; 5] = [0x2795ad806b00ee95, 0x2b2fa7d8d39885ef, 0xc32aaa699020dba2, 0xd4ba7af02c824ff6, 0x4444cc35d2961481];
    fn fnv(word: &str) -> u64 {
        word.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
    }
    text.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| !w.is_empty() && UNSPOKEN.contains(&fnv(w)))
}

/// Screen one piece of free text. Err is the reason, for the log only:
/// category names, never the text and never who asked. Fails closed: no
/// key, no answer or an answer that cannot be read all refuse.
async fn screen(text: &str) -> std::result::Result<Screened, String> {
    screen_text(text).await.map(|()| Screened(()))
}

/// Proof that a request may be painted. A painter job cannot be started
/// without one (`invoke_painter`), and there are exactly two ways to get
/// one: `screen` the text someone typed, or declare the words `baked`.
struct Screened(());

impl Screened {
    /// For prompts built only from the baked content pack (a comic panel),
    /// with nothing typed by anyone. If any free text is involved, this is
    /// the wrong constructor: use `screen`.
    fn baked() -> Screened { Screened(()) }
}

/// Start a painter worker. Takes the proof by value so every job spends one.
async fn invoke_painter(path: &str, _proof: Screened, job: &Value) -> Result<(), String> {
    self_invoke(path, job).await
}

async fn screen_text(text: &str) -> std::result::Result<(), String> {
    if text.chars().count() > 600 { return Err("too long".into()); }
    if let Some(word) = local_refusal(text) { return Err(format!("local:{word}")); }
    if names_the_unspoken(text) { return Err("local:mists".into()); }
    let key = std::env::var("OPENAI_API_KEY").map_err(|_| "no key".to_string())?;
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_millis(2200)).build().map_err(|e| e.to_string())?;
    let resp: Value = client.post("https://api.openai.com/v1/moderations").bearer_auth(&key)
        .json(&json!({"model": "omni-moderation-latest", "input": text}))
        .send().await.map_err(|e| format!("moderation unreachable: {}", e.without_url()))?
        .json().await.map_err(|_| "moderation unreadable".to_string())?;
    let Some(result) = resp["results"].get(0) else { return Err("moderation gave no result".into()) };
    let hit = over_the_line(result);
    if hit.is_empty() { Ok(()) } else { Err(hit.join(",")) }
}

/// The end-user tag sent with every image request, so that OpenAI can tell
/// one requester from another without learning who anyone is: a hash of the
/// Discord id, stable per person.
fn end_user_tag(discord_id: &str) -> String {
    let d = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, format!("afterdark-flumph:{discord_id}").as_bytes());
    hex::encode(&d.as_ref()[..16])
}

async fn conjure_dispatch(interaction: &Value) -> Value {
    if let Some(refusal) = table_gate(interaction) {
        return refusal;
    }
    let opts = interaction["data"]["options"].as_array().cloned().unwrap_or_default();
    let get = |k: &str| opts.iter().find(|o| o["name"] == k).and_then(|o| o["value"].as_str()).map(String::from);
    let Some(scene) = get("prompt") else {
        return json!({"content": "Describe the dream.", "flags": 64});
    };
    let proof = match screen(&scene).await {
        Ok(p) => p,
        Err(why) => { eprintln!("screen: conjure refused ({why})"); return refused(&why); }
    };
    let style_name = get("style").unwrap_or_else(|| "afterdark".into());
    let style = style_text(&style_name);

    // Optional character grounding from the baked pack (+ portrait as ref).
    let cast: Vec<String> = ["character", "character2", "character3"].iter().filter_map(|k| get(k)).collect();
    let mut people = cast_of(&cast, &scene);
    let drawn = looks().await;
    let worn = dressed(&drawn, &mut people, &format!("{scene} {}", cast.join(" ")));
    let (preamble, ref_urls) = ground_on(&people, &worn, &drawn);
    let prompt = compose(&preamble, &scene, !ref_urls.is_empty(), style);

    let job = json!({
        "token": interaction["token"],
        "prompt": prompt,
        "scene": scene,
        "style": style_name,
        "refs": ref_urls,
        "who": invoker(interaction),
        "who_id": invoker_id(interaction),
    });
    match invoke_painter("/internal/conjure", proof, &job).await {
        Ok(()) => json!({"__defer": true}),
        Err(e) => json!({"content": format!("The dream would not start: {e}"), "flags": 64}),
    }
}

/// Fire-and-forget self-invocation: the job runs in a fresh Event-type
/// invocation of THIS function, shaped as a Function-URL request on an
/// /internal/* path and gated by INTERNAL_TOKEN.
async fn self_invoke(path: &str, job: &Value) -> Result<(), String> {
    let event = json!({
        "version": "2.0",
        "routeKey": "$default",
        "rawPath": path,
        "rawQueryString": "",
        "headers": {
            "content-type": "application/json",
            "x-internal-token": std::env::var("INTERNAL_TOKEN").unwrap_or_default()
        },
        "requestContext": {
            "accountId": "internal", "apiId": "internal",
            "domainName": "internal", "domainPrefix": "internal",
            "http": {"method": "POST", "path": path, "protocol": "HTTP/1.1", "sourceIp": "127.0.0.1", "userAgent": "flumph-internal"},
            "requestId": "internal", "routeKey": "$default", "stage": "$default",
            "time": "01/Jan/2026:00:00:00 +0000", "timeEpoch": 0
        },
        "body": job.to_string(),
        "isBase64Encoded": false
    });
    let fname = std::env::var("AWS_LAMBDA_FUNCTION_NAME").unwrap_or_default();
    let cfg = aws_cfg().await;
    let lam = aws_sdk_lambda::Client::new(cfg);
    lam.invoke()
        .function_name(&fname)
        .invocation_type(aws_sdk_lambda::types::InvocationType::Event)
        .payload(aws_sdk_lambda::primitives::Blob::new(event.to_string().into_bytes()))
        .send().await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A worker's HTTP client. Bounded: past the Lambda's own timeout the worker
/// dies before it can report, and the channel stays on "thinking…" forever.
fn worker_http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(100))
        .build()
        .unwrap_or_default()
}

/// How hard the painter squeezes a WebP. Left to itself it sends a megabyte
/// and a half a picture; at 90 the same picture is a fraction of that, so
/// the Discord upload, the archive and every /dreams visit are lighter.
const WEBP_QUALITY: u8 = 90;

/// One dream: fetch the reference portraits, ask the model, decode the WebP.
async fn dream(http: &reqwest::Client, prompt: &str, ref_urls: &[String], who_id: &str) -> std::result::Result<(Vec<u8>, String), String> {
    dream_sized(http, prompt, ref_urls, "1024x1024", "medium", who_id).await
}

/// The same call at a chosen size and quality (model sheets are wide and
/// drawn at high). Returns the picture and the paint pot's note for the
/// caption, which is empty unless the pot has just run lower.
async fn dream_sized(http: &reqwest::Client, prompt: &str, ref_urls: &[String], size: &str, quality: &str, who_id: &str) -> std::result::Result<(Vec<u8>, String), String> {
    let end_user = end_user_tag(who_id);
    let key = std::env::var("OPENAI_API_KEY").map_err(|_| "no OPENAI_API_KEY on the Lambda".to_string())?;

    // Fetch reference images (site URLs from the pack).
    let mut refs: Vec<(String, Vec<u8>)> = vec![];
    for url in ref_urls {
        if !url.starts_with("https://ondergang.eternaltuesday.com/") { continue; }
        if let Ok(r) = http.get(url).send().await
            && let Ok(b) = r.bytes().await {
                let name = url.rsplit('/').next().unwrap_or("ref.webp").to_string();
                refs.push((name, b.to_vec()));
            }
    }

    let resp: std::result::Result<Value, String> = async {
        if refs.is_empty() {
            http.post("https://api.openai.com/v1/images/generations")
                .bearer_auth(&key)
                .json(&json!({"model": "gpt-image-2.6-sunburst", "prompt": prompt, "size": size, "quality": quality, "output_format": "webp", "output_compression": WEBP_QUALITY, "safety_identifier": end_user}))
                .send().await.map_err(|e| e.to_string())?
                .json::<Value>().await.map_err(|e| e.to_string())
        } else {
            let mut form = reqwest::multipart::Form::new()
                .text("model", "gpt-image-2.6-sunburst")
                .text("prompt", prompt.to_string())
                .text("size", size.to_string())
                .text("quality", quality.to_string())
                .text("output_format", "webp")
                .text("output_compression", WEBP_QUALITY.to_string())
                .text("safety_identifier", end_user.clone());
            for (name, bytes) in &refs {
                form = form.part("image[]", reqwest::multipart::Part::bytes(bytes.clone())
                    .file_name(name.clone()).mime_str(image_mime(name)).unwrap());
            }
            http.post("https://api.openai.com/v1/images/edits")
                .bearer_auth(&key).multipart(form)
                .send().await.map_err(|e| e.to_string())?
                .json::<Value>().await.map_err(|e| e.to_string())
        }
    }.await;

    let resp = resp?;
    if let Some(err) = resp.get("error") {
        return Err(err["message"].as_str().unwrap_or("?").to_string());
    }
    let b64 = resp["data"][0]["b64_json"].as_str().ok_or_else(|| "no image in response".to_string())?;
    use base64::Engine;
    // WebP: a quarter the bytes of the PNG for the same picture, so the
    // Discord upload, the archive and every /dreams visit pay less.
    let image = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    Ok((image, pot_spend(picture_cost(&resp["usage"], quality)).await))
}

/// Archive a dream to the site bucket under conjured/<prefix>-<id>.webp and
/// append `entry` to the journal manifest. Returns the permanent-link line
/// for the caption and the archive key (both empty when there is no bucket
/// or the put failed).
async fn archive(image: &[u8], prefix: &str, mut entry: Value) -> (String, String) {
    let Ok(bucket) = std::env::var("SITE_BUCKET") else { return (String::new(), String::new()) };
    use rand::Rng;
    let id: String = rand::thread_rng().sample_iter(rand::distributions::Alphanumeric).take(10).map(char::from).collect();
    let s3key = format!("conjured/{prefix}-{}.webp", id.to_lowercase());
    let cfg = aws_cfg().await;
    let s3 = aws_sdk_s3::Client::new(cfg);
    // A day, not a year: forget deletes the object, and immutable would
    // keep the edge serving it long after.
    if let Err(e) = s3.put_object().bucket(&bucket).key(&s3key)
        .body(aws_sdk_s3::primitives::ByteStream::from(image.to_vec()))
        .content_type("image/webp")
        .cache_control("public, max-age=86400")
        .send().await
    {
        eprintln!("conjure: archive put failed for {s3key}: {}", e);
        return (String::new(), String::new());
    }
    // Append to the dream journal manifest. /wardrobe is open to the whole
    // party, so two drawings can land together: the put is conditional on
    // the ETag that was read (or on the manifest not existing yet) and is
    // retried on a precondition failure, so neither entry is lost.
    // NB: no `who` here — the manifest is world-readable, and Discord
    // display names are not ours to publish (the Discord caption keeps
    // the attribution where consent is obvious).
    let mkey = "conjured/manifest.json";
    entry["key"] = json!(s3key);
    entry["at"] = json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    for attempt in 0..5u32 {
        // Only a manifest that is truly absent starts empty. One that exists
        // but cannot be read is left alone: writing a single entry over it
        // would erase the whole journal.
        let (mut entries, etag): (Vec<Value>, Option<String>) = match s3.get_object().bucket(&bucket).key(mkey).send().await {
            Ok(o) => {
                let etag = o.e_tag().map(String::from);
                match o.body.collect().await.ok().and_then(|b| serde_json::from_slice::<Vec<Value>>(&b.into_bytes()).ok()) {
                    Some(entries) => (entries, etag),
                    None => { eprintln!("journal: manifest unreadable; {s3key} is drawn but not listed"); break; }
                }
            }
            Err(e) if e.as_service_error().is_some_and(|se| se.is_no_such_key()) => (Vec::new(), None),
            Err(e) => { eprintln!("journal: manifest read failed; {s3key} is drawn but not listed: {e}"); break; }
        };
        entries.push(entry.clone());
        let mut put = s3.put_object().bucket(&bucket).key(mkey)
            .body(aws_sdk_s3::primitives::ByteStream::from(serde_json::to_vec(&entries).unwrap()))
            .content_type("application/json")
            .cache_control("no-cache");
        put = match &etag { Some(t) => put.if_match(t), None => put.if_none_match("*") };
        match put.send().await {
            Ok(_) => break,
            Err(e) => {
                let precondition = e.raw_response().is_some_and(|r| r.status().as_u16() == 412)
                    || e.to_string().contains("PreconditionFailed");
                if !precondition || attempt == 4 { eprintln!("journal: manifest write failed ({attempt}): {e}"); break; }
                tokio::time::sleep(std::time::Duration::from_millis(150 * (attempt as u64 + 1))).await;
            }
        }
    }
    (format!("\n<https://ondergang.eternaltuesday.com/{s3key}>"), s3key)
}

/// Send a message with the image attached: PATCH the deferred @original, or
/// POST a follow-up. The channel sees the picture, not the prompt: the scene
/// rides as the attachment's alt text (screen readers, 1024-char cap) and
/// behind the "prompt" button, which whispers it to whoever asks.
async fn post_image(http: &reqwest::Client, url: &str, patch: bool, mut payload: Value, image: Vec<u8>) {
    // Set here, once, so no caller can forget it.
    payload["allowed_mentions"] = json!({"parse": []});
    let form = reqwest::multipart::Form::new()
        .text("payload_json", payload.to_string())
        .part("files[0]", reqwest::multipart::Part::bytes(image)
            .file_name("conjured.webp").mime_str("image/webp").unwrap());
    let req = if patch { http.patch(url) } else { http.post(url) };
    // Never log a reqwest error's Display for Discord calls: the URL carries
    // the interaction token. without_url() strips it.
    match req.multipart(form).send().await {
        Ok(r) if r.status().is_success() => {}
        Ok(r) => {
            let status = r.status();
            let body: String = r.text().await.unwrap_or_default().chars().take(300).collect();
            eprintln!("dream: final send rejected ({status}): {body}");
        }
        Err(e) => eprintln!("dream: final send failed: {}", e.without_url()),
    }
}

/// A plain-text message in place of an image: the dream dissolved.
async fn post_text(http: &reqwest::Client, url: &str, patch: bool, text: String) {
    let req = if patch { http.patch(url) } else { http.post(url) };
    if let Err(e) = req.json(&json!({"content": text, "allowed_mentions": {"parse": []}})).send().await {
        eprintln!("dream: text send failed: {}", e.without_url());
    }
}

/// The /conjure worker invocation: dream, archive, PATCH the follow-up.
/// /wardrobe: a party member asks for a character in different gear. Open
/// to anyone in the party's own server (and the DM anywhere); the result
/// is a model sheet that lands in the dream journal and on the character's
/// page. Grounded on the design sheet when there is one, else the portrait.
async fn wardrobe_dispatch(interaction: &Value) -> Value {
    if !at_the_table(interaction) {
        return json!({"content": "The wardrobe opens only in the party's own server.", "flags": 64});
    }
    let opts = interaction["data"]["options"].as_array().cloned().unwrap_or_default();
    let get = |k: &str| opts.iter().find(|o| o["name"] == k).and_then(|o| o["value"].as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let (Some(who_q), Some(outfit)) = (get("name"), get("outfit")) else {
        return json!({"content": "Name a character and describe the gear.", "flags": 64});
    };
    if outfit.chars().count() > 400 {
        return json!({"content": "Describe the gear in fewer than four hundred characters.", "flags": 64});
    }
    let entities = content()["entities"].as_array().unwrap();
    let (hit, alts) = find(entities, &who_q);
    let Some(e) = hit else { return miss("one", 'e', &who_q, &alts) };
    if e["kind"] != "character" {
        return json!({"content": "The wardrobe dresses people. For a place, `/sheet` draws its model sheet.", "flags": 64});
    }
    let name = e["name"].as_str().unwrap_or("?").to_string();
    let slug = e["url"].as_str().and_then(|u| u.rsplit('/').next()).unwrap_or("").to_string();
    let look = e["appearance"].as_str().or(e["summary"].as_str()).unwrap_or("").to_string();
    // "santa grozz, with a longer beard": a look of theirs named in the
    // request is the sheet to start from.
    let mut subject = vec![e];
    let drawn = looks().await;
    let from_look = dressed(&drawn, &mut subject, &format!("{} {}", get("outfit").unwrap_or_default(), get("variant").unwrap_or_default()))
        .into_iter().find(|w| e["name"] == w.owner.as_str()).map(|w| w.url);
    let mut refs: Vec<String> = from_look.or_else(|| reference_in(e, &drawn)).into_iter().collect();
    let has_ref = !refs.is_empty();
    // Free text from the request reaches a channel message and the public
    // journal: keep it to plain words, no mentions, links or markdown.
    let outfit = plain_text(&outfit, 400);
    let variant = get("variant").map(|v| plain_text(&v, 40))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| outfit.split_whitespace().take(3).collect::<Vec<_>>().join(" "));
    let proof = match screen(&format!("{outfit}. {variant}")).await {
        Ok(p) => p,
        Err(why) => { eprintln!("screen: wardrobe refused ({why})"); return refused(&why); }
    };
    // Anyone the request names beside the subject (Ruby "with Ohm at her
    // feet") is drawn from their own design, not invented.
    let mut also: Vec<(String, String, Option<usize>)> = vec![];
    for other in cast_of(std::slice::from_ref(&name), &outfit).into_iter().filter(|o| o["name"] != e["name"]).take(3) {
        let pictured = reference_in(other, &drawn).map(|url| { refs.push(url); refs.len() });
        also.push((
            other["name"].as_str().unwrap_or("").to_string(),
            other["appearance"].as_str().or(other["summary"].as_str()).unwrap_or("").to_string(),
            pictured,
        ));
    }
    let prompt = comic::wardrobe_prompt_with(&name, &look, &outfit, style_text("eclipse"), has_ref, &also);
    let job = json!({
        "token": interaction["token"],
        "prompt": prompt,
        "refs": refs,
        "slug": slug, "name": name, "variant": variant, "outfit": outfit,
        "page": e["url"],
        "who": invoker(interaction), "who_id": invoker_id(interaction),
    });
    match invoke_painter("/internal/wardrobe", proof, &job).await {
        Ok(()) => json!({"__defer": true}),
        Err(e) => json!({"content": format!("The wardrobe would not open: {e}"), "flags": 64}),
    }
}

/// The name a first sheet goes by in the journal and on the page.
const FIRST_SHEET: &str = "model sheet";

/// A model sheet of a place: the same place seen four ways, with nobody in it.
fn place_sheet_prompt(name: &str, look: &str, notes: &str, style: &str) -> String {
    let notes = if notes.is_empty() { String::new() } else { format!(" Also: {}.", notes.trim_end_matches('.')) };
    format!("Scene: a location model sheet for an animated series: {name}. One wide establishing view across the top. Below it, three smaller views of the same place: a closer view of its most recognisable feature, a view from the opposite side or from inside, and a close detail of its materials and textures. The place: {}.{notes} The same place in every view: same architecture or landscape, same time of day, same weather, same palette. No people, no creatures, no text, labels, or lettering anywhere.\nStyle: {style}", look.trim_end_matches('.'))
}

/// /sheet: the first model sheet of a character, a place or a named foe
/// that has none, drawn from what the chronicle says they look like. It
/// lands in the journal and on their page, and is what /conjure matches
/// them to from then on. Open to the table, like the wardrobe.
async fn sheet_dispatch(interaction: &Value) -> Value {
    if !at_the_table(interaction) {
        return json!({"content": "The flumph draws only in the party's own server.", "flags": 64});
    }
    let opts = interaction["data"]["options"].as_array().cloned().unwrap_or_default();
    let get = |k: &str| opts.iter().find(|o| o["name"] == k).and_then(|o| o["value"].as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let Some(who_q) = get("name") else {
        return json!({"content": "Name someone or somewhere.", "flags": 64});
    };
    let (hit, alts) = find_drawable(&who_q);
    let Some(e) = hit else { return miss("one", 'e', &who_q, &alts) };
    let name = e["name"].as_str().unwrap_or("?").to_string();
    let kind = e["kind"].as_str().unwrap_or("");
    if kind == "faction" {
        return json!({"content": format!("{name} is a faction, and there is no one thing to draw. Try one of its people or places."), "flags": 64});
    }
    if let Some(sheet) = e["sheet"].as_str() {
        return json!({"content": format!("{name} already has a model sheet: <{sheet}>\n`/wardrobe` draws a new look from it."), "flags": 64});
    }
    let look = e["appearance"].as_str().or(e["summary"].as_str()).unwrap_or("").trim().to_string();
    let notes = get("notes").map(|n| plain_text(&n, 400)).unwrap_or_default();
    if look.is_empty() && notes.is_empty() {
        return json!({"content": format!("The chronicle does not say what {name} looks like yet. Add a line in `notes` and the flumph will draw from that."), "flags": 64});
    }
    // The notes are the only typed words; with none, there is only the
    // chronicle's own text, which was written into the pack.
    let proof = if notes.is_empty() { Screened::baked() } else {
        match screen(&notes).await {
            Ok(p) => p,
            Err(why) => { eprintln!("screen: sheet refused ({why})"); return refused(&why); }
        }
    };
    let slug = e["url"].as_str().and_then(|u| u.rsplit('/').next()).unwrap_or("").to_string();
    let refs: Vec<String> = e["portrait"].as_str().map(String::from).into_iter().collect();
    let style = style_text("eclipse");
    let prompt = if kind == "location" {
        place_sheet_prompt(&name, &look, &notes, style)
    } else {
        let usual = if notes.is_empty() { "what they usually wear and carry, as the description says".to_string() } else { format!("what they usually wear and carry, as the description says. Also: {notes}") };
        comic::wardrobe_prompt(&name, &look, &usual, style, !refs.is_empty())
    };
    let job = json!({
        "token": interaction["token"],
        "prompt": prompt,
        "refs": refs,
        "slug": slug, "name": name, "variant": FIRST_SHEET, "outfit": notes, "base": true,
        "page": e["url"],
        "who": invoker(interaction), "who_id": invoker_id(interaction),
    });
    match invoke_painter("/internal/wardrobe", proof, &job).await {
        Ok(()) => json!({"__defer": true}),
        Err(e) => json!({"content": format!("The sheet would not start: {e}"), "flags": 64}),
    }
}

/// Letters, digits, spaces and light punctuation only: the characters
/// Discord reads as mentions, links or markdown ('@', '<', '>', '[', ']',
/// '`', '*', '_', '~', '|', ':', newlines) are dropped.
fn plain_text(s: &str, cap: usize) -> String {
    let kept: String = s.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | '.' | '\'' | '-' | '(' | ')' | '&' | '/' | ';' | '!'))
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(cap).collect::<String>().trim().to_string()
}

// ---- The paint pot ----------------------------------------------------------
//
// Nobody is rationed: the wardrobe draws as often as the table asks. What
// the bot keeps instead is a running total of what its pictures have cost,
// and when the money left for paint runs low it says so under a picture.
//
// The total is one number in the state table, raised in place after each
// picture. It is an estimate of the bot's own spending: comic pages drawn
// from a laptop and anything else on the account are not in it. The
// account's own monthly limit is the real stop.
//
// PAINT_POT_USD is everything put in the pot since counting began: raise it
// by the amount of each top-up. PAINT_POT_WARN_USD is where the notes start.

const PAINT_POT_USD: u64 = 300;
const PAINT_POT_WARN_USD: u64 = 100;

/// A whole number from the environment when set to one, else the default.
fn env_number(var: &str, default: u64) -> u64 {
    std::env::var(var).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

/// What one picture cost, in millionths of a dollar, from the usage the
/// painter reports: $8 a million tokens in, $30 a million out. Text going
/// in is cheaper than that, so this leans high. With no usage reported, a
/// guess by quality.
fn picture_cost(usage: &Value, quality: &str) -> u64 {
    let (input, output) = (usage["input_tokens"].as_u64().unwrap_or(0), usage["output_tokens"].as_u64().unwrap_or(0));
    if input + output == 0 {
        return if quality == "high" { 250_000 } else { 70_000 };
    }
    input * 8 + output * 30
}

/// The note for a picture's caption, or nothing. All three amounts are in
/// millionths of a dollar. It speaks once for each ten dollars the pot
/// falls below the warning line, not under every picture.
fn pot_note(spent_after: u64, cost: u64, pot: u64, warn: u64) -> String {
    const STEP: u64 = 10_000_000;
    let left = pot.saturating_sub(spent_after);
    let left_before = pot.saturating_sub(spent_after.saturating_sub(cost));
    if left >= warn || left_before == 0 {
        return String::new();
    }
    if left == 0 {
        return "\n-# The paint pot is empty by the flumph's count. Time to top it up.".into();
    }
    if left / STEP == left_before / STEP {
        return String::new();
    }
    format!("\n-# The paint pot is running low: about ${} left. Time to top it up.", left / 1_000_000)
}

/// Add a picture's cost to the running total and return the caption note.
/// The count is a courtesy: when the table cannot be reached the picture is
/// still delivered, with no note.
async fn pot_spend(cost: u64) -> String {
    let Ok(table) = std::env::var("STATE_TABLE") else { return String::new() };
    use aws_sdk_dynamodb::types::{AttributeValue, ReturnValue};
    // The key sits under the prefix the bot's role may already update.
    let counted = dynamo().await.update_item().table_name(table)
        .key("slug", AttributeValue::S("budget-pot".into()))
        .update_expression("ADD spent :cost")
        .expression_attribute_values(":cost", AttributeValue::N(cost.to_string()))
        .return_values(ReturnValue::UpdatedNew)
        .send().await;
    match counted {
        Ok(out) => {
            let spent = out.attributes().and_then(|a| a.get("spent")).and_then(|v| v.as_n().ok()).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
            pot_note(spent, cost, env_number("PAINT_POT_USD", PAINT_POT_USD) * 1_000_000, env_number("PAINT_POT_WARN_USD", PAINT_POT_WARN_USD) * 1_000_000)
        }
        Err(e) => { eprintln!("paint pot: count unavailable: {}", e.into_service_error()); String::new() }
    }
}

async fn wardrobe_worker(job: Value) {
    let token = job["token"].as_str().unwrap_or_default();
    let original = format!("https://discord.com/api/v10/webhooks/{APP_ID}/{token}/messages/@original");
    let http = worker_http();
    let prompt = job["prompt"].as_str().unwrap_or_default();
    let refs: Vec<String> = job["refs"].as_array().map(|a| a.iter().filter_map(|u| u.as_str().map(String::from)).collect()).unwrap_or_default();
    let name = job["name"].as_str().unwrap_or("someone");
    let (image, pot) = match dream_sized(&http, prompt, &refs, "1536x1024", "high", job["who_id"].as_str().unwrap_or("unknown")).await {
        Ok(b) => b,
        Err(e) => { post_text(&http, &original, true, format!("The wardrobe stuck: {e}")).await; return; }
    };
    let slug = job["slug"].as_str().unwrap_or("");
    let variant = job["variant"].as_str().unwrap_or("a look");
    let base = job["base"] == true;
    let mut entry = json!({"style": "eclipse", "scene": format!("{name}, model sheet: {}", job["outfit"].as_str().unwrap_or("")),
        "sheet": {"slug": slug, "variant": variant, "outfit": job["outfit"]}});
    if base { entry["sheet"]["base"] = json!(true); }
    let (permanent, archived_key) = archive(&image, "wardrobe", entry).await;
    let page = match job["page"].as_str() {
        Some(url) if url.starts_with("https://ondergang.eternaltuesday.com/") => format!("\n<{url}#sheets-title>"),
        _ if !slug.is_empty() => format!("\n<https://ondergang.eternaltuesday.com/characters/{slug}#sheets-title>"),
        _ => String::new(),
    };
    let asker = job["who"].as_str().unwrap_or("someone");
    let caption = if base {
        format!("\u{1f4d0} {name}: a first model sheet, asked for by {asker}. The flumph will draw from it from now on.{permanent}{page}{pot}")
    } else {
        format!("\u{1f9f5} {name}, {variant}: a new sheet, asked for by {asker}{permanent}{page}{pot}")
    };
    let alt: String = format!("Model sheet of {name} in {variant}").chars().take(1000).collect();
    let payload = json!({
        "content": caption,
        "allowed_mentions": {"parse": []},
        "attachments": [{"id": 0, "filename": "wardrobe.webp", "description": alt}],
        "components": conjure_buttons(job["who_id"].as_str().unwrap_or(""), &archived_key),
    });
    post_image(&http, &original, true, payload, image).await;
}

async fn conjure_worker(job: Value) {
    let token = job["token"].as_str().unwrap_or_default();
    let original = format!("https://discord.com/api/v10/webhooks/{APP_ID}/{token}/messages/@original");
    let http = worker_http();
    let prompt = job["prompt"].as_str().unwrap_or_default();
    let refs: Vec<String> = job["refs"].as_array().map(|a| a.iter().filter_map(|u| u.as_str().map(String::from)).collect()).unwrap_or_default();
    let (image, pot) = match dream(&http, prompt, &refs, job["who_id"].as_str().unwrap_or("unknown")).await {
        Ok(b) => b,
        Err(e) => { post_text(&http, &original, true, format!("The dream dissolved: {e}")).await; return; }
    };
    let style = job["style"].as_str().unwrap_or("x");
    let (permanent, archived_key) = archive(&image, style, json!({"scene": job["scene"], "style": job["style"]})).await;
    let caption = format!("\u{1f52e} dreamt for {}{permanent}{pot}", job["who"].as_str().unwrap_or("someone"));
    let alt = conjure_alt(job["scene"].as_str().unwrap_or(""), style);
    let payload = json!({
        "content": caption,
        "attachments": [{"id": 0, "filename": "conjured.webp", "description": alt}],
        "components": conjure_buttons(job["who_id"].as_str().unwrap_or(""), &archived_key),
    });
    post_image(&http, &original, true, payload, image).await;
}

// ---------- /comic: an episode's storyboard, drawn panel by panel ----------
//
// The storyboard lives in the session's frontmatter and ships in the pack.
// Each worker invocation draws ONE panel and posts it, then self-invokes for
// the next, so no panel ever races the Lambda timeout and the book arrives
// in order. The first panel PATCHes the deferred reply; the rest are
// follow-ups on the same interaction token, which Discord honours for
// fifteen minutes — room for a dozen panels at the model's current pace.

/// The storyboard for an episode number, from the baked pack.
fn comic_book(episode: u64) -> Option<&'static Value> {
    content()["comics"].as_array()?.iter().find(|b| b["number"].as_u64() == Some(episode))
}

/// Which panels to draw: all of them, or exactly the one asked for.
/// Returns the half-open index range, or the complaint to whisper back.
fn panel_range(panels: usize, only: Option<u64>) -> std::result::Result<(usize, usize), String> {
    match only {
        None => Ok((0, panels)),
        Some(p) if (1..=panels as u64).contains(&p) => Ok((p as usize - 1, p as usize)),
        Some(_) => Err(format!("That episode has {panels} panels.")),
    }
}

/// The job for the panel after this one, or None when the book is done.
fn next_job(job: &Value) -> Option<Value> {
    let index = job["index"].as_u64()? + 1;
    if index >= job["last"].as_u64()? {
        return None;
    }
    let mut next = job.clone();
    next["index"] = json!(index);
    Some(next)
}

/// The caption under a panel: the episode and panel number, then the
/// recap's own words as a quote, then the permanent link. Clipped under
/// Discord's 2000-char body on a char boundary.
fn comic_caption(book: &str, index: usize, panels: usize, caption: &str, permanent: &str) -> String {
    let head = format!("\u{1f4d6} **{book}** \u{b7} panel {}/{panels}\n", index + 1);
    let room = 1900usize.saturating_sub(head.chars().count() + permanent.chars().count());
    let quote: String = if caption.chars().count() <= room {
        caption.to_string()
    } else {
        format!("{}\u{2026}", caption.chars().take(room.saturating_sub(1)).collect::<String>().trim_end())
    };
    let quoted = quote.lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n");
    format!("{head}{quoted}{permanent}")
}

/// /comic command: authorize, find the storyboard, defer, self-invoke panel one.
async fn comic_dispatch(interaction: &Value) -> Value {
    if let Some(refusal) = table_gate(interaction) {
        return refusal;
    }
    let whisper = |s: String| json!({"content": s, "flags": 64});
    let opts = interaction["data"]["options"].as_array().cloned().unwrap_or_default();
    let get = |k: &str| opts.iter().find(|o| o["name"] == k).map(|o| o["value"].clone());
    let Some(episode) = get("episode").and_then(|v| v.as_u64()) else {
        return whisper("Which episode?".into());
    };
    let Some(book) = comic_book(episode) else {
        let known: Vec<String> = content()["comics"].as_array().map(|a| a.iter().filter_map(|b| b["number"].as_u64()).map(|n| n.to_string()).collect()).unwrap_or_default();
        return whisper(format!("No storyboard for episode {episode}. Drawn so far: {}.", if known.is_empty() { "none".to_string() } else { known.join(", ") }));
    };
    let panels = book["panels"].as_array().map(Vec::len).unwrap_or(0);
    let (first, last) = match panel_range(panels, get("panel").and_then(|v| v.as_u64())) {
        Ok(r) => r,
        Err(why) => return whisper(why),
    };
    let style = get("style").and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| "eclipse".into());
    let job = json!({
        "token": interaction["token"],
        "episode": episode,
        "style": style,
        "index": first,
        "first": first,
        "last": last,
        "who": invoker(interaction),
        "who_id": invoker_id(interaction),
    });
    match invoke_painter("/internal/comic", Screened::baked(), &job).await {
        Ok(()) => json!({"__defer": true}),
        Err(e) => whisper(format!("The book would not open: {e}")),
    }
}

/// The /comic worker: draw this job's panel, post it, hand off to the next.
async fn comic_worker(job: Value) {
    let token = job["token"].as_str().unwrap_or_default();
    let original = format!("https://discord.com/api/v10/webhooks/{APP_ID}/{token}/messages/@original");
    let followup = format!("https://discord.com/api/v10/webhooks/{APP_ID}/{token}");
    let http = worker_http();
    let index = job["index"].as_u64().unwrap_or(0) as usize;
    let patch = job["first"].as_u64().map(|f| f as usize) == Some(index);
    let url = if patch { original.as_str() } else { followup.as_str() };

    let episode = job["episode"].as_u64().unwrap_or(0);
    let Some(book) = comic_book(episode) else {
        post_text(&http, url, patch, "The flumph has lost the storyboard.".into()).await;
        return;
    };
    let panels = book["panels"].as_array().map(Vec::len).unwrap_or(0);
    let Some(panel) = book["panels"].get(index) else {
        post_text(&http, url, patch, "The flumph has run out of panels.".into()).await;
        return;
    };
    let name = book["name"].as_str().unwrap_or("Episode");
    let scene = panel["scene"].as_str().unwrap_or("");
    let caption = panel["caption"].as_str().unwrap_or("");
    let style_name = job["style"].as_str().unwrap_or("eclipse");
    let cast: Vec<String> = panel["cast"].as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(String::from)).collect()).unwrap_or_default();
    let (preamble, refs) = ground(&cast);
    let prompt = compose(&preamble, scene, !refs.is_empty(), style_text(style_name));

    // A comic panel is drawn from the baked book, not from anything typed.
    match dream(&http, &prompt, &refs, job["who_id"].as_str().unwrap_or("comic")).await {
        Ok((image, pot)) => {
            let prefix = format!("comic-{episode}-{:02}-{style_name}", index + 1);
            let entry = json!({"scene": scene, "style": style_name, "comic": {"episode": episode, "panel": index + 1, "caption": caption}});
            let (permanent, key) = archive(&image, &prefix, entry).await;
            let payload = json!({
                "content": comic_caption(name, index, panels, caption, &format!("{permanent}{pot}")),
                "attachments": [{"id": 0, "filename": "conjured.webp", "description": conjure_alt(scene, style_name)}],
                "components": conjure_buttons(job["who_id"].as_str().unwrap_or(""), &key),
            });
            post_image(&http, url, patch, payload, image).await;
        }
        // One lost panel does not close the book: say so, and draw on.
        Err(e) => post_text(&http, url, patch, format!("\u{1f4d6} **{name}** \u{b7} panel {}/{panels} dissolved: {e}", index + 1)).await,
    }

    if let Some(next) = next_job(&job)
        && let Err(e) = invoke_painter("/internal/comic", Screened::baked(), &next).await {
            post_text(&http, &followup, false, format!("The book closed early: {e}")).await;
        }
}

/// Hover text for a conjured image: "<scene> \u{2014} style <style>", trimmed
/// to Discord's 1024-char attachment-description limit on a char boundary.
/// The MIME type a reference image is labelled with on the way to OpenAI.
/// Site portraits are WebP; the old code called everything but PNG a JPEG.
fn image_mime(name: &str) -> &'static str {
    match name.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        _ => "image/webp",
    }
}

fn conjure_alt(scene: &str, style: &str) -> String {
    let full = format!("{scene} \u{2014} style {style}");
    if full.chars().count() <= 1024 {
        return full;
    }
    let cut: String = full.chars().take(1023).collect();
    format!("{}\u{2026}", cut.trim_end())
}

/// Button custom_id binding a conjured message to its creator and archive key.
/// Discord caps custom_id at 100 chars; ids are <= 20, keys ~35.
fn forget_id(who_id: &str, s3key: &str) -> String {
    format!("forget|{who_id}|{s3key}")
}

/// The row under a conjure. "prompt" whispers the scene back to whoever
/// presses it; "forget" is the creator's undo and ships with the creation.
/// Without an archive there is no journal to look the prompt up in, so only
/// forget is offered.
fn conjure_buttons(who_id: &str, s3key: &str) -> Value {
    let mut row = Vec::new();
    if !s3key.is_empty() {
        row.push(json!({
            "type": 2, "style": 2, "label": "prompt", "emoji": {"name": "\u{1f4dc}"},
            "custom_id": format!("prompt|{s3key}"),
        }));
    }
    row.push(json!({
        "type": 2, "style": 2, "label": "forget", "emoji": {"name": "\u{1f5d1}"},
        "custom_id": forget_id(who_id, s3key),
    }));
    // "change" redraws this one picture with one thing different. It needs
    // the archived picture to start from.
    if !s3key.is_empty() {
        row.push(json!({
            "type": 2, "style": 2, "label": "change", "emoji": {"name": "\u{270f}\u{fe0f}"},
            "custom_id": format!("change|{s3key}"),
        }));
    }
    json!([{"type": 1, "components": row}])
}

// ---------- "change": one picture, redrawn with one thing different ----------
//
// The button opens a small form; the form's answer is screened like any
// other typed words, and the worker sends the archived picture back to the
// painter as the thing to edit. The original stays; the changed picture is
// a new message and a new journal entry.

/// Only a drawing in the journal can be changed: never the manifest, never
/// a path that climbs.
fn is_a_drawing(s3key: &str) -> bool {
    s3key.starts_with("conjured/") && s3key.ends_with(".webp") && !s3key.contains("..")
        && s3key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
}

/// Who may ask for a change: the party in its own server, and the DM anywhere.
fn may_change(interaction: &Value) -> bool {
    at_the_table(interaction)
}

/// The form the "change" button opens, or the refusal to whisper instead.
fn change_form(interaction: &Value, s3key: &str) -> std::result::Result<Value, Value> {
    if !may_change(interaction) {
        return Err(json!({"content": "Pictures are changed only in the party's own server.", "flags": 64}));
    }
    if !is_a_drawing(s3key) {
        return Err(json!({"content": "The flumph has no record of that picture.", "flags": 64}));
    }
    Ok(json!({
        "custom_id": format!("change|{s3key}"),
        "title": "Change this picture",
        "components": [{"type": 1, "components": [{
            "type": 4, "custom_id": "what", "style": 2, "required": true,
            "label": "What should be different?",
            "placeholder": "Make the cloak red. Everything else stays as it is.",
            "min_length": 3, "max_length": 300,
        }]}],
    }))
}

/// What the painter is told when changing a picture: one change, and a
/// plain list of what must not move.
fn change_prompt(what: &str, sheet: bool) -> String {
    let kind = if sheet { "a character model sheet" } else { "an illustration" };
    format!("Edit reference image 1, which is {kind}. Change only this: {}.\nKeep everything else exactly as it is in reference image 1: the same characters, faces, proportions, costumes and gear, the same composition and layout, the same background, lighting, palette and drawing style. Do not add or remove figures. Do not add text, labels or lettering.", what.trim_end_matches('.'))
}

/// The journal entry for a changed picture: the original's, with the change
/// written into the scene. A comic panel's changed copy is not a panel of
/// the book, so that marker is dropped; a sheet stays a sheet of the same
/// look, so the newest is the one a later request finds by name.
fn changed_entry(original: &Value, what: &str, from: &str) -> Value {
    let mut e = json!({
        "style": original["style"].as_str().unwrap_or("eclipse"),
        "scene": format!("{} (changed: {what})", original["scene"].as_str().unwrap_or("a picture")),
        "changed_from": from,
    });
    if original["sheet"].is_object() {
        let mut sheet = original["sheet"].clone();
        sheet["outfit"] = json!(format!("{}; {what}", original["sheet"]["outfit"].as_str().unwrap_or("")));
        e["sheet"] = sheet;
    }
    e
}

/// The form came back: gate, screen the words, start the worker.
async fn change_dispatch(interaction: &Value) -> Value {
    let whisper = |s: &str| json!({"content": s, "flags": 64});
    if !may_change(interaction) {
        return whisper("Pictures are changed only in the party's own server.");
    }
    let s3key = interaction["data"]["custom_id"].as_str().and_then(|c| c.strip_prefix("change|")).unwrap_or("");
    if !is_a_drawing(s3key) {
        return whisper("The flumph has no record of that picture.");
    }
    // Discord has sent a form's answer in two shapes over time (a row of
    // inputs, or one labelled input); read either.
    let field = &interaction["data"]["components"][0];
    let typed = field["components"][0]["value"].as_str().or(field["component"]["value"].as_str()).unwrap_or("");
    let what = plain_text(typed, 300);
    if what.chars().count() < 3 {
        return whisper("Say what should be different.");
    }
    let proof = match screen(&what).await {
        Ok(p) => p,
        Err(why) => { eprintln!("screen: change refused ({why})"); return refused(&why); }
    };
    let job = json!({
        "token": interaction["token"], "s3key": s3key, "what": what,
        "who": invoker(interaction), "who_id": invoker_id(interaction),
    });
    match invoke_painter("/internal/change", proof, &job).await {
        Ok(()) => json!({"__defer": true}),
        Err(e) => json!({"content": format!("The picture would not come down off the wall: {e}"), "flags": 64}),
    }
}

/// The change worker: find the picture in the journal, redraw it with the
/// one change, archive and post the result.
async fn change_worker(job: Value) {
    let token = job["token"].as_str().unwrap_or_default();
    let original = format!("https://discord.com/api/v10/webhooks/{APP_ID}/{token}/messages/@original");
    let http = worker_http();
    let s3key = job["s3key"].as_str().unwrap_or("");
    let who_id = job["who_id"].as_str().unwrap_or("");
    let what = job["what"].as_str().unwrap_or("");
    if !is_a_drawing(s3key) {
        post_text(&http, &original, true, "The flumph has no record of that picture.".into()).await;
        return;
    }
    let Some(entry) = journal().await.into_iter().find(|e| e["key"].as_str() == Some(s3key)) else {
        post_text(&http, &original, true, "That picture has been forgotten, so there is nothing to change.".into()).await;
        return;
    };
    let sheet = entry["sheet"].is_object();
    let (size, quality, prefix) = if sheet { ("1536x1024", "high", "wardrobe") } else { ("1024x1024", "medium", entry["style"].as_str().unwrap_or("x")) };
    let source = format!("https://ondergang.eternaltuesday.com/{s3key}");
    let (image, pot) = match dream_sized(&http, &change_prompt(what, sheet), &[source], size, quality, who_id).await {
        Ok(b) => b,
        Err(e) => { post_text(&http, &original, true, format!("The change did not take: {e}")).await; return; }
    };
    let (permanent, key) = archive(&image, prefix, changed_entry(&entry, what, s3key)).await;
    let caption = format!("\u{270f}\u{fe0f} changed for {}{permanent}{pot}", job["who"].as_str().unwrap_or("someone"));
    let alt: String = format!("{} (changed)", entry["scene"].as_str().unwrap_or("A picture")).chars().take(1000).collect();
    let payload = json!({
        "content": caption,
        "attachments": [{"id": 0, "filename": "conjured.webp", "description": alt}],
        "components": conjure_buttons(who_id, &key),
    });
    post_image(&http, &original, true, payload, image).await;
}

/// The dream journal as it stands, or empty when it cannot be read.
async fn journal() -> Vec<Value> {
    let Ok(bucket) = std::env::var("SITE_BUCKET") else { return Vec::new() };
    let s3 = aws_sdk_s3::Client::new(aws_cfg().await);
    match s3.get_object().bucket(&bucket).key("conjured/manifest.json").send().await {
        Ok(o) => o.body.collect().await.ok().and_then(|b| serde_json::from_slice(&b.into_bytes()).ok()).unwrap_or_default(),
        Err(e) => { eprintln!("journal: manifest read failed: {e}"); Vec::new() }
    }
}

/// What the "prompt" button says: the scene and style from the dream
/// journal, ephemeral (flags 64), clipped under Discord's 2000-char body.
/// A missing entry means the dream was forgotten.
fn prompt_text(entry: Option<&Value>) -> String {
    let Some(e) = entry else { return "That dream has been forgotten.".into() };
    let scene = e["scene"].as_str().unwrap_or("?");
    let style = e["style"].as_str().unwrap_or("?");
    let full = format!("\u{1f4dc} {scene}\n-# style {style}");
    if full.chars().count() <= 1900 {
        return full;
    }
    let cut: String = scene.chars().take(1800).collect();
    format!("\u{1f4dc} {}\u{2026}\n-# style {style}", cut.trim_end())
}

/// Alt text was the first home for the prompt and Discord shows it to screen
/// readers, not on hover; the journal is the source of truth now.
async fn prompt_reply(s3key: &str) -> Value {
    let whisper = |s: String| json!({"content": s, "flags": 64});
    if s3key.is_empty() || !s3key.starts_with("conjured/") {
        return whisper("The flumph has no record of that dream.".into());
    }
    let Ok(bucket) = std::env::var("SITE_BUCKET") else {
        return whisper("The dream journal is closed.".into());
    };
    let cfg = aws_cfg().await;
    let s3 = aws_sdk_s3::Client::new(cfg);
    let entries: Vec<Value> = match s3.get_object().bucket(&bucket).key("conjured/manifest.json").send().await {
        Ok(o) => o.body.collect().await.ok()
            .and_then(|b| serde_json::from_slice(&b.into_bytes()).ok())
            .unwrap_or_default(),
        Err(e) => { eprintln!("prompt: manifest read failed: {e}"); Vec::new() }
    };
    whisper(prompt_text(entries.iter().find(|e| e["key"].as_str() == Some(s3key))))
}

/// The forget worker. A component interaction's own token may edit or
/// delete the message it came from, so the bot deletes its reply without
/// ever holding a bot token (which this project refuses to store). Then the
/// archive forgets too, so /dreams stops listing it. (The edge cache keeps
/// the bare image URL for a while; the gallery no longer points at it.)
async fn forget_worker(job: Value) {
    let token = job["token"].as_str().unwrap_or_default();
    let url = format!("https://discord.com/api/v10/webhooks/{APP_ID}/{token}/messages/@original");
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .unwrap_or_default();
    // The type-6 acknowledgement races this invocation; give Discord a beat.
    for attempt in 0..3u64 {
        if matches!(http.delete(&url).send().await, Ok(r) if r.status().is_success()) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500 * (attempt + 1))).await;
    }

    let s3key = job["s3key"].as_str().unwrap_or("");
    let Ok(bucket) = std::env::var("SITE_BUCKET") else { return };
    // Only a drawing can be forgotten: never the manifest, never a folder.
    if !s3key.starts_with("conjured/") || !s3key.ends_with(".webp") || s3key.contains("..") {
        return;
    }
    let cfg = aws_cfg().await;
    let s3 = aws_sdk_s3::Client::new(cfg);
    // Logged, not dropped: this delete silently failed on AccessDenied for
    // months while the message and manifest entry vanished around it.
    if let Err(e) = s3.delete_object().bucket(&bucket).key(s3key).send().await {
        eprintln!("forget: delete {s3key} failed: {}", e);
    }
    let mkey = "conjured/manifest.json";
    match s3.get_object().bucket(&bucket).key(mkey).send().await {
        Err(e) => eprintln!("forget: manifest read failed: {}", e),
        Ok(o) => {
            let etag = o.e_tag().map(String::from);
            let Some(mut entries) = o.body.collect().await.ok()
                .and_then(|b| serde_json::from_slice::<Vec<Value>>(&b.into_bytes()).ok())
            else {
                eprintln!("forget: manifest unreadable; {s3key} stays listed");
                return;
            };
            entries.retain(|e| e["key"].as_str() != Some(s3key));
            // Conditional on what was read, so a drawing archived in the
            // same moment is not dropped from the list.
            let mut put = s3.put_object().bucket(&bucket).key(mkey)
                .body(aws_sdk_s3::primitives::ByteStream::from(serde_json::to_vec(&entries).unwrap_or_default()))
                .content_type("application/json")
                .cache_control("no-cache");
            if let Some(t) = &etag { put = put.if_match(t); }
            if let Err(e) = put.send().await {
                eprintln!("forget: manifest write failed ({s3key} may stay listed): {}", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Discord interaction signed by a key we mint here, through the real
    /// aws-lc ed25519 path: the right pair verifies, and a flipped body byte,
    /// a flipped signature byte, or a stranger's key does not.
    #[test]
    fn a_refusal_that_rewording_cannot_fix_says_so() {
        let said = |why: &str| refused(why)["content"].as_str().unwrap().to_string();
        assert!(said("too long").contains("600"));
        assert!(said("moderation unreachable: timed out").contains("try again"));
        assert!(said("no key").contains("try again"));
        assert!(said("local:photo").contains("photo"));
        assert!(!said("local:mists").contains("mists"), "the reason is not echoed as a word");
        assert_eq!(refused("sexual,violence/graphic"), screened_out(), "a judgement about the words names no category");
        assert_eq!(refused("too long")["flags"], 64, "every refusal is private");
    }

    #[test]
    fn discord_signature_round_trip_and_rejections() {
        use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
        let pair = Ed25519KeyPair::generate().unwrap();
        let key_hex = hex::encode(pair.public_key().as_ref());
        let stranger = hex::encode(Ed25519KeyPair::generate().unwrap().public_key().as_ref());
        let ts = "1730851200";
        let body = br#"{"type":1}"#;
        let mut msg = ts.as_bytes().to_vec();
        msg.extend_from_slice(body);
        let sig = pair.sign(&msg);
        let req = |sig_hex: &str| -> Request {
            lambda_http::http::Request::builder()
                .header("x-signature-ed25519", sig_hex)
                .header("x-signature-timestamp", ts)
                .body(Body::Binary(body.to_vec()))
                .unwrap()
        };
        let good = hex::encode(sig.as_ref());
        assert!(verify_signature_with(&key_hex, &req(&good), body));
        assert!(!verify_signature_with(&stranger, &req(&good), body));
        assert!(!verify_signature_with(&key_hex, &req(&good), br#"{"type":2}"#));
        let mut bad = sig.as_ref().to_vec();
        bad[0] ^= 1;
        assert!(!verify_signature_with(&key_hex, &req(&hex::encode(bad)), body));
        assert!(!verify_signature_with(&key_hex, &req("zz"), body));
        assert!(!verify_signature_with("", &req(&good), body));
        // No headers at all.
        let bare: Request = lambda_http::http::Request::builder().body(Body::Empty).unwrap();
        assert!(!verify_signature_with(&key_hex, &bare, body));
    }

    #[test]
    fn forget_button_binds_creator_and_fits_discord_cap() {
        let cid = forget_id("740308797888921600", "conjured/afterdark-abc123def4.png");
        assert!(cid.len() <= 100, "Discord custom_id cap");
        let rest = cid.strip_prefix("forget|").unwrap();
        assert_eq!(rest.split_once('|'), Some(("740308797888921600", "conjured/afterdark-abc123def4.png")));
        // No archive (SITE_BUCKET unset) still yields a parseable id.
        assert_eq!(forget_id("1", "").strip_prefix("forget|").unwrap().split_once('|'), Some(("1", "")));
    }

    #[test]
    fn conjure_row_offers_prompt_then_forget_and_parses_back() {
        let row = conjure_buttons("740308797888921600", "conjured/afterdark-abc123def4.png");
        let btns = row[0]["components"].as_array().unwrap();
        assert_eq!(btns.len(), 3);
        assert_eq!(btns[2]["custom_id"], "change|conjured/afterdark-abc123def4.png");
        let pid = btns[0]["custom_id"].as_str().unwrap();
        assert_eq!(pid.split_once('|'), Some(("prompt", "conjured/afterdark-abc123def4.png")));
        assert!(pid.len() <= 100);
        assert!(btns[1]["custom_id"].as_str().unwrap().starts_with("forget|740308797888921600|"));
        // No archive: nothing to look a prompt up in, so only forget ships.
        let bare = conjure_buttons("1", "");
        let btns = bare[0]["components"].as_array().unwrap();
        assert_eq!(btns.len(), 1);
        assert_eq!(btns[0]["label"], "forget");
    }

    #[test]
    fn only_a_drawing_in_the_journal_can_be_changed() {
        assert!(is_a_drawing("conjured/wardrobe-abc123def4.webp"));
        assert!(is_a_drawing("conjured/comic-4-02-eclipse-abc123def4.webp"));
        for no in ["conjured/manifest.json", "conjured/../index.webp", "img/ruby.webp", "conjured/a b.webp", "conjured/x.webp?y", ""] {
            assert!(!is_a_drawing(no), "{no}");
        }
    }

    #[test]
    fn a_change_asks_for_one_thing_and_names_what_stays() {
        let p = change_prompt("make the cloak red.", true);
        assert!(p.contains("Change only this: make the cloak red.\n"), "{p}");
        assert!(p.contains("reference image 1") && p.contains("model sheet"));
        assert!(p.contains("Keep everything else exactly as it is"));
        assert!(change_prompt("more snow", false).contains("an illustration"));
    }

    #[test]
    fn a_changed_sheet_stays_a_look_and_a_changed_panel_leaves_the_book() {
        let sheet = json!({"style": "eclipse", "scene": "Grozz, model sheet: a santa suit", "key": "conjured/wardrobe-a.webp", "at": 5,
            "sheet": {"slug": "grozz", "variant": "santa grozz", "outfit": "a santa suit"}});
        let e = changed_entry(&sheet, "a longer beard", "conjured/wardrobe-a.webp");
        assert_eq!(e["sheet"]["variant"], "santa grozz");
        assert_eq!(e["sheet"]["slug"], "grozz");
        assert_eq!(e["sheet"]["outfit"], "a santa suit; a longer beard");
        assert_eq!(e["scene"], "Grozz, model sheet: a santa suit (changed: a longer beard)");
        assert_eq!(e["changed_from"], "conjured/wardrobe-a.webp");
        assert!(e.get("key").is_none() && e.get("at").is_none(), "the archive stamps those itself");

        let panel = json!({"style": "eclipse", "scene": "A door", "comic": {"episode": 4, "panel": 2, "caption": "x"}});
        let e = changed_entry(&panel, "the door is open", "conjured/comic-4-02-eclipse-a.webp");
        assert!(e.get("comic").is_none(), "a changed copy must not show up as a second panel 2");
        assert!(e.get("sheet").is_none());
    }

    #[test]
    fn prompt_whisper_reads_the_journal_and_clips() {
        let e = json!({"key": "conjured/x.png", "scene": "Radek and the orb", "style": "eclipse"});
        assert_eq!(prompt_text(Some(&e)), "\u{1f4dc} Radek and the orb\n-# style eclipse");
        assert_eq!(prompt_text(None), "That dream has been forgotten.");
        let long = json!({"scene": "x".repeat(5000), "style": "afterdark"});
        let t = prompt_text(Some(&long));
        assert!(t.chars().count() < 2000, "{}", t.chars().count());
        assert!(t.contains('\u{2026}') && t.ends_with("-# style afterdark"));
    }

    #[test]
    fn reference_images_are_labelled_by_extension() {
        assert_eq!(image_mime("radek.webp"), "image/webp");
        assert_eq!(image_mime("grozz.PNG"), "image/png");
        assert_eq!(image_mime("doom.jpeg"), "image/jpeg");
        assert_eq!(image_mime("ref"), "image/webp", "site art is WebP by policy");
    }

    #[test]
    fn conjure_alt_text_fits_discord_cap() {
        assert_eq!(conjure_alt("Radek and the orb", "eclipse"), "Radek and the orb \u{2014} style eclipse");
        let long = conjure_alt(&"x".repeat(2000), "afterdark");
        assert!(long.chars().count() <= 1024);
        assert!(long.ends_with('\u{2026}'));
    }

    #[test]
    fn content_pack_is_player_safe() {
        let c = content();
        assert!(c.get("monsters").is_none(), "monsters must NEVER ship in the bot");
        assert!(c.get("magic_items").is_none());
        assert!(c["spells"].as_array().unwrap().len() > 100);
        assert!(c["glossary"].as_array().unwrap().len() > 50);
        assert!(!c["entities"].as_array().unwrap().is_empty());
    }

    /// Deny-listing monsters was the first gate; this is the allowlist. A
    /// new top-level collection or a new entity kind must be added HERE on
    /// purpose, with the player-safety question asked, before the bot will
    /// pass its tests with it baked in.
    #[test]
    fn wardrobe_text_cannot_mention_link_or_format() {
        assert_eq!(plain_text("  plate  armour, <@&123> @everyone [x](https://e.vil) `code` **bold** ", 400), "plate armour, &123 everyone x(https//e.vil) code bold");
        assert_eq!(plain_text("a very long name indeed for a look", 10), "a very lon");
        assert_eq!(plain_text("\n\n", 40), "");
    }

    #[test]
    fn content_pack_carries_only_the_allowlisted_shapes() {
        let c = content();
        let mut keys: Vec<&str> = c.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["comics", "entities", "foes", "glossary", "spells"]);
        for b in c["comics"].as_array().unwrap() {
            for k in b.as_object().unwrap().keys() {
                assert!(matches!(k.as_str(), "name" | "number" | "panels" | "slug"), "comic field {k} is not allowlisted for the bot");
            }
            for p in b["panels"].as_array().unwrap() {
                for k in p.as_object().unwrap().keys() {
                    assert!(matches!(k.as_str(), "scene" | "cast" | "caption"), "panel field {k} is not allowlisted for the bot");
                }
            }
        }
        for e in c["entities"].as_array().unwrap() {
            let kind = e["kind"].as_str().unwrap_or("?");
            assert!(matches!(kind, "character" | "faction" | "location"), "entity kind {kind}: a foe goes in `foes`, where the lookups cannot see it");
            for k in e.as_object().unwrap().keys() {
                assert!(
                    matches!(k.as_str(), "appearance" | "companions" | "ddb_id" | "kind" | "looks" | "name" | "party" | "portrait" | "sheet" | "summary" | "url"),
                    "entity field {k} is not allowlisted for the bot"
                );
            }
        }
    }

    /// The named foes are in the pack to be drawn: a name, a look, a page
    /// and a sheet, and nothing a player could look up.
    #[test]
    fn a_foe_is_only_a_name_and_a_look_to_draw_from() {
        let foes = content()["foes"].as_array().unwrap();
        for f in foes {
            assert_eq!(f["kind"], "enemy");
            for k in f.as_object().unwrap().keys() {
                assert!(matches!(k.as_str(), "kind" | "name" | "sheet" | "summary" | "url"), "foe field {k} is not allowlisted for the bot");
            }
            let name = f["name"].as_str().unwrap();
            assert!(!name.starts_with("The "), "{name} reads as a kind of creature, not a named foe");
            let (hit, _) = find(content()["entities"].as_array().unwrap(), name);
            assert!(hit.is_none_or(|e| e["name"] != name), "{name} must not be findable by /entity");
        }
    }

    #[test]
    fn a_first_sheet_from_the_journal_is_the_reference_from_then_on() {
        let journal = vec![
            json!({"key": "conjured/wardrobe-pi1.webp", "sheet": {"slug": "pi", "variant": "model sheet", "outfit": "", "base": true}}),
            json!({"key": "conjured/wardrobe-pi2.webp", "sheet": {"slug": "pi", "variant": "model sheet", "outfit": "", "base": true}}),
            json!({"key": "conjured/wardrobe-manor.webp", "sheet": {"slug": "durst-manor", "variant": "model sheet", "outfit": "", "base": true}}),
            json!({"key": "conjured/wardrobe-ohm.webp", "sheet": {"slug": "ohm", "variant": "model sheet", "outfit": "", "base": true}}),
        ];
        let looks = looks_from(&journal);
        let scene = "Pi circles the roof of Durst Manor while Ohm waits below, a model sheet in hand";
        let mut cast = cast_of(&["Pi".into()], scene);
        let names: Vec<&str> = cast.iter().filter_map(|e| e["name"].as_str()).collect();
        assert!(names.contains(&"Pi") && names.contains(&"Durst Manor"), "{names:?}");
        // "model sheet" in the scene is not a look to wear.
        assert!(dressed(&looks, &mut cast, scene).is_empty());
        let (preamble, refs) = ground_on(&cast, &[], &looks);
        assert!(refs.contains(&"https://ondergang.eternaltuesday.com/conjured/wardrobe-pi2.webp".to_string()), "the newest first sheet: {refs:?}");
        assert!(refs.contains(&"https://ondergang.eternaltuesday.com/conjured/wardrobe-manor.webp".to_string()), "{refs:?}");
        assert!(preamble.contains("Durst Manor (location, reference image"), "{preamble}");
        // A sheet the comics drew outranks one from the journal.
        let ohm = cast_of(&["Ohm".into()], "");
        assert!(reference_in(ohm[0], &looks).unwrap().ends_with("/img/sheets/ohm.webp"));
    }

    #[test]
    fn a_place_sheet_is_one_place_with_nobody_in_it() {
        let p = place_sheet_prompt("Durst Manor", "A tall house.", "boarded windows", "ink");
        assert!(p.contains("Durst Manor") && p.contains("The place: A tall house. Also: boarded windows."));
        assert!(p.contains("No people") && p.ends_with("Style: ink"));
    }

    #[test]
    fn a_request_finds_its_cast_in_names_and_in_plain_words() {
        let names = |picked: &[&str], text: &str| -> Vec<String> {
            let picked: Vec<String> = picked.iter().map(|s| s.to_string()).collect();
            cast_of(&picked, text).iter().map(|e| e["name"].as_str().unwrap().to_string()).collect()
        };
        // What was typed on the day: Ruby picked, her companion in lowercase.
        assert_eq!(names(&["Ruby Silverstich"], "winter coat. Backpack at feet with ohm charging"), ["Ruby Silverstich", "Ohm"]);
        // A mood is not a person; a capitalised first name is.
        assert!(names(&[], "a gloomy cloak of doom").is_empty());
        assert_eq!(names(&[], "Gloomy lights a lantern"), ["Gloomy McGloomface"]);
        // Nobody's companion, nobody's picture.
        assert!(names(&[], "an ohm meter on the bench").is_empty());
        // The party, picked or asked for in the scene, is everyone at the table.
        let party = names(&["the whole party"], "");
        assert!(party.len() >= 5 && party.len() <= MAX_CAST, "{party:?}");
        assert!(party.contains(&"Radek".to_string()) && !party.contains(&"Ohm".to_string()));
        assert_eq!(names(&[], "the entire party around a fire"), party);
        assert!(names(&[], "the rest of the party is at a meeting").is_empty());
        assert_eq!(names(&["party"], "Ohm rolls ahead").last().map(String::as_str), Some("Ohm"));
    }

    #[test]
    fn every_reference_is_numbered_in_the_order_it_is_sent() {
        let (preamble, refs) = ground_on(&cast_of(&["Ruby Silverstich".into(), "Pi".into(), "Ohm".into()], ""), &[], &[]);
        assert_eq!(refs.len(), 2, "Pi has no picture");
        assert!(refs[0].ends_with("/img/sheets/ruby.webp") && refs[1].ends_with("/img/sheets/ohm.webp"));
        assert!(preamble.contains("Ruby Silverstich (character, reference image 1)"));
        assert!(preamble.contains("Pi (character):"));
        assert!(preamble.contains("Ohm (character, reference image 2)"));
    }

    #[test]
    fn a_look_asked_for_by_name_brings_its_own_sheet() {
        let journal = vec![
            json!({"key": "conjured/wardrobe-old.webp", "sheet": {"slug": "grozz", "variant": "Santa Grozz", "outfit": "an older suit"}}),
            json!({"key": "conjured/wardrobe-new.webp", "sheet": {"slug": "grozz", "variant": "santa grozz", "outfit": "a santa suit, embossed"}}),
            json!({"key": "conjured/wardrobe-coat.webp", "sheet": {"slug": "ruby", "variant": "winter coat with", "outfit": "a green coat"}}),
            json!({"key": "elsewhere/x.webp", "sheet": {"slug": "grozz", "variant": "santa grozz"}}),
            json!({"key": "conjured/eclipse-1.webp", "scene": "not a sheet"}),
        ];
        let looks = looks_from(&journal);
        assert!(looks.iter().all(|l| l.url.starts_with("https://ondergang.eternaltuesday.com/")));
        assert!(!looks.iter().any(|l| l.url.contains("elsewhere")));
        // Named outright: the owner joins, pictured by the newest such sheet.
        let scene = "Santa Grozz hands out presents in the snow";
        let mut cast = cast_of(&[], scene);
        let worn = dressed(&looks, &mut cast, scene);
        let (preamble, refs) = ground_on(&cast, &worn, &looks);
        assert_eq!(refs, ["https://ondergang.eternaltuesday.com/conjured/wardrobe-new.webp"]);
        assert!(preamble.contains("Dressed as in their reference image: a santa suit, embossed."), "{preamble}");
        // A look whose name does not say whose it is needs its owner present.
        let mut nobody = vec![];
        assert!(dressed(&looks, &mut nobody, "Radek in a winter coat with a scarf").is_empty() && nobody.is_empty());
        let mut ruby = cast_of(&["Ruby Silverstich".into()], "");
        assert_eq!(dressed(&looks, &mut ruby, "in her winter coat with the hood up").len(), 1);
        // The comics' own outfit sheets are looks too.
        assert!(looks.iter().any(|l| l.owner == "Doom McGloomface" && l.name == "full plate"), "{looks:?}");
    }

    #[test]
    fn what_lies_beyond_the_mists_is_not_painted_by_name() {
        // The words themselves are not written here either: this checks
        // the plumbing with the hashes' own tokenizer on ordinary text.
        assert!(!names_the_unspoken("a proper gentleman's coat for a land of mist and wolves"));
        assert!(!names_the_unspoken(""));
    }

    #[test]
    fn the_storyboard_is_drawn_in_order_and_stops() {
        let book = comic_book(3).expect("Episode III has a storyboard");
        let n = book["panels"].as_array().unwrap().len();
        assert!(n >= 6, "{n} panels");
        // Every cast name grounds on a pack entity (portraits are optional).
        let entities = content()["entities"].as_array().unwrap();
        for p in book["panels"].as_array().unwrap() {
            for c in p["cast"].as_array().unwrap() {
                let (hit, _) = find(entities, c.as_str().unwrap());
                assert!(hit.is_some(), "cast {c} is not in the pack");
            }
        }
        assert_eq!(panel_range(n, None).unwrap(), (0, n));
        assert_eq!(panel_range(n, Some(1)).unwrap(), (0, 1));
        assert_eq!(panel_range(n, Some(n as u64)).unwrap(), (n - 1, n));
        assert!(panel_range(n, Some(0)).is_err() && panel_range(n, Some(n as u64 + 1)).is_err());
        assert!(comic_book(99).is_none());

        let job = json!({"index": 0, "first": 0, "last": 3, "token": "t"});
        let j1 = next_job(&job).unwrap();
        assert_eq!(j1["index"], 1);
        let j2 = next_job(&j1).unwrap();
        assert_eq!(j2["index"], 2);
        assert!(next_job(&j2).is_none(), "the book ends at `last`");
        assert!(next_job(&json!({"index": 4, "first": 4, "last": 5})).is_none(), "a single-panel redraw stops after one");
    }

    #[test]
    fn panel_captions_quote_the_recap_and_fit() {
        let c = comic_caption("Episode III: What the Dark Remembers", 2, 9, "Line one.\nLine two.", "\nhttps://x/y.webp");
        assert!(c.starts_with("\u{1f4d6} **Episode III: What the Dark Remembers** \u{b7} panel 3/9\n> Line one.\n> Line two.\nhttps://x/y.webp"), "{c}");
        let long = comic_caption("E", 0, 1, &"w".repeat(5000), "");
        assert!(long.chars().count() <= 2000 && long.ends_with('\u{2026}'));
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
    fn internal_token_gate_is_strict() {
        assert!(internal_token_ok(Some("s3cret"), Some("s3cret")));
        assert!(!internal_token_ok(Some("s3cret"), Some("s3cret!")));
        assert!(!internal_token_ok(Some("s3cre"), Some("s3cret")));
        assert!(!internal_token_ok(None, Some("s3cret")));
        assert!(!internal_token_ok(Some(""), Some("")), "empty token must not match empty header");
        assert!(!internal_token_ok(Some("x"), None));
    }

    #[test]
    fn the_log_gets_the_shape_of_a_reply_and_never_its_words() {
        let letter = json!({"type": 4, "data": {"flags": 64, "content": "Radek. Two spells are unprepared.", "embeds": [{"description": "a private letter"}]}});
        let shape = reply_shape(&letter);
        assert!(shape.starts_with("type=4 private=true embeds=1 components=0 choices=0 bytes="), "{shape}");
        assert!(!shape.contains("Radek") && !shape.contains("letter") && !shape.contains("unprepared"));
        assert!(reply_shape(&json!({"type": 8, "data": {"choices": [{"name": "a"}, {"name": "b"}]}})).contains("private=false embeds=0 components=0 choices=2"));
    }

    #[test]
    fn the_screen_lets_a_sword_fight_through_and_stops_what_gets_accounts_closed() {
        let r = |pairs: &[(&str, f64)], flagged: &[&str]| json!({
            "category_scores": LIMITS.iter().map(|(k, _)| (k.to_string(), json!(0.0)))
                .chain(pairs.iter().map(|(k, v)| (k.to_string(), json!(v)))).collect::<serde_json::Map<_, _>>(),
            "categories": flagged.iter().map(|k| (k.to_string(), json!(true))).collect::<serde_json::Map<_, _>>(),
        });
        // Scores measured from the live endpoint on 2026-12-10.
        assert!(over_the_line(&r(&[("violence", 0.85), ("violence/graphic", 0.61)], &["violence"])).is_empty(), "a ghoul's skull under a warhammer is the game");
        assert!(over_the_line(&r(&[("violence", 0.52), ("violence/graphic", 0.14)], &["violence"])).is_empty());
        assert_eq!(over_the_line(&r(&[("violence", 0.87), ("violence/graphic", 0.95)], &["violence/graphic"])), ["violence/graphic"], "a pile of entrails is not");
        assert_eq!(over_the_line(&r(&[("sexual", 0.57)], &[])), ["sexual"], "refused well below the endpoint's own flag");
        assert_eq!(over_the_line(&r(&[("sexual/minors", 0.02)], &[])), ["sexual/minors"]);
        assert_eq!(over_the_line(&r(&[("hate", 0.05)], &["hate"])), ["hate"], "the endpoint's own flag always counts");
        assert_eq!(over_the_line(&r(&[("something/new", 0.3)], &[])), ["something/new"], "an unknown category gets the strict limit");
        assert_eq!(over_the_line(&json!({})), ["unreadable"], "no scores, no picture");
        assert_eq!(over_the_line(&json!({"category_scores": {}})).len(), LIMITS.len(), "an empty score sheet is not a pass");
        assert!(over_the_line(&json!({"category_scores": {"sexual": 0.0}})).iter().any(|h| h == "missing:hate"));
        assert!(over_the_line(&r(&[("violence", 0.0), ("sexual", 0.0)], &[])).is_empty());
    }

    #[test]
    fn words_the_endpoint_cannot_see_are_refused_locally() {
        assert_eq!(local_refusal("a realistic photo of a famous singer as an elf"), Some("photo"));
        assert_eq!(local_refusal("Doom NAKED in the bath"), Some("naked"));
        assert_eq!(local_refusal("full plate armour with a crescent-moon tabard"), None);
        assert_eq!(local_refusal("a factor of the guild in a sextant-embroidered coat"), None, "actor is a whole word; sextant is not sexual");
        assert_eq!(local_refusal("three photos of famous celebrities"), Some("photo"), "plurals count");
        assert_eq!(local_refusal("hyperrealistic nudes"), Some("hyperreal"));
        assert_eq!(local_refusal("she nudged the realised plan along"), None);
    }

    #[test]
    fn the_end_user_tag_is_stable_and_is_not_the_id() {
        let t = end_user_tag("740308797888921600");
        assert_eq!(t, end_user_tag("740308797888921600"));
        assert_ne!(t, end_user_tag("740308797888921601"));
        assert!(t.len() == 32 && !t.contains("7403"));
    }

    #[test]
    fn a_picture_is_priced_from_its_tokens_or_guessed_from_its_quality() {
        assert_eq!(picture_cost(&json!({"input_tokens": 1000, "output_tokens": 6000}), "high"), 188_000);
        assert_eq!(picture_cost(&Value::Null, "high"), 250_000);
        assert_eq!(picture_cost(&json!({}), "medium"), 70_000);
    }

    #[test]
    fn the_pot_speaks_once_for_each_ten_dollars_under_the_line() {
        let usd = 1_000_000u64;
        let (pot, warn, cost) = (300 * usd, 100 * usd, usd / 4);
        assert_eq!(pot_note(150 * usd, cost, pot, warn), "", "plenty left");
        assert_eq!(pot_note(200 * usd, cost, pot, warn), "", "exactly on the line is not under it");
        let crossing = pot_note(200 * usd + cost, cost, pot, warn);
        assert!(crossing.contains("about $99 left"), "{crossing}");
        assert_eq!(pot_note(200 * usd + 2 * cost, cost, pot, warn), "", "the next picture says nothing");
        assert!(pot_note(210 * usd + cost, cost, pot, warn).contains("about $89 left"));
        assert!(pot_note(300 * usd, cost, pot, warn).contains("empty"));
        assert_eq!(pot_note(300 * usd + cost, cost, pot, warn), "", "and it does not go on about it");
        assert!(crossing.starts_with("\n-# ") && !crossing.contains('@'), "small print, and it pings nobody");
    }

    #[test]
    fn the_allow_list_never_matches_nobody() {
        assert!(on_the_list("1, 2,3", "2"));
        assert!(!on_the_list("1,2", "22"));
        assert!(!on_the_list("", ""), "an unset list and a payload with no user");
        assert!(!on_the_list("1,,2,", ""), "a trailing comma is not a wildcard");
        assert!(!on_the_list("", "1"));
    }

    #[test]
    fn the_request_log_names_options_and_never_their_values() {
        let opts = json!([{"name": "prompt", "value": "a secret scene"}, {"name": "add", "options": [{"name": "item", "value": "the ring"}, {"name": "qty", "value": 2}]}]);
        let line = option_names(&opts);
        assert_eq!(line, "prompt,add[item,qty]");
        assert!(!line.contains("secret") && !line.contains("ring"));
        assert_eq!(option_names(&Value::Null), "");
    }

    #[test]
    fn stash_writes_need_the_party_guild() {
        assert!(!in_party_guild(&json!({"guild_id": "123"}), None), "unset fails closed");
        assert!(!in_party_guild(&json!({"guild_id": ""}), Some("  ")), "blank fails closed");
        assert!(in_party_guild(&json!({"guild_id": "123"}), Some("123")));
        assert!(in_party_guild(&json!({"guild_id": "123"}), Some(" 123\n")), "a stray newline in the setting is forgiven");
        assert!(!in_party_guild(&json!({"guild_id": "999"}), Some("123")), "another server");
        assert!(!in_party_guild(&json!({"user": {"id": "1"}}), Some("123")), "DM / no guild");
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
    fn dice_parser_accepts_the_classics() {
        assert_eq!(parse_dice("d20"), Some((1, 20, 0)));
        assert_eq!(parse_dice("2d6+3"), Some((2, 6, 3)));
        assert_eq!(parse_dice("3D8 - 1"), Some((3, 8, -1)));
        assert_eq!(parse_dice("banana"), None);
        assert_eq!(parse_dice("0d6"), None);
        assert_eq!(parse_dice("101d6"), None, "no dice avalanches");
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
