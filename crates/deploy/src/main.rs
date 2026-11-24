//! deploy — one binary that replaces CDK + AWS CLI + jq in the site pipeline.
//!
//!   deploy synth  --domain rusty.eternaltuesday.com --zone-id Z123           # print template
//!   deploy deploy --stack RustySiteStack --domain rusty.eternaltuesday.com \
//!                 --hosted-zone eternaltuesday.com --dist dist-rusty         # full pipeline
//!   deploy delete --stack RustySiteStack --yes                               # tear down (migration)
//!
//! deploy = ensure stack (create or update + wait) -> read outputs ->
//! ETag-diff sync of the dist dir (typed cache-control rules) -> invalidate.
//!
//! Buckets carry DeletionPolicy: Retain, so `delete` orphans (not destroys)
//! the old bucket — data-safe by construction; clean up orphans manually.

mod template;

use aws_sdk_cloudformation as cfn;
use aws_sdk_s3 as s3;
use md5::{Digest, Md5};
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn required(args: &[String], name: &str) -> Result<String> {
    arg(args, name).ok_or_else(|| format!("missing required argument {name}").into())
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");

    match cmd {
        "synth" => {
            let domain = required(&args, "--domain")?;
            let zone = arg(&args, "--zone-id").unwrap_or_else(|| "ZONE_ID".into());
            println!("{}", serde_json::to_string_pretty(&template::site_stack(&domain, &zone))?);
            Ok(())
        }
        "deploy" => deploy(&args).await,
        "auth" => auth_bootstrap(&args).await,
        "api-bootstrap" => api_bootstrap(&args).await,
        "seed-states" => seed_states(&args).await,
        "migrate-sheets" => migrate_sheets(&args).await,
        "gm-action" => gm_action(&args).await,
        "invite" => invite(&args).await,
        "bot-bootstrap" => bot_bootstrap(&args).await,
        "delete" => delete(&args).await,
        _ => {
            eprintln!("usage: deploy <synth|deploy|auth|api-bootstrap|seed-states|migrate-sheets|gm-action|invite|bot-bootstrap|delete> [args]");
            std::process::exit(2);
        }
    }
}

async fn aws() -> aws_config::SdkConfig {
    // Everything in this stack lives in us-east-1 (CloudFront cert requirement).
    aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region("us-east-1")
        .load()
        .await
}

/// Resolve a hosted zone id by domain name (replaces CDK's fromLookup).
async fn hosted_zone_id(config: &aws_config::SdkConfig, zone_name: &str) -> Result<String> {
    let r53 = aws_sdk_route53::Client::new(config);
    let out = r53.list_hosted_zones_by_name().dns_name(zone_name).send().await?;
    let want = format!("{zone_name}.");
    let zone = out
        .hosted_zones()
        .iter()
        .find(|z| z.name() == want)
        .ok_or_else(|| format!("hosted zone {zone_name} not found"))?;
    // Id comes as /hostedzone/Z123...
    Ok(zone.id().rsplit('/').next().unwrap_or(zone.id()).to_string())
}

async fn stack_status(client: &cfn::Client, name: &str) -> Option<String> {
    client
        .describe_stacks()
        .stack_name(name)
        .send()
        .await
        .ok()
        .and_then(|o| o.stacks().first().map(|s| s.stack_status().map(|x| x.as_str().to_string()).unwrap_or_default()))
}

/// True when the existing stack was synthesized by THIS crate (vs CDK).
/// A transport or IAM failure is an error, not "foreign": with
/// --replace-foreign the foreign verdict deletes the production stack.
async fn is_ours(client: &cfn::Client, name: &str) -> Result<bool> {
    let out = client.describe_stacks().stack_name(name).send().await?;
    Ok(out
        .stacks()
        .first()
        .and_then(|s| s.description())
        .is_some_and(|d| d.contains("synthesized by crates/deploy")))
}

/// CloudFormation's "no such stack" is a ValidationError whose message says
/// so; everything else (throttle, IAM, network) must not be mistaken for it.
fn is_missing_stack(e: &(dyn std::error::Error + 'static)) -> bool {
    e.to_string().contains("does not exist")
}

/// Poll until the stack settles; error on any FAILED/ROLLBACK terminal state.
async fn wait_settled(client: &cfn::Client, name: &str, absent_ok: bool) -> Result<()> {
    let started = Instant::now();
    loop {
        let status = stack_status(client, name).await;
        match status.as_deref() {
            None => {
                if absent_ok {
                    return Ok(());
                }
                return Err(format!("stack {name} not found").into());
            }
            Some(s) if s.ends_with("_IN_PROGRESS") => {}
            Some("CREATE_COMPLETE") | Some("UPDATE_COMPLETE") => return Ok(()),
            Some("DELETE_COMPLETE") => {
                if absent_ok {
                    return Ok(());
                }
                return Err(format!("stack {name} was deleted").into());
            }
            Some(s) => return Err(format!("stack {name} settled in unexpected state {s}").into()),
        }
        if started.elapsed() > Duration::from_secs(45 * 60) {
            return Err(format!("timed out waiting for stack {name}").into());
        }
        eprintln!("  … {name}: {}", status.as_deref().unwrap_or("?"));
        tokio::time::sleep(Duration::from_secs(15)).await;
    }
}

async fn stack_output(client: &cfn::Client, name: &str, key: &str) -> Result<String> {
    let out = client.describe_stacks().stack_name(name).send().await?;
    out.stacks()
        .first()
        .and_then(|s| s.outputs().iter().find(|o| o.output_key() == Some(key)))
        .and_then(|o| o.output_value())
        .map(String::from)
        .ok_or_else(|| format!("stack {name} has no output {key}").into())
}

async fn deploy(args: &[String]) -> Result<()> {
    let stack = required(args, "--stack")?;
    let domain = required(args, "--domain")?;
    let zone_name = required(args, "--hosted-zone")?;
    let dist = arg(args, "--dist").unwrap_or_else(|| "dist-rusty".into());

    let config = aws().await;
    let client = cfn::Client::new(&config);

    // ---- 0. Auth (optional): steady-state only. The auth stack was
    // bootstrapped LOCALLY (see the `auth` subcommand); CI merely updates the
    // Lambda's code (one permission) and reads outputs to wire the edge.
    let mut auth_url_domain: Option<String> = None;
    if let Some(auth_stack) = arg(args, "--auth-stack") {
        // Only a missing stack is a soft miss. Any other failure here used to
        // strip /auth routing from the edge and still report green.
        match stack_output(&client, &auth_stack, "FunctionUrlDomainOutput").await {
            Ok(d) => auth_url_domain = Some(d),
            Err(e) if is_missing_stack(e.as_ref()) => {
                eprintln!("auth stack {auth_stack} not found — deploying WITHOUT auth routing.");
                eprintln!("(bootstrap it locally: deploy auth --gm-email … --lambda-zip …)");
            }
            Err(e) => return Err(format!("auth stack {auth_stack}: {e}").into()),
        }
        if auth_url_domain.is_some() && arg(args, "--auth-lambda-zip").is_some() {
            let zip = arg(args, "--auth-lambda-zip").unwrap();
            let function = stack_output(&client, &auth_stack, "TokenHandlerNameOutput").await?;
            let bytes = std::fs::read(&zip)?;
            let lambda = aws_sdk_lambda::Client::new(&config);
            match lambda
                .update_function_code()
                .function_name(&function)
                .zip_file(aws_sdk_lambda::primitives::Blob::new(bytes))
                .send()
                .await
            {
                Ok(_) => eprintln!("token handler code updated: {function}"),
                // Non-fatal: the running code is whatever the last successful
                // update (or the local bootstrap) installed. Deny here just
                // means deploy-oidc hasn't granted UpdateFunctionCode yet.
                Err(e) => eprintln!("token handler code update skipped ({e}) — continuing with installed code"),
            }
        }
    }


    // ---- 0b. API (optional): read outputs + refresh code (same pattern) ----
    let mut api_url_domain: Option<String> = None;
    if let Some(api_stack) = arg(args, "--api-stack") {
        match stack_output(&client, &api_stack, "FunctionUrlDomainOutput").await {
            Ok(d) => api_url_domain = Some(d),
            Err(e) if is_missing_stack(e.as_ref()) => {
                eprintln!("api stack {api_stack} not found — deploying WITHOUT /api routing.")
            }
            Err(e) => return Err(format!("api stack {api_stack}: {e}").into()),
        }
        if api_url_domain.is_some() {
            if let Some(zip) = arg(args, "--api-lambda-zip") {
                let function = stack_output(&client, &api_stack, "ApiHandlerNameOutput").await?;
                let bytes = std::fs::read(&zip)?;
                let lambda = aws_sdk_lambda::Client::new(&config);
                match lambda.update_function_code().function_name(&function)
                    .zip_file(aws_sdk_lambda::primitives::Blob::new(bytes)).send().await {
                    Ok(_) => eprintln!("api code updated: {function}"),
                    Err(e) => eprintln!("api code update skipped ({e}) — continuing"),
                }
            }
        }
    }

    // ---- 0c. Bot (optional): refresh the Discord bot's code, same pattern.
    // The bot has no routing on the site; this is only the code push that
    // used to need scripts/ship-bot.sh and a human's login.
    if let (Some(bot_stack), Some(zip)) = (arg(args, "--bot-stack"), arg(args, "--bot-lambda-zip")) {
        match stack_output(&client, &bot_stack, "BotHandlerNameOutput").await {
            Ok(function) => {
                let bytes = std::fs::read(&zip)?;
                let lambda = aws_sdk_lambda::Client::new(&config);
                match lambda.update_function_code().function_name(&function)
                    .zip_file(aws_sdk_lambda::primitives::Blob::new(bytes)).send().await {
                    Ok(_) => eprintln!("bot code updated: {function}"),
                    Err(e) => eprintln!("bot code update skipped ({e}) — continuing"),
                }
            }
            Err(e) if is_missing_stack(e.as_ref()) => eprintln!("bot stack {bot_stack} not found — skipping bot code"),
            Err(e) => return Err(format!("bot stack {bot_stack}: {e}").into()),
        }
    }

    // ---- 1. Ensure the stack ----
    let zone_id = hosted_zone_id(&config, &zone_name).await?;
    let mut tpl = template::site_stack(&domain, &zone_id);
    if let Some(url_domain) = &auth_url_domain {
        template::add_auth_routing(&mut tpl, url_domain);
    }
    if let Some(url_domain) = &api_url_domain {
        template::add_api_routing(&mut tpl, url_domain);
    }
    let body = serde_json::to_string(&tpl)?;

    let mut status = stack_status(&client, &stack).await;

    // One-time CDK -> Rust migration: a foreign (CDK-synthesized) stack under
    // this name is deleted first, because logical IDs differ — an in-place
    // update would try to REPLACE the distribution while the old one still
    // holds the domain alias (CNAMEAlreadyExists). Requires --replace-foreign.
    if let Some(s) = status.as_deref() {
        if s != "DELETE_COMPLETE" && !is_ours(&client, &stack).await? {
            if !args.iter().any(|a| a == "--replace-foreign") {
                return Err(format!(
                    "stack {stack} exists but was not synthesized by this crate (CDK?). \
                     Pass --replace-foreign to delete and recreate it."
                )
                .into());
            }
            eprintln!("replacing foreign (CDK) stack {stack}: deleting first…");
            client.delete_stack().stack_name(&stack).send().await?;
            wait_settled(&client, &stack, true).await?;
            status = None;
        }
    }

    match status.as_deref() {
        None | Some("DELETE_COMPLETE") => {
            eprintln!("creating stack {stack} for {domain} (cert validation takes a few minutes)…");
            client.create_stack().stack_name(&stack).template_body(&body).send().await?;
            wait_settled(&client, &stack, false).await?;
        }
        Some(s) if s.ends_with("_COMPLETE") => {
            eprintln!("updating stack {stack}…");
            match client.update_stack().stack_name(&stack).template_body(&body).send().await {
                Ok(_) => wait_settled(&client, &stack, false).await?,
                Err(e) => {
                    let msg = format!("{e:?}");
                    if msg.contains("No updates are to be performed") {
                        eprintln!("  stack unchanged");
                    } else {
                        return Err(e.into());
                    }
                }
            }
        }
        Some(s) => return Err(format!("stack {stack} is {s}; resolve manually").into()),
    }

    let bucket = stack_output(&client, &stack, "SiteBucketNameOutput").await?;
    let distribution = stack_output(&client, &stack, "DistributionIdOutput").await?;
    eprintln!("stack ready: bucket={bucket} distribution={distribution}");

    // ---- 2. Sync content (ETag diff, typed cache-control) ----
    let uploaded = sync(&config, Path::new(&dist), &bucket).await?;

    // ---- 3. Invalidate ----
    if uploaded > 0 {
        let cf = aws_sdk_cloudfront::Client::new(&config);
        cf.create_invalidation()
            .distribution_id(&distribution)
            .invalidation_batch(
                aws_sdk_cloudfront::types::InvalidationBatch::builder()
                    .caller_reference(format!("deploy-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs()))
                    .paths(
                        aws_sdk_cloudfront::types::Paths::builder()
                            .quantity(1)
                            .items("/*")
                            .build()?,
                    )
                    .build()?,
            )
            .send()
            .await?;
        eprintln!("invalidated /*");
    } else {
        eprintln!("no changes uploaded; skipping invalidation");
    }

    println!("https://{domain}");
    Ok(())
}

/// Prefixes the site sync must never delete from. `_lambda/`: bootstrap
/// subcommands stage function zips there, and a concurrent CI sync once
/// swept a key out between put_object and CloudFormation's GetObject (bot
/// stack rollback, NoSuchKey); staged zips are content-addressed and tiny,
/// so leaving them is cheaper than the race. `conjured/`: the flumph's dream
/// archive, written by the bot, not by the build.
const PROTECTED_PREFIXES: [&str; 2] = ["_lambda/", "conjured/"];

fn is_protected(key: &str) -> bool {
    PROTECTED_PREFIXES.iter().any(|p| key.starts_with(p))
        // Full-resolution print files, uploaded by hand because they are
        // too big for git; the site links them when print.json says so.
        || (key.starts_with("comics/") && key.contains("/print/"))
}

/// The cache-control rules — the 4-pass shell scheme as one typed function.
/// (memory: s3-cache-policy — media is never immutable.)
fn cache_control(key: &str) -> &'static str {
    // Trunk emits content-hashed wasm/js under sheet/ — genuinely immutable.
    let hashed_sheet_asset = (key.starts_with("sheet/") || key.starts_with("darkness/"))
        && (key.ends_with(".wasm") || key.ends_with(".js"));
    if key.starts_with("_astro/") || hashed_sheet_asset {
        "public, max-age=31536000, immutable"
    } else if key.starts_with("audio/") || key.starts_with("img/") {
        "public, max-age=86400"
    } else {
        "public, max-age=0, must-revalidate"
    }
}

fn content_type(key: &str) -> &'static str {
    match key.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "svg" => "image/svg+xml",
        "json" => "application/json",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        "mp3" => "audio/mpeg",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "avif" => "image/avif",
        _ => "application/octet-stream",
    }
}

/// Diff local dist against the bucket by MD5/ETag; upload changed, delete stale.
/// (Single-part uploads only — every file here is far below the multipart
/// threshold, so the S3 ETag IS the MD5.)
async fn sync(config: &aws_config::SdkConfig, dist: &Path, bucket: &str) -> Result<usize> {
    let client = s3::Client::new(config);

    // Local manifest: key -> (path, md5-hex)
    let mut local: HashMap<String, (std::path::PathBuf, String)> = HashMap::new();
    for entry in walkdir::WalkDir::new(dist) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let key = entry.path().strip_prefix(dist)?.to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(entry.path())?;
        let digest = format!("{:x}", Md5::digest(&bytes));
        local.insert(key, (entry.path().to_path_buf(), digest));
    }

    // Remote manifest: key -> etag
    let mut remote: HashMap<String, String> = HashMap::new();
    let mut token: Option<String> = None;
    loop {
        let mut req = client.list_objects_v2().bucket(bucket);
        if let Some(t) = &token {
            req = req.continuation_token(t);
        }
        let out = req.send().await?;
        for obj in out.contents() {
            if let (Some(k), Some(e)) = (obj.key(), obj.e_tag()) {
                remote.insert(k.to_string(), e.trim_matches('"').to_string());
            }
        }
        match out.next_continuation_token() {
            Some(t) => token = Some(t.to_string()),
            None => break,
        }
    }

    // Upload new + changed
    let mut uploaded = 0;
    for (key, (path, digest)) in &local {
        if remote.get(key) == Some(digest) {
            continue;
        }
        client
            .put_object()
            .bucket(bucket)
            .key(key)
            .body(s3::primitives::ByteStream::from_path(path).await?)
            .content_type(content_type(key))
            .cache_control(cache_control(key))
            .send()
            .await?;
        uploaded += 1;
    }

    // Delete stale — but never under a protected prefix.
    let mut deleted = 0;
    for key in remote.keys() {
        if !local.contains_key(key) && !is_protected(key) {
            client.delete_object().bucket(bucket).key(key).send().await?;
            deleted += 1;
        }
    }

    eprintln!("sync: {uploaded} uploaded, {deleted} deleted, {} unchanged", local.len() - uploaded);
    Ok(uploaded + deleted)
}

/// Tear a stack down (used once for the CDK->Rust staging migration).
async fn delete(args: &[String]) -> Result<()> {
    let stack = required(args, "--stack")?;
    if !args.iter().any(|a| a == "--yes") {
        return Err("refusing to delete without --yes".into());
    }
    let config = aws().await;
    let client = cfn::Client::new(&config);
    match stack_status(&client, &stack).await.as_deref() {
        None | Some("DELETE_COMPLETE") => {
            eprintln!("stack {stack} already absent");
            return Ok(());
        }
        Some(s) => eprintln!("deleting stack {stack} (was {s})…"),
    }
    client.delete_stack().stack_name(&stack).send().await?;
    wait_settled(&client, &stack, true).await?;
    eprintln!("deleted {stack} (bucket retained by policy — clean up orphans manually)");
    Ok(())
}

/// LOCAL one-time bootstrap of the auth stack, run under a human's elevated
/// credentials (aws login). Creates Cognito + sessions + secret + the token
/// handler; CI never holds create powers over any of it.
///
///   deploy auth --stack AfterdarkAuthStack --site-stack AfterdarkSiteStack \
///     --domain ondergang.eternaltuesday.com --hosted-zone eternaltuesday.com \
///     --gm-email you@example.com --lambda-zip target/lambda/l42-token-handler/bootstrap.zip
async fn auth_bootstrap(args: &[String]) -> Result<()> {
    let stack = arg(args, "--stack").unwrap_or_else(|| "AfterdarkAuthStack".into());
    let site_stack = arg(args, "--site-stack").unwrap_or_else(|| "AfterdarkSiteStack".into());
    let domain = required(args, "--domain")?;
    let apex = required(args, "--hosted-zone")?;
    let gm_email = required(args, "--gm-email")?;
    let zip = required(args, "--lambda-zip")?;
    let prefix = arg(args, "--cognito-prefix").unwrap_or_else(|| "afterdark-auth".into());

    let config = aws().await;
    let client = cfn::Client::new(&config);

    // Stage the initial bootstrap zip in the site bucket, content-addressed.
    let bucket = stack_output(&client, &site_stack, "SiteBucketNameOutput").await?;
    let bytes = std::fs::read(&zip)?;
    let key = format!("_lambda/token-handler-{:x}.zip", Md5::digest(&bytes));
    let s3c = s3::Client::new(&config);
    s3c.put_object().bucket(&bucket).key(&key).body(bytes.into()).send().await?;
    eprintln!("staged bootstrap: s3://{bucket}/{key}");

    let distribution_id = stack_output(&client, &site_stack, "DistributionIdOutput").await.ok();
    let params = template::AuthParams {
        lambda_s3_bucket: bucket,
        lambda_s3_key: key,
        cognito_domain_prefix: prefix,
        apex_domain: apex,
        site_domain: domain,
        gm_email: gm_email.clone(),
        distribution_id,
    };
    let body = serde_json::to_string(&template::auth_stack(&params))?;

    if stack_status(&client, &stack).await.as_deref() == Some("ROLLBACK_COMPLETE") {
        eprintln!("clearing failed first create (ROLLBACK_COMPLETE holds nothing)…");
        client.delete_stack().stack_name(&stack).send().await?;
        wait_settled(&client, &stack, true).await?;
    }
    match stack_status(&client, &stack).await.as_deref() {
        None | Some("DELETE_COMPLETE") => {
            eprintln!("creating auth stack {stack} (the GM invitation email sends on user creation)…");
            client
                .create_stack()
                .stack_name(&stack)
                .capabilities(cfn::types::Capability::CapabilityNamedIam)
                .template_body(&body)
                .send()
                .await?;
            wait_settled(&client, &stack, false).await?;
        }
        Some(s) if s.ends_with("_COMPLETE") => {
            eprintln!("updating auth stack {stack}…");
            match client
                .update_stack()
                .stack_name(&stack)
                .capabilities(cfn::types::Capability::CapabilityNamedIam)
                .template_body(&body)
                .send()
                .await
            {
                Ok(_) => wait_settled(&client, &stack, false).await?,
                Err(e) => {
                    let msg = format!("{e:?}");
                    if msg.contains("No updates are to be performed") {
                        eprintln!("  stack unchanged");
                    } else {
                        return Err(e.into());
                    }
                }
            }
        }
        Some(s) => return Err(format!("auth stack {stack} is {s}; resolve manually").into()),
    }

    // ---- WebAuthn relying party: CFN's UserPool WebAuthn properties are
    // silently dropped; SetUserPoolMfaConfig is the API that actually works.
    let pool_id_early = stack_output(&client, &stack, "UserPoolIdOutput").await?;
    let idp_early = aws_sdk_cognitoidentityprovider::Client::new(&config);
    idp_early
        .set_user_pool_mfa_config()
        .user_pool_id(&pool_id_early)
        .mfa_configuration(aws_sdk_cognitoidentityprovider::types::UserPoolMfaType::Off)
        .web_authn_configuration(
            aws_sdk_cognitoidentityprovider::types::WebAuthnConfigurationType::builder()
                .relying_party_id(&params.apex_domain)
                .user_verification(aws_sdk_cognitoidentityprovider::types::UserVerificationType::Preferred)
                .build(),
        )
        .send()
        .await?;
    eprintln!("WebAuthn relying party configured: {}", params.apex_domain);

    // ---- Ensure the GM user (SDK, not CFN: WEB_AUTHN pools demand an
    // explicit temporary password, which templates must never contain). ----
    let pool_id = stack_output(&client, &stack, "UserPoolIdOutput").await?;
    let idp = aws_sdk_cognitoidentityprovider::Client::new(&config);
    let exists = idp.admin_get_user().user_pool_id(&pool_id).username(&gm_email).send().await.is_ok();
    if exists {
        eprintln!("GM user already present");
    } else {
        let temp = temp_password()?;
        idp.admin_create_user()
            .user_pool_id(&pool_id)
            .username(&gm_email)
            .temporary_password(&temp)
            .desired_delivery_mediums(aws_sdk_cognitoidentityprovider::types::DeliveryMediumType::Email)
            .user_attributes(attr("email", &gm_email))
            .user_attributes(attr("email_verified", "true"))
            .user_attributes(attr("custom:characterSlug", "radek"))
            .send()
            .await?;
        for g in ["gm", "player"] {
            idp.admin_add_user_to_group().user_pool_id(&pool_id).username(&gm_email).group_name(g).send().await?;
        }
        eprintln!("GM user created ({gm_email}, groups gm+player, character radek) — invitation email sent");
    }

    for key in ["FunctionUrlDomainOutput", "UserPoolIdOutput", "UserPoolClientIdOutput", "TokenHandlerNameOutput"] {
        eprintln!("  {key} = {}", stack_output(&client, &stack, key).await?);
    }
    eprintln!("auth stack ready. Next: dispatch deploy-oidc (adds lambda:UpdateFunctionCode), then push the workflow's --auth-stack flag.");
    Ok(())
}

fn attr(name: &str, value: &str) -> aws_sdk_cognitoidentityprovider::types::AttributeType {
    aws_sdk_cognitoidentityprovider::types::AttributeType::builder()
        .name(name)
        .value(value)
        .build()
        .expect("attribute")
}

/// A random temporary password satisfying the pool policy (12+ chars).
/// Delivered only inside Cognito's invitation email; forced to change on
/// first login.
fn temp_password() -> Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open("/dev/urandom")?;
    let mut b = [0u8; 12];
    f.read_exact(&mut b)?;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Ok(format!("Tmp!{hex}"))
}

/// LOCAL bootstrap of the API stack (state table + Lambda). Reads pool/client
/// from the auth stack so the API can validate id_tokens.
async fn api_bootstrap(args: &[String]) -> Result<()> {
    let stack = arg(args, "--stack").unwrap_or_else(|| "AfterdarkApiStack".into());
    let auth_stack = arg(args, "--auth-stack").unwrap_or_else(|| "AfterdarkAuthStack".into());
    let site_stack = arg(args, "--site-stack").unwrap_or_else(|| "AfterdarkSiteStack".into());
    let zip = required(args, "--lambda-zip")?;

    let config = aws().await;
    let client = cfn::Client::new(&config);

    let pool_id = stack_output(&client, &auth_stack, "UserPoolIdOutput").await?;
    let client_id = stack_output(&client, &auth_stack, "UserPoolClientIdOutput").await?;
    let bucket = stack_output(&client, &site_stack, "SiteBucketNameOutput").await?;

    let bytes = std::fs::read(&zip)?;
    let key = format!("_lambda/api-{:x}.zip", Md5::digest(&bytes));
    let s3c = s3::Client::new(&config);
    s3c.put_object().bucket(&bucket).key(&key).body(bytes.into()).send().await?;
    eprintln!("staged api bootstrap: s3://{bucket}/{key}");

    let params = template::ApiParams { lambda_s3_bucket: bucket, lambda_s3_key: key, pool_id, client_id };
    let body = serde_json::to_string(&template::api_stack(&params))?;

    if stack_status(&client, &stack).await.as_deref() == Some("ROLLBACK_COMPLETE") {
        client.delete_stack().stack_name(&stack).send().await?;
        wait_settled(&client, &stack, true).await?;
    }
    match stack_status(&client, &stack).await.as_deref() {
        None | Some("DELETE_COMPLETE") => {
            eprintln!("creating api stack {stack}…");
            client.create_stack().stack_name(&stack)
                .capabilities(cfn::types::Capability::CapabilityNamedIam)
                .template_body(&body).send().await?;
            wait_settled(&client, &stack, false).await?;
        }
        Some(s) if s.ends_with("_COMPLETE") => {
            eprintln!("updating api stack {stack}…");
            match client.update_stack().stack_name(&stack)
                .capabilities(cfn::types::Capability::CapabilityNamedIam)
                .template_body(&body).send().await {
                Ok(_) => wait_settled(&client, &stack, false).await?,
                Err(e) if format!("{e:?}").contains("No updates are to be performed") => eprintln!("  unchanged"),
                Err(e) => return Err(e.into()),
            }
        }
        Some(s) => return Err(format!("api stack {stack} is {s}; resolve manually").into()),
    }
    for k in ["FunctionUrlDomainOutput", "ApiHandlerNameOutput", "StateTableOutput"] {
        eprintln!("  {k} = {}", stack_output(&client, &stack, k).await?);
    }
    eprintln!("api stack ready. Next: seed-states, dispatch deploy-oidc, push --api-stack.");
    Ok(())
}

/// Load initial character states into the table — conditional put, so it
/// NEVER clobbers live play (only creates absent items).
async fn seed_states(args: &[String]) -> Result<()> {
    let seed = required(args, "--seed")?;
    let api_stack = arg(args, "--api-stack").unwrap_or_else(|| "AfterdarkApiStack".into());
    let config = aws().await;
    let cfnc = cfn::Client::new(&config);
    let table = stack_output(&cfnc, &api_stack, "StateTableOutput").await?;
    let db = aws_sdk_dynamodb::Client::new(&config);

    let raw = std::fs::read_to_string(&seed)?;
    let states: Vec<serde_json::Value> = serde_json::from_str(&raw)?;
    let (mut created, mut kept) = (0, 0);
    for st in &states {
        let slug = st["slug"].as_str().ok_or("seed entry missing slug")?;
        let put = db.put_item().table_name(&table)
            .item("slug", aws_sdk_dynamodb::types::AttributeValue::S(slug.into()))
            .item("state", aws_sdk_dynamodb::types::AttributeValue::S(st.to_string()))
            .item("version", aws_sdk_dynamodb::types::AttributeValue::N("1".into()))
            .item("updated_by", aws_sdk_dynamodb::types::AttributeValue::S("seed".into()))
            .condition_expression("attribute_not_exists(slug)")
            .send().await;
        match put {
            Ok(_) => { created += 1; eprintln!("  seeded {slug}"); }
            Err(e) if e.as_service_error().is_some_and(|s| s.is_conditional_check_failed_exception()) => { kept += 1; }
            Err(e) => return Err(e.into()),
        }
    }
    eprintln!("seed: {created} created, {kept} already live (untouched)");
    Ok(())
}

/// One-time wave-c migration: copy typed slot pools + counters from the
/// regenerated seed into the LIVE items, preserving live play state (hp,
/// conditions, concentration, death saves) and carrying slot usage forward.
/// Idempotent: already-migrated sheets are skipped, so it's rerunnable and
/// partial-failure-safe. Version-locked put; the per-item log is untouched.
///
/// RUN ORDER MATTERS (docs/design-counters-slots.md §6): only after the new
/// api Lambda is live (an old Lambda's full-struct re-serialize would strip
/// the new fields on its next write), ideally right after a long rest.
async fn migrate_sheets(args: &[String]) -> Result<()> {
    let seed = required(args, "--seed")?;
    let api_stack = arg(args, "--api-stack").unwrap_or_else(|| "AfterdarkApiStack".into());
    let config = aws().await;
    let cfnc = cfn::Client::new(&config);
    let table = stack_output(&cfnc, &api_stack, "StateTableOutput").await?;
    let db = aws_sdk_dynamodb::Client::new(&config);
    use aws_sdk_dynamodb::types::AttributeValue;

    let raw = std::fs::read_to_string(&seed)?;
    let seeds: Vec<sheet_model::SheetState> = serde_json::from_str(&raw)?;
    let (mut migrated, mut skipped) = (0, 0);
    for tpl in &seeds {
        let out = db.get_item().table_name(&table)
            .key("slug", AttributeValue::S(tpl.slug.clone()))
            .send().await?;
        let Some(item) = out.item() else {
            eprintln!("  ! {} not seeded — run seed-states first; skipping", tpl.slug);
            continue;
        };
        let state_json = item.get("state").and_then(|v| v.as_s().ok()).cloned()
            .ok_or_else(|| format!("{}: item has no state attribute", tpl.slug))?;
        let version = item.get("version").and_then(|v| v.as_n().ok())
            .and_then(|n| n.parse::<u64>().ok())
            .ok_or_else(|| format!("{}: item has no version", tpl.slug))?;
        let mut live: sheet_model::SheetState = serde_json::from_str(&state_json)?;
        if live.is_migrated() || no_pool(&live) {
            skipped += 1;
            eprintln!("  = {} already migrated", tpl.slug);
            continue;
        }

        // Structure from the seed; play state stays live.
        live.spell_slots = tpl.spell_slots.clone();
        live.pact = tpl.pact.clone();
        live.counters = tpl.counters.clone();
        // Carry usage forward: each PC has exactly one pool pre-migration,
        // so the flat expenditure maps exactly (clamped — covers Hiram's
        // 2 -> 3 total bump).
        let carry = live.slots_expended;
        if let Some(p) = &mut live.pact {
            p.expended = carry.min(p.total);
        } else if let Some(l) = live.spell_slots.first_mut() {
            l.expended = carry.min(l.total);
        }
        sheet_model::sync_legacy_mirror(&mut live);

        let mut put = db.put_item().table_name(&table)
            .item("slug", AttributeValue::S(live.slug.clone()))
            .item("state", AttributeValue::S(serde_json::to_string(&live)?))
            .item("version", AttributeValue::N((version + 1).to_string()))
            .item("updated_by", AttributeValue::S("migrate".into()))
            .condition_expression("version = :v")
            .expression_attribute_values(":v", AttributeValue::N(version.to_string()));
        // The activity log rides along untouched (no feed flush).
        if let Some(log) = item.get("log") {
            put = put.item("log", log.clone());
        }
        put.send().await.map_err(|e| format!("{}: put failed ({e}) — rerun", live.slug))?;
        migrated += 1;
        let shape = if let Some(p) = &live.pact {
            format!("pact {}/{}", p.expended, p.total)
        } else {
            live.spell_slots.iter().map(|l| format!("L{} {}/{}", l.level, l.expended, l.total))
                .collect::<Vec<_>>().join(" ")
        };
        eprintln!("  ✓ {} migrated ({shape}, {} counters)", live.slug, live.counters.len());
    }
    eprintln!("migrate-sheets: {migrated} migrated, {skipped} already done");
    Ok(())
}

/// Apply ONE GM action to a live sheet from the control plane — the same
/// `is_migrated` means "has typed slots", which a fighter never will: a
/// sheet with no spell pool at all has nothing to migrate and is current.
fn no_pool(s: &sheet_model::SheetState) -> bool {
    s.spell_slots.is_empty() && s.pact.is_none() && s.slots_total == 0
}

/// read-modify-write the API does, run under human AWS creds instead of a
/// Cognito GM token. For level-up nights when nobody has a token handy.
/// Goes through `sheet_model::apply` (same rules as the table), keeps the
/// optimistic version lock, and lands in the activity log as "gm:cli" so the
/// /dm feed shows it like any other GM action. Never bypass this with a raw
/// DynamoDB write: an old-shape put strips typed fields.
async fn gm_action(args: &[String]) -> Result<()> {
    let slug = required(args, "--slug")?;
    let action_json = required(args, "--action")?;
    let api_stack = arg(args, "--api-stack").unwrap_or_else(|| "AfterdarkApiStack".into());
    let action: sheet_model::Action = serde_json::from_str(&action_json)
        .map_err(|e| format!("--action is not a valid sheet action: {e}"))?;

    let config = aws().await;
    let cfnc = cfn::Client::new(&config);
    let table = stack_output(&cfnc, &api_stack, "StateTableOutput").await?;
    let db = aws_sdk_dynamodb::Client::new(&config);
    use aws_sdk_dynamodb::types::AttributeValue;

    let out = db.get_item().table_name(&table)
        .key("slug", AttributeValue::S(slug.clone()))
        .send().await?;
    let Some(item) = out.item() else {
        return Err(format!("{slug}: no live sheet (seed-states first)").into());
    };
    let state_json = item.get("state").and_then(|v| v.as_s().ok()).cloned()
        .ok_or_else(|| format!("{slug}: item has no state attribute"))?;
    let version = item.get("version").and_then(|v| v.as_n().ok())
        .and_then(|n| n.parse::<u64>().ok())
        .ok_or_else(|| format!("{slug}: item has no version"))?;
    let live: sheet_model::SheetState = serde_json::from_str(&state_json)?;
    if !live.is_migrated() && !no_pool(&live) {
        return Err(format!("{slug}: sheet is pre-migration — run migrate-sheets first").into());
    }

    let mut next = sheet_model::apply(live, action.clone());
    sheet_model::sync_legacy_mirror(&mut next);

    // Same log shape the API writes (who/gm/at/action), same cap of 10.
    let mut log: Vec<serde_json::Value> = item.get("log")
        .and_then(|v| v.as_s().ok())
        .and_then(|j| serde_json::from_str(j).ok())
        .unwrap_or_default();
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    log.push(serde_json::json!({ "who": "gm:cli", "gm": true, "at": at, "action": action }));
    if log.len() > 10 {
        let cut = log.len() - 10;
        log.drain(..cut);
    }

    db.put_item().table_name(&table)
        .item("slug", AttributeValue::S(next.slug.clone()))
        .item("state", AttributeValue::S(serde_json::to_string(&next)?))
        .item("version", AttributeValue::N((version + 1).to_string()))
        .item("updated_by", AttributeValue::S("gm:cli".into()))
        .item("log", AttributeValue::S(serde_json::to_string(&log)?))
        .condition_expression("version = :v")
        .expression_attribute_values(":v", AttributeValue::N(version.to_string()))
        .send().await
        .map_err(|e| format!("{slug}: put failed ({e}) — someone wrote concurrently; rerun"))?;
    eprintln!("  ✓ {} v{} -> v{}: {} | hp {}/{} | {}", next.slug, version, version + 1, next.name, next.hp, next.max_hp, next.class_line);
    Ok(())
}

/// Invite a player: create their Cognito user bound to a character slug.
/// Control-plane (identity creation) — run locally under human creds, never CI.
/// Idempotent: an existing user is reported, not modified (except --resend).
async fn invite(args: &[String]) -> Result<()> {
    let email = required(args, "--email")?;
    let slug = required(args, "--slug")?;
    let stack = arg(args, "--stack").unwrap_or_else(|| "AfterdarkAuthStack".into());
    let api_stack = arg(args, "--api-stack").unwrap_or_else(|| "AfterdarkApiStack".into());
    let resend = args.iter().any(|a| a == "--resend");

    let config = aws().await;
    let client = cfn::Client::new(&config);

    // The slug must be a seeded character, or /sheet will 404 on them. The
    // live table is the authority, not a list copied by hand.
    let table = stack_output(&client, &api_stack, "StateTableOutput").await?;
    let db = aws_sdk_dynamodb::Client::new(&config);
    let seeded = db.get_item().table_name(&table)
        .key("slug", aws_sdk_dynamodb::types::AttributeValue::S(slug.clone()))
        .send().await?
        .item.is_some_and(|i| i.contains_key("state"));
    if !seeded {
        return Err(format!("character {slug} is not seeded in {table} (seed-states first)").into());
    }

    let pool_id = stack_output(&client, &stack, "UserPoolIdOutput").await?;
    let idp = aws_sdk_cognitoidentityprovider::Client::new(&config);

    if idp.admin_get_user().user_pool_id(&pool_id).username(&email).send().await.is_ok() {
        if resend {
            // RESEND re-delivers the invitation for a still-temporary user.
            let temp = temp_password()?;
            idp.admin_create_user()
                .user_pool_id(&pool_id)
                .username(&email)
                .temporary_password(&temp)
                .message_action(aws_sdk_cognitoidentityprovider::types::MessageActionType::Resend)
                .desired_delivery_mediums(aws_sdk_cognitoidentityprovider::types::DeliveryMediumType::Email)
                .send()
                .await?;
            eprintln!("invitation re-sent to {email}");
        } else {
            eprintln!("{email} already exists — nothing sent (use --resend to re-deliver the invite)");
        }
        return Ok(());
    }

    let temp = temp_password()?;
    idp.admin_create_user()
        .user_pool_id(&pool_id)
        .username(&email)
        .temporary_password(&temp)
        .desired_delivery_mediums(aws_sdk_cognitoidentityprovider::types::DeliveryMediumType::Email)
        .user_attributes(attr("email", &email))
        .user_attributes(attr("email_verified", "true"))
        .user_attributes(attr("custom:characterSlug", &slug))
        .send()
        .await?;
    idp.admin_add_user_to_group().user_pool_id(&pool_id).username(&email).group_name("player").send().await?;
    eprintln!("invited {email} as {slug} (group player) — invitation email sent by Cognito");
    eprintln!("they log in at https://ondergang.eternaltuesday.com/login, set a password, then /sheet is theirs");
    Ok(())
}

/// LOCAL bootstrap of the Discord bot stack. Mirrors api_bootstrap: stage the
/// zip in the site bucket, create-or-update the stack, print the outputs —
/// the InteractionsUrl is what goes into the Discord developer portal.
async fn bot_bootstrap(args: &[String]) -> Result<()> {
    let stack = arg(args, "--stack").unwrap_or_else(|| "AfterdarkBotStack".into());
    let site_stack = arg(args, "--site-stack").unwrap_or_else(|| "AfterdarkSiteStack".into());
    let api_stack = arg(args, "--api-stack").unwrap_or_else(|| "AfterdarkApiStack".into());
    let zip = required(args, "--lambda-zip")?;
    let public_key = required(args, "--discord-public-key")?;

    let config = aws().await;
    let client = cfn::Client::new(&config);
    let bucket = stack_output(&client, &site_stack, "SiteBucketNameOutput").await?;
    let state_table = stack_output(&client, &api_stack, "StateTableOutput").await?;

    let bytes = std::fs::read(&zip)?;
    let key = format!("_lambda/flumph-{:x}.zip", Md5::digest(&bytes));
    let s3c = s3::Client::new(&config);
    s3c.put_object().bucket(&bucket).key(&key).body(bytes.into()).send().await?;
    eprintln!("staged bot bootstrap: s3://{bucket}/{key}");

    let status = stack_status(&client, &stack).await;
    let exists = status.as_deref().is_some_and(|s| s != "DELETE_COMPLETE" && s != "ROLLBACK_COMPLETE");

    // /conjure config: the OpenAI key comes from the OPERATOR'S env (never a
    // CLI arg — keeps it out of shell history) and travels as a NoEcho
    // parameter. Env unset on an update keeps the key the stack already has;
    // worker gate token is random and rotates every bootstrap.
    let param = |k: &str| cfn::types::Parameter::builder().parameter_key(k);
    let openai = match std::env::var("OPENAI_API_KEY").ok().filter(|k| !k.trim().is_empty()) {
        Some(k) => param(template::BOT_OPENAI_PARAM).parameter_value(k).build(),
        None if exists => {
            eprintln!("OPENAI_API_KEY not in env — keeping the key the stack already holds");
            param(template::BOT_OPENAI_PARAM).use_previous_value(true).build()
        }
        None => {
            eprintln!("WARNING: OPENAI_API_KEY not in env — /conjure will be dark until re-bootstrap");
            param(template::BOT_OPENAI_PARAM).parameter_value("").build()
        }
    };
    let internal = param(template::BOT_INTERNAL_TOKEN_PARAM).parameter_value(temp_password()?).build();
    let parameters = vec![openai, internal];
    let conjure_allow = arg(args, "--conjure-allow").unwrap_or_else(|| "740308797888921600".into());
    // /loot writes are refused outside this server; unset = refused everywhere.
    let party_guild = arg(args, "--party-guild").unwrap_or_else(|| {
        eprintln!("WARNING: --party-guild not given — /loot will refuse every write until re-bootstrap");
        String::new()
    });
    let params = template::BotParams {
        lambda_s3_bucket: bucket, lambda_s3_key: key, discord_public_key: public_key,
        conjure_allow, party_guild, state_table,
    };
    let body = serde_json::to_string(&template::bot_stack(&params))?;

    if status.as_deref() == Some("ROLLBACK_COMPLETE") {
        client.delete_stack().stack_name(&stack).send().await?;
        wait_settled(&client, &stack, true).await?;
    }
    match stack_status(&client, &stack).await.as_deref() {
        None | Some("DELETE_COMPLETE") => {
            eprintln!("creating bot stack {stack}\u{2026}");
            client.create_stack().stack_name(&stack)
                .capabilities(cfn::types::Capability::CapabilityNamedIam)
                .set_parameters(Some(parameters))
                .template_body(&body).send().await?;
            wait_settled(&client, &stack, false).await?;
        }
        Some(st) if st.ends_with("_COMPLETE") => {
            eprintln!("updating bot stack {stack}\u{2026}");
            match client.update_stack().stack_name(&stack)
                .capabilities(cfn::types::Capability::CapabilityNamedIam)
                .set_parameters(Some(parameters))
                .template_body(&body).send().await {
                Ok(_) => wait_settled(&client, &stack, false).await?,
                Err(e) if format!("{e:?}").contains("No updates are to be performed") => eprintln!("  unchanged"),
                Err(e) => return Err(e.into()),
            }
        }
        Some(st) => return Err(format!("bot stack {stack} is {st}; resolve manually").into()),
    }
    for k in ["InteractionsUrlOutput", "BotHandlerNameOutput"] {
        eprintln!("  {k} = {}", stack_output(&client, &stack, k).await?);
    }
    eprintln!("bot stack ready. Paste InteractionsUrl into the Discord app's Interactions Endpoint URL,");
    eprintln!("then register commands: flumph register --app-id <id> --bot-token <token>");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// memory: s3-cache-policy — media is never immutable; only content-hashed
    /// WASM-app assets are.
    #[test]
    fn cache_control_follows_the_policy() {
        assert_eq!(cache_control("sheet/sheet-abc123.wasm"), "public, max-age=31536000, immutable");
        assert_eq!(cache_control("darkness/darkness-abc123.js"), "public, max-age=31536000, immutable");
        assert_eq!(cache_control("sheet/index.html"), "public, max-age=0, must-revalidate");
        assert_eq!(cache_control("img/radek.webp"), "public, max-age=86400");
        assert_eq!(cache_control("audio/theme.mp3"), "public, max-age=86400");
        assert_eq!(cache_control("index.html"), "public, max-age=0, must-revalidate");
        assert_eq!(cache_control("js/livetable.js"), "public, max-age=0, must-revalidate", "unhashed js is mutable");
    }

    #[test]
    fn content_types_cover_what_the_build_emits() {
        assert_eq!(content_type("sheet/sheet.wasm"), "application/wasm");
        assert_eq!(content_type("img/a.webp"), "image/webp");
        assert_eq!(content_type("a/b.html"), "text/html; charset=utf-8");
        assert_eq!(content_type("js/x.mjs"), "text/javascript; charset=utf-8");
        assert_eq!(content_type("mystery"), "application/octet-stream");
    }

    /// The sync must never sweep staged zips or the dream archive.
    #[test]
    fn protected_prefixes_survive_the_sync() {
        assert!(is_protected("_lambda/flumph-abc.zip"));
        assert!(is_protected("conjured/afterdark-abc.png"));
        assert!(is_protected("conjured/manifest.json"));
        assert!(!is_protected("img/conjured.png"));
        assert!(is_protected("comics/session-iv/print/afterdark-04-print.pdf"));
        assert!(!is_protected("comics/session-iv/page-01.webp"));
        assert!(!is_protected("index.html"));
    }
}
