//! A ComfyUI backend: the same prompt and references, painted by an open
//! model on a box of your own. ComfyUI's HTTP API is the whole interface:
//! upload the references, queue a graph, poll the history, fetch the file.
//!
//! The built-in graph is Qwen-Image-Edit (2511 with the Lightning 4-step
//! LoRA by default). Qwen takes three reference images, so [`pack`] keeps the
//! page template and the previous page as they are and tiles everything else
//! into one contact sheet, telling the prompt what it did. Any exported
//! "API format" graph can stand in for the built-in one: its strings may hold
//! `{{prompt}}`, `{{negative}}`, `{{seed}}`, `{{width}}`, `{{height}}` and
//! `{{image1}}`..`{{imageN}}`, which are filled in per page.

use crate::{Usage, image_mime};
use serde_json::{Value, json};
use std::io::Cursor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Latent {
    /// Start from noise at the page size: a fresh page that only looks at
    /// the references.
    Empty,
    /// Start from the first reference (the template) at full denoise: what
    /// ComfyUI's own edit workflows do.
    First,
}

/// Which built-in graph paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// Qwen-Image-Edit: three reference images, quick with the Lightning LoRA.
    Qwen,
    /// FLUX.2 dev: a chain of reference latents, up to about eight images.
    Flux2,
    /// HunyuanImage 3.0 Instruct (community nodes, ComfyUI-HunyuanImage3):
    /// an 80B model that reads up to three reference images itself.
    Hunyuan,
}

#[derive(Debug, Clone)]
pub struct Comfy {
    pub engine: Engine,
    pub url: String,
    pub model: String,
    pub lora: Option<String>,
    pub text_encoder: String,
    pub vae: String,
    pub steps: u32,
    pub cfg: f64,
    pub shift: f64,
    pub seed: u64,
    /// How many reference images the model accepts; more are packed.
    pub max_refs: usize,
    pub latent: Latent,
    /// An exported API-format graph with placeholders, instead of the
    /// built-in Qwen graph.
    pub workflow: Option<Value>,
    /// How long to wait for one page.
    pub timeout_secs: u64,
}

impl Default for Comfy {
    fn default() -> Self {
        Comfy {
            engine: Engine::Qwen,
            url: "http://127.0.0.1:8188".into(),
            model: "qwen_image_edit_2511_bf16.safetensors".into(),
            lora: Some("Qwen-Image-Edit-2511-Lightning-4steps-V1.0-bf16.safetensors".into()),
            text_encoder: "qwen_2.5_vl_7b_fp8_scaled.safetensors".into(),
            vae: "qwen_image_vae.safetensors".into(),
            steps: 4,
            cfg: 1.0,
            shift: 3.1,
            seed: 7,
            max_refs: 3,
            latent: Latent::Empty,
            workflow: None,
            timeout_secs: 3600,
        }
    }
}

/// A name for the manifest: which model painted the book.
impl Comfy {
    /// HunyuanImage 3.0 Instruct-Distil, unquantized: eight steps, cfg 1,
    /// guidance 2.5 (carried in `shift`). `text_encoder` names its vision
    /// encoder file.
    pub fn hunyuan() -> Comfy {
        Comfy {
            engine: Engine::Hunyuan,
            model: "hunyuan_image_3_instruct_distil_bf16.safetensors".into(),
            lora: None,
            text_encoder: "hunyuan_image_3_instruct_distil_siglip2_so400m_naflex.safetensors".into(),
            vae: "hunyuan_image_3_vae_fp16.safetensors".into(),
            steps: 8,
            cfg: 1.0,
            shift: 2.5,
            max_refs: 3,
            ..Comfy::default()
        }
    }

    /// FLUX.2 dev's defaults: twenty steps, guidance 4 (carried in `cfg`),
    /// no LoRA, eight references.
    pub fn flux2() -> Comfy {
        Comfy {
            engine: Engine::Flux2,
            model: "flux2_dev_fp8mixed.safetensors".into(),
            lora: None,
            text_encoder: "mistral_3_small_flux2_bf16.safetensors".into(),
            vae: "flux2-vae.safetensors".into(),
            steps: 20,
            cfg: 4.0,
            max_refs: 8,
            ..Comfy::default()
        }
    }

    pub fn model_name(&self) -> String {
        match &self.workflow { Some(_) => "comfy:workflow".into(), None => format!("comfy:{}", self.model.trim_end_matches(".safetensors")) }
    }
}

fn stem(name: &str) -> &str { name.rsplit('/').next().unwrap_or(name).split('.').next().unwrap_or(name) }

/// Fit the references into `max` images. The template (first, when named
/// `template.png`) and the previous page (the last `earlier-page-*`) keep
/// their own slots; everything else is tiled into one contact sheet. Returns
/// the images to send and a note for the prompt describing the arrangement.
pub fn pack(refs: &[(String, Vec<u8>)], max: usize) -> Result<(Vec<(String, Vec<u8>)>, String), String> {
    let describe = |n: &str| -> String {
        if n == "template.png" { "the blank page template".into() }
        else if n.starts_with("earlier-page-") { "an earlier page of this comic".into() }
        else if n.starts_with("style-reference") { "the sample of this comic's art style".into() }
        else { format!("the reference '{}'", stem(n)) }
    };
    if refs.len() <= max.max(1) {
        let note = refs.iter().enumerate().map(|(i, (n, _))| format!("Picture {} is {}", i + 1, describe(n))).collect::<Vec<_>>().join("; ");
        return Ok((refs.to_vec(), if refs.is_empty() { String::new() } else { format!("\nReference images for this render: {note}.") }));
    }
    let mut fixed: Vec<usize> = vec![];
    if let Some(i) = refs.iter().position(|(n, _)| n == "template.png") { fixed.push(i); }
    if let Some(i) = refs.iter().rposition(|(n, _)| n.starts_with("earlier-page-")) { if !fixed.contains(&i) { fixed.push(i); } }
    if let Some(i) = refs.iter().position(|(n, _)| n.starts_with("style-reference")) { fixed.push(i); }
    while fixed.len() + 1 > max.max(1) { fixed.pop(); }
    let rest: Vec<usize> = (0..refs.len()).filter(|i| !fixed.contains(i)).collect();
    let mut out: Vec<(String, Vec<u8>)> = fixed.iter().map(|&i| refs[i].clone()).collect();
    let mut notes: Vec<String> = out.iter().enumerate().map(|(k, (n, _))| format!("Picture {} is {}", k + 1, describe(n))).collect();
    let tiles: Vec<&(String, Vec<u8>)> = rest.iter().map(|&i| &refs[i]).collect();
    let sheet = contact_sheet(&tiles)?;
    let order = rest.iter().map(|&i| {
        let n = &refs[i].0;
        if n.starts_with("earlier-page-") { "an earlier page of this comic (the cover)".to_string() } else { stem(n).to_string() }
    }).collect::<Vec<_>>().join(", ");
    notes.push(format!("Picture {} is a contact sheet tiling the remaining references left to right, then top to bottom: {order}", out.len() + 1));
    out.push(("contact-sheet.png".into(), sheet));
    let note = format!("\nReference images for this render, {} in all: {}. Where the text above says FIRST, LAST or counts the references, it means this arrangement.", out.len(), notes.join("; "));
    Ok((out, note))
}

/// Tile images into a grid on grey, each scaled to fit a 768px cell, as PNG.
pub fn contact_sheet(images: &[&(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    use image::{GenericImage, Rgba, RgbaImage, imageops::FilterType};
    if images.is_empty() { return Err("nothing to tile".into()); }
    let cell: u32 = 768;
    let pad: u32 = 12;
    let cols = (images.len() as f64).sqrt().ceil() as u32;
    let rows = (images.len() as u32).div_ceil(cols);
    let mut sheet = RgbaImage::from_pixel(cols * (cell + pad) + pad, rows * (cell + pad) + pad, Rgba([200, 200, 200, 255]));
    for (k, (name, bytes)) in images.iter().enumerate() {
        let img = image::load_from_memory(bytes).map_err(|e| format!("{name}: {e}"))?;
        let scaled = img.resize(cell, cell, FilterType::Triangle).to_rgba8();
        let (c, r) = (k as u32 % cols, k as u32 / cols);
        let x = pad + c * (cell + pad) + (cell - scaled.width()) / 2;
        let y = pad + r * (cell + pad) + (cell - scaled.height()) / 2;
        sheet.copy_from(&scaled, x, y).map_err(|e| e.to_string())?;
    }
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(sheet).write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

/// The built-in Qwen-Image-Edit graph, in ComfyUI's API format.
pub fn qwen_graph(c: &Comfy, prompt: &str, images: &[String], width: u32, height: u32) -> Value {
    let mut g = json!({
        "1": {"class_type": "UNETLoader", "inputs": {"unet_name": c.model, "weight_dtype": "default"}},
        "2": {"class_type": "CLIPLoader", "inputs": {"clip_name": c.text_encoder, "type": "qwen_image", "device": "default"}},
        "3": {"class_type": "VAELoader", "inputs": {"vae_name": c.vae}},
        "41": {"class_type": "ModelSamplingAuraFlow", "inputs": {"model": ["1", 0], "shift": c.shift}},
        "42": {"class_type": "CFGNorm", "inputs": {"model": ["41", 0], "strength": 1.0}},
        "20": {"class_type": "TextEncodeQwenImageEditPlus", "inputs": {"clip": ["2", 0], "prompt": prompt, "vae": ["3", 0]}},
        "21": {"class_type": "TextEncodeQwenImageEditPlus", "inputs": {"clip": ["2", 0], "prompt": "", "vae": ["3", 0]}},
        "22": {"class_type": "FluxKontextMultiReferenceLatentMethod", "inputs": {"conditioning": ["20", 0], "reference_latents_method": "index_timestep_zero"}},
        "23": {"class_type": "FluxKontextMultiReferenceLatentMethod", "inputs": {"conditioning": ["21", 0], "reference_latents_method": "index_timestep_zero"}},
        "30": {"class_type": "EmptySD3LatentImage", "inputs": {"width": width, "height": height, "batch_size": 1}},
        "50": {"class_type": "KSampler", "inputs": {"model": ["42", 0], "seed": c.seed, "steps": c.steps, "cfg": c.cfg, "sampler_name": "euler", "scheduler": "simple", "positive": ["22", 0], "negative": ["23", 0], "latent_image": ["30", 0], "denoise": 1.0}},
        "60": {"class_type": "VAEDecode", "inputs": {"samples": ["50", 0], "vae": ["3", 0]}},
        "70": {"class_type": "SaveImage", "inputs": {"images": ["60", 0], "filename_prefix": "comic/page"}}
    });
    if let Some(lora) = &c.lora {
        g["5"] = json!({"class_type": "LoraLoaderModelOnly", "inputs": {"model": ["1", 0], "lora_name": lora, "strength_model": 1.0}});
        g["41"]["inputs"]["model"] = json!(["5", 0]);
    }
    for (k, name) in images.iter().enumerate().take(3) {
        let id = format!("1{k}");
        g[&id] = json!({"class_type": "LoadImage", "inputs": {"image": name}});
        for enc in ["20", "21"] { g[enc]["inputs"][format!("image{}", k + 1)] = json!([id, 0]); }
    }
    if c.latent == Latent::First && !images.is_empty() {
        g["30"] = json!({"class_type": "VAEEncode", "inputs": {"pixels": ["10", 0], "vae": ["3", 0]}});
    }
    g
}

/// The built-in FLUX.2 dev graph: the prompt, then one reference latent per
/// image chained onto the conditioning, each image scaled to a megapixel.
pub fn flux2_graph(c: &Comfy, prompt: &str, images: &[String], width: u32, height: u32) -> Value {
    let mut g = json!({
        "1": {"class_type": "UNETLoader", "inputs": {"unet_name": c.model, "weight_dtype": "default"}},
        "2": {"class_type": "CLIPLoader", "inputs": {"clip_name": c.text_encoder, "type": "flux2", "device": "default"}},
        "3": {"class_type": "VAELoader", "inputs": {"vae_name": c.vae}},
        "20": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["2", 0], "text": prompt}},
        "21": {"class_type": "FluxGuidance", "inputs": {"conditioning": ["20", 0], "guidance": c.cfg}},
        "30": {"class_type": "EmptyFlux2LatentImage", "inputs": {"width": width, "height": height, "batch_size": 1}},
        "40": {"class_type": "RandomNoise", "inputs": {"noise_seed": c.seed}},
        "41": {"class_type": "KSamplerSelect", "inputs": {"sampler_name": "euler"}},
        "42": {"class_type": "Flux2Scheduler", "inputs": {"steps": c.steps, "width": width, "height": height}},
        "50": {"class_type": "SamplerCustomAdvanced", "inputs": {"noise": ["40", 0], "guider": ["43", 0], "sampler": ["41", 0], "sigmas": ["42", 0], "latent_image": ["30", 0]}},
        "60": {"class_type": "VAEDecode", "inputs": {"samples": ["50", 0], "vae": ["3", 0]}},
        "70": {"class_type": "SaveImage", "inputs": {"images": ["60", 0], "filename_prefix": "comic/page"}}
    });
    let mut model = json!(["1", 0]);
    if let Some(lora) = &c.lora {
        g["5"] = json!({"class_type": "LoraLoaderModelOnly", "inputs": {"model": ["1", 0], "lora_name": lora, "strength_model": 1.0}});
        model = json!(["5", 0]);
    }
    let mut cond = json!(["21", 0]);
    for (k, name) in images.iter().enumerate() {
        let (load, scale, enc, refl) = (format!("1{k:02}"), format!("2{k:02}"), format!("3{k:02}"), format!("4{k:02}"));
        g[&load] = json!({"class_type": "LoadImage", "inputs": {"image": name}});
        g[&scale] = json!({"class_type": "ImageScaleToTotalPixels", "inputs": {"image": [load, 0], "upscale_method": "lanczos", "megapixels": 1.0, "resolution_steps": 1}});
        g[&enc] = json!({"class_type": "VAEEncode", "inputs": {"pixels": [scale, 0], "vae": ["3", 0]}});
        g[&refl] = json!({"class_type": "ReferenceLatent", "inputs": {"conditioning": cond, "latent": [enc, 0]}});
        cond = json!([refl, 0]);
    }
    g["43"] = json!({"class_type": "BasicGuider", "inputs": {"model": model, "conditioning": cond}});
    g
}

/// The HunyuanImage 3.0 Instruct graph, after the node pack's own
/// image-editing workflow: one encode node takes the prompt and the images.
pub fn hunyuan_graph(c: &Comfy, prompt: &str, images: &[String], width: u32, height: u32) -> Value {
    let mut g = json!({
        "1": {"class_type": "HunyuanImage3ModelLoader", "inputs": {"model": c.model}},
        "3": {"class_type": "HunyuanImage3VAELoader", "inputs": {"vae_name": c.vae}},
        "30": {"class_type": "HunyuanImage3EmptyLatent", "inputs": {"width": width, "height": height, "batch_size": 1}},
        "50": {"class_type": "KSampler", "inputs": {"model": ["1", 0], "seed": c.seed, "steps": c.steps, "cfg": c.cfg, "sampler_name": "euler", "scheduler": "simple", "positive": ["21", 0], "negative": ["20", 1], "latent_image": ["30", 0], "denoise": 1.0}},
        "21": {"class_type": "HunyuanImage3Guidance", "inputs": {"conditioning": ["20", 0], "guidance_scale": c.shift}},
        "60": {"class_type": "VAEDecode", "inputs": {"samples": ["50", 0], "vae": ["3", 0]}},
        "70": {"class_type": "SaveImage", "inputs": {"images": ["60", 0], "filename_prefix": "comic/page"}}
    });
    if images.is_empty() {
        g["20"] = json!({"class_type": "HunyuanImage3TextEncode", "inputs": {"model": ["1", 0], "prompt": prompt, "width": width, "height": height}});
    } else {
        g["2"] = json!({"class_type": "CLIPVisionLoader", "inputs": {"clip_name": c.text_encoder}});
        g["20"] = json!({"class_type": "HunyuanImage3ImageEncode", "inputs": {"model": ["1", 0], "vae": ["3", 0], "clip_vision": ["2", 0], "prompt": prompt, "width": width, "height": height, "vit_strength": 1.0, "latent_strength": 1.0, "reference_vit_padding": true}});
        for (k, name) in images.iter().enumerate().take(3) {
            let id = format!("1{k}");
            g[&id] = json!({"class_type": "LoadImage", "inputs": {"image": name}});
            g["20"]["inputs"][format!("images.image_{}", k + 1)] = json!([id, 0]);
        }
    }
    g
}

/// Fill an exported graph's placeholders. A string that is exactly a numeric
/// placeholder becomes a number, so INT and FLOAT inputs stay typed.
pub fn fill_workflow(workflow: &Value, prompt: &str, images: &[String], seed: u64, width: u32, height: u32) -> Value {
    fn walk(v: &mut Value, f: &dyn Fn(&str) -> Option<Value>) {
        match v {
            Value::String(s) => { if let Some(n) = f(s) { *v = n; } }
            Value::Array(a) => a.iter_mut().for_each(|x| walk(x, f)),
            Value::Object(o) => o.values_mut().for_each(|x| walk(x, f)),
            _ => {}
        }
    }
    let mut g = workflow.clone();
    walk(&mut g, &|s: &str| {
        match s {
            "{{seed}}" => return Some(json!(seed)),
            "{{width}}" => return Some(json!(width)),
            "{{height}}" => return Some(json!(height)),
            _ => {}
        }
        if !s.contains("{{") { return None; }
        let mut t = s.replace("{{prompt}}", prompt).replace("{{negative}}", "").replace("{{seed}}", &seed.to_string()).replace("{{width}}", &width.to_string()).replace("{{height}}", &height.to_string());
        for (k, name) in images.iter().enumerate() { t = t.replace(&format!("{{{{image{}}}}}", k + 1), name); }
        Some(Value::String(t))
    });
    g
}

/// Paint one image: pack the references, upload them, queue the graph, wait,
/// fetch the PNG and hand back lossless WebP so the page is stamped and
/// served like any other.
pub async fn draw(http: &reqwest::Client, c: &Comfy, prompt: &str, refs: &[(String, Vec<u8>)], size: &str) -> Result<(Vec<u8>, Usage), String> {
    let (w, h) = size.split_once('x').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))).ok_or("bad size")?;
    let limit = if c.workflow.is_some() || c.engine == Engine::Flux2 { c.max_refs } else { c.max_refs.min(3) };
    let (images, note) = pack(refs, limit)?;
    // Qwen's encoder calls its inputs "Picture N"; FLUX.2 prompts say "image N".
    let note = match c.engine {
        Engine::Flux2 => note.replace("Picture ", "image "),
        Engine::Hunyuan => (1..=3).fold(note, |n, k| n.replace(&format!("Picture {k} is"), &format!("the {} image is", ["first", "second", "third"][k - 1]))),
        Engine::Qwen => note,
    };
    let prompt = format!("{prompt}{note}");
    let mut names = vec![];
    for (name, bytes) in &images {
        let part = reqwest::multipart::Part::bytes(bytes.clone()).file_name(name.clone()).mime_str(image_mime(name)).unwrap();
        let form = reqwest::multipart::Form::new().part("image", part).text("overwrite", "true").text("subfolder", "comic");
        let r: Value = http.post(format!("{}/upload/image", c.url)).multipart(form).send().await.map_err(|e| format!("ComfyUI at {}: {}", c.url, e.without_url()))?
            .json().await.map_err(|e| format!("upload {name}: {e}"))?;
        let uploaded = r["name"].as_str().ok_or_else(|| format!("upload {name}: {r}"))?;
        let sub = r["subfolder"].as_str().unwrap_or("");
        names.push(if sub.is_empty() { uploaded.to_string() } else { format!("{sub}/{uploaded}") });
    }
    let graph = match &c.workflow { Some(wf) => fill_workflow(wf, &prompt, &names, c.seed, w, h), None => match c.engine { Engine::Flux2 => flux2_graph(c, &prompt, &names, w, h), Engine::Hunyuan => hunyuan_graph(c, &prompt, &names, w, h), Engine::Qwen => qwen_graph(c, &prompt, &names, w, h) } };
    // Queue and walk away: the server paints unattended and keeps the image
    // under output/<label>; nothing comes back to this process.
    let detach = std::env::var("COMFY_QUEUE_ONLY").ok().filter(|l| !l.is_empty());
    let mut graph = graph;
    if let (Some(label), Some(nodes)) = (&detach, graph.as_object_mut()) {
        for n in nodes.values_mut() { if n["class_type"] == "SaveImage" { n["inputs"]["filename_prefix"] = json!(label); } }
    }
    let queued: Value = http.post(format!("{}/prompt", c.url)).json(&json!({"prompt": graph, "client_id": "comic"})).send().await.map_err(|e| e.without_url().to_string())?
        .json().await.map_err(|e| e.without_url().to_string())?;
    if let Some(err) = queued.get("error") {
        let nodes = queued.get("node_errors").map(|n| n.to_string()).unwrap_or_default();
        return Err(format!("ComfyUI refused the graph: {} {}", err["message"].as_str().unwrap_or(""), nodes.chars().take(600).collect::<String>()));
    }
    let id = queued["prompt_id"].as_str().ok_or_else(|| format!("no prompt id: {queued}"))?.to_string();
    if let Some(label) = detach { return Err(format!("queued as {label} ({id}); not waiting")); }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(c.timeout_secs);
    let outputs = loop {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let hist: Value = http.get(format!("{}/history/{id}", c.url)).send().await.map_err(|e| e.without_url().to_string())?.json().await.unwrap_or(Value::Null);
        if let Some(entry) = hist.get(&id) {
            if entry["status"]["status_str"] == "error" {
                let msg = entry["status"]["messages"].to_string();
                return Err(format!("ComfyUI failed: {}", msg.chars().take(800).collect::<String>()));
            }
            if let Some(o) = entry.get("outputs") { break o.clone(); }
        }
        if std::time::Instant::now() > deadline { return Err(format!("ComfyUI did not finish within {} s", c.timeout_secs)); }
    };
    let img = outputs.as_object().and_then(|m| m.values().find_map(|n| n["images"].as_array().and_then(|a| a.first().cloned()))).ok_or("ComfyUI returned no image")?;
    let url = format!("{}/view?filename={}&subfolder={}&type={}", c.url, img["filename"].as_str().unwrap_or(""), img["subfolder"].as_str().unwrap_or(""), img["type"].as_str().unwrap_or("output"));
    let bytes = http.get(url).send().await.map_err(|e| e.without_url().to_string())?.bytes().await.map_err(|e| e.without_url().to_string())?;
    let decoded = image::load_from_memory(&bytes).map_err(|e| format!("output image: {e}"))?;
    let mut webp = Cursor::new(Vec::new());
    decoded.write_to(&mut webp, image::ImageFormat::WebP).map_err(|e| e.to_string())?;
    Ok((webp.into_inner(), Usage::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]))).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn few_references_pass_through_with_a_note() {
        let refs = vec![("template.png".to_string(), png(8, 8)), ("radek.webp".to_string(), png(8, 8))];
        let (out, note) = pack(&refs, 3).unwrap();
        assert_eq!(out.len(), 2);
        assert!(note.contains("Picture 1 is the blank page template") && note.contains("Picture 2 is the reference 'radek'"));
    }

    #[test]
    fn many_references_keep_the_template_and_previous_page_and_tile_the_rest() {
        let refs: Vec<(String, Vec<u8>)> = ["template.png", "grozz.webp", "radek.webp", "hiram-poses.webp", "earlier-page-0.webp", "earlier-page-1.webp"]
            .iter().map(|n| (n.to_string(), png(16, 24))).collect();
        let (out, note) = pack(&refs, 3).unwrap();
        let names: Vec<&str> = out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["template.png", "earlier-page-1.webp", "contact-sheet.png"]);
        assert!(note.contains("Picture 3 is a contact sheet") && note.contains("grozz, radek, hiram-poses, an earlier page of this comic (the cover)"), "{note}");
        let sheet = image::load_from_memory(&out[2].1).unwrap();
        assert_eq!((sheet.width(), sheet.height()), (2 * 780 + 12, 2 * 780 + 12));
    }

    #[test]
    fn a_style_sample_keeps_its_own_slot() {
        let refs: Vec<(String, Vec<u8>)> = ["grozz.webp", "radek.webp", "hiram.jpeg", "style-reference.webp"].iter().map(|n| (n.to_string(), png(16, 16))).collect();
        let (out, note) = pack(&refs, 3).unwrap();
        assert_eq!(out.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["style-reference.webp", "contact-sheet.png"]);
        assert!(note.contains("Picture 1 is the sample of this comic's art style") && note.contains("grozz, radek, hiram"), "{note}");
    }

    #[test]
    fn the_qwen_graph_wires_the_images_the_lora_and_the_size() {
        let c = Comfy { seed: 42, ..Comfy::default() };
        let g = qwen_graph(&c, "a page", &["comic/a.png".into(), "comic/b.png".into()], 1024, 1536);
        assert_eq!(g["20"]["inputs"]["prompt"], "a page");
        assert_eq!(g["20"]["inputs"]["image1"], json!(["10", 0]));
        assert_eq!(g["21"]["inputs"]["image2"], json!(["11", 0]));
        assert!(g["20"]["inputs"].get("image3").is_none());
        assert_eq!(g["11"]["inputs"]["image"], "comic/b.png");
        assert_eq!(g["41"]["inputs"]["model"], json!(["5", 0]));
        assert_eq!(g["30"]["inputs"]["height"], 1536);
        assert_eq!(g["50"]["inputs"]["seed"], 42);
        let plain = Comfy { lora: None, latent: Latent::First, ..Comfy::default() };
        let g = qwen_graph(&plain, "p", &["x.png".into()], 1024, 1024);
        assert_eq!(g["41"]["inputs"]["model"], json!(["1", 0]));
        assert_eq!(g["30"]["class_type"], "VAEEncode");
    }

    #[test]
    fn the_flux2_graph_chains_a_reference_latent_per_image() {
        let c = Comfy::flux2();
        let g = flux2_graph(&c, "a panel", &["a.png".into(), "b.png".into(), "c.png".into()], 1184, 880);
        assert_eq!(g["2"]["inputs"]["type"], "flux2");
        assert_eq!(g["20"]["inputs"]["text"], "a panel");
        assert_eq!(g["400"]["inputs"]["conditioning"], json!(["21", 0]));
        assert_eq!(g["401"]["inputs"]["conditioning"], json!(["400", 0]));
        assert_eq!(g["402"]["inputs"]["latent"], json!(["302", 0]));
        assert_eq!(g["43"]["inputs"]["conditioning"], json!(["402", 0]));
        assert_eq!(g["43"]["inputs"]["model"], json!(["1", 0]));
        assert_eq!(g["42"]["inputs"]["width"], 1184);
        let none = flux2_graph(&c, "p", &[], 1024, 1024);
        assert_eq!(none["43"]["inputs"]["conditioning"], json!(["21", 0]));
        assert_eq!(c.model_name(), "comfy:flux2_dev_fp8mixed");
    }

    #[test]
    fn an_exported_workflow_is_filled_in_and_numbers_stay_numbers() {
        let wf = json!({"a": {"inputs": {"text": "draw: {{prompt}}", "seed": "{{seed}}", "width": "{{width}}", "image": "{{image2}}", "note": "{{image1}} then {{image2}}"}}});
        let g = fill_workflow(&wf, "the page", &["one.png".into(), "two.png".into()], 9, 512, 768);
        assert_eq!(g["a"]["inputs"]["text"], "draw: the page");
        assert_eq!(g["a"]["inputs"]["seed"], 9);
        assert_eq!(g["a"]["inputs"]["width"], 512);
        assert_eq!(g["a"]["inputs"]["image"], "two.png");
        assert_eq!(g["a"]["inputs"]["note"], "one.png then two.png");
    }

    #[test]
    fn the_model_name_credits_the_painter() {
        assert_eq!(Comfy::default().model_name(), "comfy:qwen_image_edit_2511_bf16");
        assert_eq!(Comfy { workflow: Some(json!({})), ..Comfy::default() }.model_name(), "comfy:workflow");
    }
}
