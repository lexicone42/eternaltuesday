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
        "delete" => delete(&args).await,
        _ => {
            eprintln!("usage: deploy <synth|deploy|delete> [args]  (see crate docs)");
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
async fn is_ours(client: &cfn::Client, name: &str) -> bool {
    client
        .describe_stacks()
        .stack_name(name)
        .send()
        .await
        .ok()
        .and_then(|o| o.stacks().first().and_then(|s| s.description().map(String::from)))
        .is_some_and(|d| d.contains("synthesized by crates/deploy"))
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

    // ---- 1. Ensure the stack ----
    let zone_id = hosted_zone_id(&config, &zone_name).await?;
    let body = serde_json::to_string(&template::site_stack(&domain, &zone_id))?;

    let mut status = stack_status(&client, &stack).await;

    // One-time CDK -> Rust migration: a foreign (CDK-synthesized) stack under
    // this name is deleted first, because logical IDs differ — an in-place
    // update would try to REPLACE the distribution while the old one still
    // holds the domain alias (CNAMEAlreadyExists). Requires --replace-foreign.
    if let Some(s) = status.as_deref() {
        if s != "DELETE_COMPLETE" && !is_ours(&client, &stack).await {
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

    // Delete stale
    let mut deleted = 0;
    for key in remote.keys() {
        if !local.contains_key(key) {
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
