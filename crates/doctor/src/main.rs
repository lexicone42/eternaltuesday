//! `doctor` — the Afterdark stack's debugging CLI.
//!
//! Born from the night a token-verification 403 spent an hour disguised as a
//! routing 404. Every subcommand encodes a manual debugging move from that
//! session so the next incident takes minutes:
//!
//!   doctor probe    — endpoint differential across edge/auth/api, with an
//!                     end-to-end JWKS reachability check (fake-kid JWT)
//!   doctor logs     — tail the auth/api Lambdas, OCSF events unwrapped
//!   doctor state    — dump the live table (characters, versions, logs)
//!   doctor env      — Lambda env vs expectations (drift like COGNITO_REGION)
//!
//! probe works without AWS credentials; the rest need a live `aws login`.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

const DEFAULT_DOMAIN: &str = "ondergang.eternaltuesday.com";
const AUTH_FN: &str = "AfterdarkAuthStack-token-handler";
const API_FN: &str = "AfterdarkApiStack-api";
const STATE_TABLE: &str = "AfterdarkApiStack-character-state";
const REGION: &str = "us-east-1";
const USER_POOL: &str = "us-east-1_4JzPaKUdx";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

async fn aws() -> aws_config::SdkConfig {
    aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region(aws_config::Region::new(REGION))
        .load()
        .await
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let out = match cmd {
        "probe" => probe(&args).await,
        "logs" => logs(&args).await,
        "state" => state(&args).await,
        "env" => env_check(&args).await,
        "users" => users(&args).await,
        _ => {
            eprintln!("usage: doctor <probe|logs|state|env|users> [--domain d] [--fn auth|api] [--since mins] [--filter s]");
            std::process::exit(2);
        }
    };
    if let Err(e) = out {
        let msg = e.to_string();
        if msg.contains("dispatch failure") || msg.contains("ExpiredToken") {
            eprintln!("doctor: AWS call failed ({msg}) — your `aws login` session has likely expired; re-run `aws login`");
        } else {
            eprintln!("doctor: {msg}");
        }
        std::process::exit(1);
    }
}

// ---------- probe ----------

struct Check {
    name: &'static str,
    method: &'static str,
    path: &'static str,
    body: Option<&'static str>,
    /// Any of these is a pass.
    expect: &'static [u16],
    why: &'static str,
}

/// The differential that found the /auth/session bug, as a permanent test.
const CHECKS: &[Check] = &[
    Check { name: "site", method: "GET", path: "/", body: None, expect: &[200], why: "S3 origin serving" },
    Check { name: "missing page", method: "GET", path: "/no-such-page-doctor/", body: None, expect: &[404], why: "real 404 (ListBucket) — 403 means the OAC lost ListBucket and masking is back" },
    Check { name: "auth.js", method: "GET", path: "/js/auth.js", body: None, expect: &[200], why: "static js OUTSIDE /auth/* (behavior shadowing)" },
    Check { name: "livetable.js", method: "GET", path: "/js/livetable.js", body: None, expect: &[200], why: "resilient client module served" },
    Check { name: "auth behavior", method: "GET", path: "/auth/login", body: None, expect: &[302, 307], why: "/auth/* behavior routes to the token handler" },
    Check { name: "session route", method: "POST", path: "/auth/session", body: Some("{}"), expect: &[422], why: "route exists; empty body rejected by extractor" },
    Check { name: "session unmasked", method: "POST", path: "/auth/session",
        body: Some(r#"{"access_token":"x","id_token":"y","refresh_token":"z","auth_method":"password"}"#),
        expect: &[403], why: "handler 403 reaches the browser (404 = CloudFront masking regressed)" },
    Check { name: "refresh route", method: "POST", path: "/auth/refresh", body: Some("{}"), expect: &[401], why: "csrf passes, no session — 401" },
    Check { name: "api health", method: "GET", path: "/api/health", body: None, expect: &[200], why: "/api/* behavior + lambda alive" },
    Check { name: "api authz", method: "GET", path: "/api/state", body: None, expect: &[401], why: "board requires a bearer" },
    Check { name: "darkness authz", method: "GET", path: "/api/darkness", body: None, expect: &[401], why: "clock read requires a bearer" },
];

/// A syntactically-valid RS256 JWT with an unknown kid: reaches the JWKS
/// fetch, so the failure mode distinguishes "JWKS unreachable" (regional
/// misconfig) from "key not found" (healthy). Requires logs to read the
/// verdict — probe only asserts the 403 and prints the follow-up command.
fn fake_kid_jwt() -> String {
    let h = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","kid":"doctor-fake-kid"}"#);
    let p = URL_SAFE_NO_PAD.encode(r#"{"sub":"doctor"}"#);
    format!("{h}.{p}.AAAA")
}

async fn probe(args: &[String]) -> Result<()> {
    let domain = arg(args, "--domain").unwrap_or_else(|| DEFAULT_DOMAIN.into());
    let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build()?;
    let mut failed = 0;

    for c in CHECKS {
        let url = format!("https://{domain}{}", c.path);
        let req = match c.method {
            "POST" => http.post(&url)
                .header("Content-Type", "application/json")
                .header("X-L42-CSRF", "1")
                .body(c.body.unwrap_or("{}")),
            _ => http.get(&url),
        };
        let status = match req.send().await {
            Ok(r) => r.status().as_u16(),
            Err(_) => 0,
        };
        let ok = c.expect.contains(&status);
        if !ok {
            failed += 1;
        }
        println!(
            "{} {:<17} {:>4} {} {:<4} — {}",
            if ok { "✓" } else { "✗" },
            c.name,
            c.method,
            c.path,
            status,
            if ok { c.why.to_string() } else { format!("EXPECTED {:?} — {}", c.expect, c.why) }
        );
    }

    // JWKS reachability: fires the verification path with a fake kid.
    let body = format!(
        r#"{{"access_token":"x","id_token":"{}","refresh_token":"z","auth_method":"password"}}"#,
        fake_kid_jwt()
    );
    let status = http.post(format!("https://{domain}/auth/session"))
        .header("Content-Type", "application/json")
        .header("X-L42-CSRF", "1")
        .body(body)
        .send().await.map(|r| r.status().as_u16()).unwrap_or(0);
    println!("{} {:<17} POST /auth/session {status:<4} — fake-kid probe sent; verdict is in the logs:",
        if status == 403 { "✓" } else { "✗" }, "jwks probe");
    println!("    doctor logs --fn auth --filter 'Session creation failed'");
    println!("    healthy: \"Signing key not found for kid: doctor-fake-kid\"");
    println!("    broken:  \"JWKS fetch failed: HTTP 404\" (COGNITO_REGION drift — run: doctor env)");

    if failed > 0 {
        return Err(format!("{failed} check(s) failed").into());
    }
    println!("\nall checks passed");
    Ok(())
}

// ---------- logs ----------

async fn logs(args: &[String]) -> Result<()> {
    let which = arg(args, "--fn").unwrap_or_else(|| "auth".into());
    let group = match which.as_str() {
        "api" => format!("/aws/lambda/{API_FN}"),
        _ => format!("/aws/lambda/{AUTH_FN}"),
    };
    let since_min: i64 = arg(args, "--since").and_then(|s| s.parse().ok()).unwrap_or(60);
    let filter = arg(args, "--filter");

    let config = aws().await;
    let logs = aws_sdk_cloudwatchlogs::Client::new(&config);
    let start = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as i64)
        - since_min * 60_000;

    let mut req = logs.filter_log_events().log_group_name(&group).start_time(start);
    if let Some(f) = &filter {
        req = req.filter_pattern(format!("\"{f}\""));
    }
    let out = req.send().await?;

    for e in out.events() {
        let ts = e.timestamp().unwrap_or(0);
        let secs = ts / 1000;
        let msg = e.message().unwrap_or("");
        println!("{}  {}", fmt_ts(secs), clean(&unwrap_log_line(msg)));
    }
    if out.events().is_empty() {
        println!("(no events in the last {since_min}m{})",
            filter.map(|f| format!(" matching \"{f}\"")).unwrap_or_default());
    }
    Ok(())
}

/// Log and table text is written by whoever reached the server. Before it
/// hits a terminal, every control character (escape sequences, carriage
/// returns, bells) becomes U+FFFD so a hostile string cannot repaint the
/// operator's screen. Tabs and newlines included: doctor prints one record
/// per line.
fn clean(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { '\u{fffd}' } else { c }).collect()
}

fn fmt_ts(epoch_secs: i64) -> String {
    // HH:MM:SS UTC without pulling in chrono.
    let s = epoch_secs.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}Z", s / 3600, (s % 3600) / 60, s % 60)
}

/// Tracing-JSON lines nest the payload at fields.message; OCSF events nest a
/// second JSON document inside THAT. Unwrap both so a human reads one line.
fn unwrap_log_line(raw: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return raw.trim().to_string();
    };
    let level = v.get("level").and_then(Value::as_str).unwrap_or("?");
    let inner = v.pointer("/fields/message").and_then(Value::as_str).unwrap_or(raw);
    if let Ok(ocsf) = serde_json::from_str::<Value>(inner) {
        let msg = ocsf.get("message").and_then(Value::as_str).unwrap_or(inner);
        let status = ocsf.get("status").and_then(Value::as_str).unwrap_or("");
        let class = ocsf.get("class_name").and_then(Value::as_str).unwrap_or("OCSF");
        return format!("[{level}] {class}/{status}: {msg}");
    }
    format!("[{level}] {inner}")
}

// ---------- state ----------

async fn state(args: &[String]) -> Result<()> {
    let config = aws().await;
    let db = aws_sdk_dynamodb::Client::new(&config);
    let only = arg(args, "--slug");

    let out = db.scan().table_name(STATE_TABLE).send().await?;
    let mut items: Vec<_> = out.items().to_vec();
    items.sort_by_key(|i| i.get("slug").and_then(|v| v.as_s().ok()).cloned().unwrap_or_default());

    for item in items {
        let slug = item.get("slug").and_then(|v| v.as_s().ok()).cloned().unwrap_or_default();
        if let Some(f) = &only {
            if &slug != f {
                continue;
            }
        }
        let version = item.get("version").and_then(|v| v.as_n().ok()).cloned().unwrap_or_default();
        let by = clean(item.get("updated_by").and_then(|v| v.as_s().ok()).map(String::as_str).unwrap_or_default());
        let st: Value = item.get("state").and_then(|v| v.as_s().ok())
            .and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);

        if slug == "darkness" {
            println!("darkness  v{version:<4} by {by}");
            println!("    torches {}  oil {}  burning {}  elapsed {}m",
                st["torches"], st["oil"],
                st["burning"].as_array().map(Vec::len).unwrap_or(0), st["elapsed"]);
        } else {
            println!("{slug:<9} v{version:<4} by {by}");
            println!("    {}  hp {}/{}(+{})  slots {}/{}  death {}✓/{}✗  conditions {}",
                clean(st["name"].as_str().unwrap_or("?")),
                st["hp"], st["max_hp"], st["temp_hp"],
                st["slots_expended"], st["slots_total"],
                st["death_successes"], st["death_failures"],
                clean(&serde_json::to_string(&st["conditions"]).unwrap_or_default()));
            // Wave-c typed pools, when migrated (the flat line above is the mirror).
            let mut typed: Vec<String> = st["spell_slots"].as_array().into_iter().flatten()
                .map(|l| format!("L{} {}/{}", l["level"], l["expended"], l["total"]))
                .collect();
            if st["pact"].is_object() {
                typed.push(format!("pact {}/{}", st["pact"]["expended"], st["pact"]["total"]));
            }
            let counters: Vec<String> = st["counters"].as_array().into_iter().flatten()
                .map(|c| format!("{} {}/{}", clean(c["name"].as_str().unwrap_or("?")), c["used"], c["max"]))
                .collect();
            if !typed.is_empty() || !counters.is_empty() {
                println!("    typed: {}  counters: {}",
                    if typed.is_empty() { "-".into() } else { typed.join(" ") },
                    if counters.is_empty() { "-".into() } else { counters.join(", ") });
            }
        }
        if let Some(log) = item.get("log").and_then(|v| v.as_s().ok())
            .and_then(|s| serde_json::from_str::<Vec<Value>>(s).ok())
        {
            for e in log.iter().rev().take(3) {
                println!("      {} {} by {}{}",
                    e["action"]["kind"].as_str().unwrap_or("?"),
                    clean(&e["action"]["value"].as_str().map(String::from)
                        .unwrap_or_else(|| e["action"]["value"].to_string())),
                    clean(e["who"].as_str().unwrap_or("?")),
                    if e["gm"].as_bool().unwrap_or(false) { " (gm)" } else { "" });
            }
        }
    }
    Ok(())
}

// ---------- env ----------

/// Env keys each Lambda must carry, with optional expected values. The
/// COGNITO_REGION line exists because its ABSENCE cost an evening: the l42
/// library silently defaults to us-west-2 and every JWKS fetch 404s.
async fn env_check(_args: &[String]) -> Result<()> {
    let config = aws().await;
    let lambda = aws_sdk_lambda::Client::new(&config);
    let mut bad = 0;

    let expectations: &[(&str, &[(&str, Option<&str>)])] = &[
        (AUTH_FN, &[
            ("COGNITO_USER_POOL_ID", None),
            ("COGNITO_CLIENT_ID", None),
            ("COGNITO_REGION", Some(REGION)),
            ("COGNITO_DOMAIN", None),
            ("SESSION_SECRET", None),
            ("RUST_LOG", None),
        ]),
        (API_FN, &[
            ("DYNAMODB_TABLE", Some(STATE_TABLE)),
            ("COGNITO_USER_POOL_ID", None),
            ("COGNITO_CLIENT_ID", None),
            ("RUST_LOG", None),
        ]),
    ];

    for (func, wants) in expectations {
        let cfg = lambda.get_function_configuration().function_name(*func).send().await?;
        let vars = cfg.environment().and_then(|e| e.variables()).cloned().unwrap_or_default();
        println!("{func}:");
        for (key, expected) in *wants {
            match (vars.get(*key), expected) {
                (Some(v), Some(want)) if v == want => println!("  ✓ {key} = {v}"),
                (Some(v), Some(want)) => { bad += 1; println!("  ✗ {key} = {v} (expected {want})"); }
                (Some(_), None) if *key == "SESSION_SECRET" => println!("  ✓ {key} = <set>"),
                (Some(v), None) => println!("  ✓ {key} = {v}"),
                (None, _) => { bad += 1; println!("  ✗ {key} MISSING{}", if *key == "COGNITO_REGION" {
                    " — l42 defaults to us-west-2; JWKS will 404 (the login-killer)" } else { "" }); }
            }
        }
    }
    if bad > 0 {
        return Err(format!("{bad} env problem(s)").into());
    }
    println!("\nenv looks right");
    Ok(())
}

// ---------- users ----------

/// Who can sit at the table: every pool user, their character, groups, and
/// whether they've completed first login (FORCE_CHANGE_PASSWORD = invite
/// pending; CONFIRMED = active).
async fn users(_args: &[String]) -> Result<()> {
    let config = aws().await;
    let idp = aws_sdk_cognitoidentityprovider::Client::new(&config);

    let out = idp.list_users().user_pool_id(USER_POOL).send().await?;
    for u in out.users() {
        let email = u.attributes().iter()
            .find(|a| a.name() == "email")
            .and_then(|a| a.value()).unwrap_or("?");
        let slug = u.attributes().iter()
            .find(|a| a.name() == "custom:characterSlug")
            .and_then(|a| a.value()).unwrap_or("-");
        let status = u.user_status().map(|s| s.as_str().to_string()).unwrap_or_default();
        let username = u.username().unwrap_or("?");

        let groups = idp.admin_list_groups_for_user()
            .user_pool_id(USER_POOL).username(username).send().await?;
        let gs: Vec<&str> = groups.groups().iter().filter_map(|g| g.group_name()).collect();

        println!("{email:<28} {slug:<8} [{}]  {}", gs.join(","),
            match status.as_str() {
                "CONFIRMED" => "active".to_string(),
                "FORCE_CHANGE_PASSWORD" => "invite pending (temp password unused)".to_string(),
                other => other.to_lowercase(),
            });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_escapes_never_reach_the_screen() {
        assert_eq!(clean("plain text"), "plain text");
        assert_eq!(clean("a\u{1b}[2Jb"), "a\u{fffd}[2Jb");
        assert_eq!(clean("line\r\nnext\x07"), "line\u{fffd}\u{fffd}next\u{fffd}");
        assert_eq!(clean("Radek \u{2014} \u{1f52e}"), "Radek \u{2014} \u{1f52e}", "non-ASCII is not control");
    }

    #[test]
    fn log_lines_unwrap_tracing_and_ocsf() {
        assert_eq!(unwrap_log_line("  not json  "), "not json");
        let tracing = r#"{"level":"INFO","fields":{"message":"state patched"}}"#;
        assert_eq!(unwrap_log_line(tracing), "[INFO] state patched");
        let ocsf = serde_json::json!({"level": "WARN", "fields": {"message":
            r#"{"class_name":"Authentication","status":"Failure","message":"Signing key not found"}"#}});
        assert_eq!(unwrap_log_line(&ocsf.to_string()), "[WARN] Authentication/Failure: Signing key not found");
    }
}
