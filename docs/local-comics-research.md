# Local comic generation on Strix Halo: research notes (2026-11-29)

Web research only. Each claim is tagged: **[primary]** = model card / official docs / source code / repo README read directly;
**[community]** = forum or issue report, single-source; **[secondary]** = blog/news summary; **[inference]** = my reasoning, not sourced.
Nothing here was run on the box.

## 0. Things that changed since the current setup was chosen

- **Qwen-Image-2.1** (released 2026-09-20; Turbo 2026-10-09): 7B single-stream DiT, Qwen3-VL 8B encoder, unified T2I + edit,
  **up to 10 reference images**, native 2K, 40 steps base / 8 steps Turbo at CFG 1. [primary: QwenLM README]
  - ComfyUI core has a `TextEncodeQwenImage21` node with an autogrow `images` input (`image_1`..`image_16`), a `resolution`
    input for reference size, and it emits positive, negative and a matching empty latent. [primary: ComfyUI `comfy_extras/nodes_qwen.py`, master]
  - Licence is the **Qwen Research License**, not Apache 2.0. Secondary sources quote "Non-Commercial shall mean for research or
    evaluation purposes only"; whether a hobby comic counts is not clear and I did not read the licence text itself. [secondary; unverified]
  - At 7B it should be roughly 3x cheaper per step than 20B Qwen-Image-Edit on a bandwidth-limited box. [inference]
- **MiniMax H3-Image** (weights 2026-11-10): 33B, up to 16 references, 6 steps no CFG; licence excludes US, EU, UK and South
  Korea. [secondary: kombitz roundup, several news items] Not usable from the US without a licence request.
- ai-toolkit lists Qwen-Image-2.1 / 2.1 Turbo as trainable (editing "when the dataset has control images"). [primary: ai-toolkit README]

## 1. Qwen-Image-Edit 2511 / 2509 multi-character consistency

### How references are actually consumed (explains the observed result)
From ComfyUI source, `TextEncodeQwenImageEditPlus` [primary]:
- Takes `image1..image3` only.
- Each image goes down two paths: the VLM path, resized to a **384x384 area** (~0.15 MP), and the VAE reference-latent path,
  resized to **~1 MP** (multiples of 8).
- It prepends `Picture 1: ... Picture 2: ...` to the prompt automatically. So "Picture 1 / Picture 2 / Picture 3" is the label
  the encoder literally sees in ComfyUI. (An official SGLang example uses "Figure 1/2" [secondary]; "Picture N" matches the node.)
- Fixed system prompt: "Describe the key features of the input image ... explain how the user's text instruction should alter
  or modify the image ... maintaining consistency with the original input where appropriate." This is an *edit* framing.

Consequences [inference]:
- A cast contact sheet is seen semantically at ~0.15 MP, so each face is a few dozen pixels to the VLM; identity then rides
  almost entirely on the 1 MP VAE latent. Separate per-character images use the slots far better than one sheet.
- Page template + previous page + cast sheet are three full-page images at 1 MP each; with an edit-framed system prompt the
  cheapest solution for the model is to reproduce what the references look like (portraits in boxes), which matches what you saw.
- Sequence length is output + 3 reference latents, so roughly 4x the tokens of a plain T2I step. Dropping a reference is a
  direct speed win on this box.

### Passing more than 3 references
- Stock node: 3. [primary]
- `lrzjason/Comfyui-QwenEditUtils`: `TextEncodeQwenImageEditPlus` (lrzjason variant) and `...PlusPro` take 5;
  `TextEncodeQwenImageEditPlusCustom_lrzjason` takes a config list with per-image `to_ref` (VAE latent) / `to_vl` (VLM) switches,
  per-image sizes, and a `main_image_index`. README says the repo is succeeded by **ComfyUI-EditUtils** (Qwen + Flux2 Klein). [primary: README]
  The per-image `to_ref`/`to_vl` switch is the useful part: e.g. send the layout template to VL only, characters to both.
- musubi-tuner docs: 2509/2511 accept any number of control images but "correct operation is only confirmed up to 3". [primary]
- A 2026 arXiv paper (UniRef-Image-Edit) describes 2511 as typically limited to 2-3 references. [secondary]
- Verdict: more than 3 is possible mechanically; the model was trained for 1-3 and degrades beyond. If you need 4+ characters
  on a page, Qwen-Image-2.1 (10) or FLUX.2 dev (~6-10) are the models built for it.

### Settings
- Official (model card, diffusers): 40 steps, `true_cfg_scale` 4.0, negative prompt a single space, bf16. [primary]
- ComfyUI template: 4 steps / CFG 1 with `Qwen-Image-Edit-2511-Lightning-4steps-V1.0-bf16`; turbo off = 40 steps / CFG 4. [primary: docs.comfy.org]
- Graph used by the official template per a third-party skill doc [secondary, consistent with template]: `UNETLoader` ->
  `LoraLoaderModelOnly` (optional) -> `ModelSamplingAuraFlow` shift **3.1** -> `CFGNorm` strength 1; `TextEncodeQwenImageEditPlus`
  for positive and negative, each through `FluxKontextMultiReferenceLatentMethod` = `index_timestep_zero`; euler / simple.
  Feed the KSampler a latent whose size matches the reference geometry (VAEEncode of the scaled image), not an arbitrary
  `EmptyLatentImage`, otherwise the edit shifts/zooms.
- kyuz0's Strix Halo toolbox ships 2511 BF16 workflows at **20 steps** and 4-step LoRA; so 20 steps is a used middle ground. [primary: repo]
- Multi-reference at high true CFG is fragile: a May 2026 HF forum thread reports 3-ref artifacts at CFG 2.7 / 33 steps that
  vanish with Lightning at CFG 1. The (unofficial) reply suggests true CFG **1.4-1.6**, 33-40 steps, blank negative, native
  sampler; or two-stage: Lightning 4-step for composition, then a bf16 low-CFG refinement pass. OP fixed their case by
  removing the negative prompt. [community; hypothesis not confirmed]

### Lightning LoRA and prompt adherence
- Could not find a primary source measuring prompt adherence for the 2511 Lightning LoRA. [not verified]
- What is documented: Lightning runs at CFG 1 (no true CFG, negative prompt unused). [primary] Losing CFG generally weakens
  prompt-vs-reference balance, which fits "kept the references, ignored the scene". [inference]
- Community reports: 2511 + 4-step looks "cartoony"; one user prefers 2511 base + **2509 8-step LoRA at 8 steps, CFG 2.5**;
  another found the 2511 8-step LoRA patchy; maintainer says the 4-step LoRA can simply be run at 8 steps. [community: lightx2v discussions #2, #7, #11]
- Things worth trying, cheapest first [inference unless noted]:
  1. Run the 4-step LoRA at 8 steps, and/or LoRA strength < 1 with CFG 1.5-2.5.
  2. No LoRA, 20 steps, CFG ~1.5-2.5, blank negative (on this box ~10+ min/page; kyuz0 measured 667 s for 20 steps at 1.6 MP).
  3. Shorten the prompt: panel-by-panel scene text first, style last; say explicitly what each picture is for
     ("Picture 1 is only a layout guide; draw new content in each panel", "the woman from Picture 2 ...").
  4. Generate per panel (one scene, 1-3 character refs) and composite the page in code. You already letter in code, so
     layout in code removes the template reference entirely and frees a slot.

### 2509 fp8 "dark smear"
See section 4. Short version: several distinct fp8 files exist and some produce noise in stock ComfyUI on any GPU; bf16 is the
supported path on gfx1151.

## 2. FLUX.2 dev and klein multi-reference in ComfyUI

### Workflow shape (native nodes)
Verified from a workflow JSON that matches the official template [secondary file, node names confirmed in Comfy docs]:
- Loaders: `UNETLoader` (`flux2_dev_fp8mixed.safetensors`), `CLIPLoader` type `flux2` (`mistral_3_small_flux2_bf16` or `_fp8`),
  `VAELoader` (`flux2-vae.safetensors`).
- Per reference: `LoadImage` -> `ImageScaleToTotalPixels` (1 MP) -> `VAEEncode` -> `ReferenceLatent`.
- Conditioning chain: `CLIPTextEncode` -> `FluxGuidance` (4) -> `ReferenceLatent` -> `ReferenceLatent` -> ... -> `BasicGuider`.
  Add references by chaining more `ReferenceLatent` nodes.
- Sampling: `RandomNoise`, `KSamplerSelect` (euler), `Flux2Scheduler` (steps 20, width, height), `EmptyFlux2LatentImage`,
  `SamplerCustomAdvanced` -> `VAEDecode`.
- No negative prompt / true CFG: dev is guidance-distilled. [primary: BFL repo table]

### How many references
- Comfy docs/blog: "up to 10". [primary] BFL prompting guide: dev "approximately 6" recommended; pro 8, flex 10. [primary: docs.bfl.ai]
- klein: API takes up to 4 images total. [secondary: DataCamp; BFL overview table says "Up to 4" ambiguously] Comfy klein
  templates use 2. Not firmly verified for local use.
- Every reference adds ~1 MP of tokens, so on this box each extra reference costs real time. Scaling references to 0.5 MP is
  a reasonable trade. [inference]

### Settings
- dev: 20 steps (template) to 50 (BFL reference), guidance 4, euler + `Flux2Scheduler`. [primary/secondary]
- klein distilled (4B, 9B): 4 steps; klein Base: 50 steps. [primary: BFL repo] Text encoders `qwen_3_4b` (4B) and
  `qwen_3_8b_fp8mixed` (9B); same `flux2-vae`. [primary: docs.comfy.org]
- 9B KV variant: KV caching for references, "faster than standard 9B at equal quality for image editing". [primary: BFL repo]
- Prompting: refer to "image 1", "image 2" and state each one's role; klein has no prompt upsampling and weights the start
  of the prompt most; FLUX.2 accepts JSON prompts (scene / subjects[description, position, action] / style / camera), which
  suits generated comic scripts. BFL's own comic example repeats the full character description in every panel prompt. [primary: docs.bfl.ai]

### Versus Qwen-Image-Edit
- No rigorous head-to-head found for anime-style multi-character work. [not verified]
- Community opinion is split (some say FLUX.2 consistency is clearly better; some say klein edit is weaker than Qwen edit;
  some say parity). [community]
- Structural differences that matter here [primary facts, inference on impact]: FLUX.2 dev is 32B + 24B Mistral encoder
  (heaviest per step on this box); klein 4B/9B are 5-8x smaller with 4-step distilled variants, so klein is the model whose
  speed actually suits bandwidth-limited hardware; Qwen 2511 is 20B.

### Licences
- **FLUX.2 klein 4B and 4B Base: Apache 2.0.** [primary]
- **FLUX.2 dev, klein 9B / 9B Base / 9B KV: FLUX Non-Commercial License.** [primary] The licence text says BFL claims no
  ownership of outputs and "You may use Output for any purpose (including for commercial purposes), except as expressly
  prohibited herein"; the model itself may not be used/deployed commercially without a licence. The FLUX.2 dev model card says
  the same. [secondary quote of licence + model card] A HF discussion disputes the reading for klein 9B (licence labelled v2.1);
  read the LICENSE in the exact repo before relying on it. For a non-commercial hobby comic both are fine.
- Qwen-Image-Edit 2509/2511: Apache 2.0. [primary] Qwen-Image-2.1: research licence (see section 0).

## 3. Training LoRAs on ROCm

### Trainers
| Trainer | ROCm status | Notes |
|---|---|---|
| **musubi-tuner** (kohya) | Demonstrated on Strix Halo by a third party for FLUX.2 klein 4B/9B and Z-Image (Feb-Mar 2026) | Docs do not mention non-CUDA. Supports Qwen-Image, Edit, Edit-2509, Edit-2511 (`--model_version edit-2511`), FLUX.2 dev/klein. |
| **sd-scripts** (kohya) | Demonstrated on Strix Halo for Anima (Mar 2026) | Same blog series. |
| **SimpleTuner** | README lists AMD as supported: 7900 XTX and MI300X verified, `pip install 'simpletuner[rocm]'`, "AMD uses more memory" | Supports Qwen Image, Qwen Edit (reference-input path), FLUX.2. A Strix Halo user mentions using it locally (TheRock discussion). Strix Halo not officially verified. |
| **ai-toolkit** (ostris) | README says Nvidia GPU; Apple Silicon experimental; no ROCm | A ROCm PR (#559) was closed; community forks/WSL guides exist for RDNA4. Not verified on gfx1151. |
| **diffusion-pipe** | Could not verify either way | Not researched to a conclusion. |
| DiffSynth-Studio | AMD's own Qwen-Image fine-tune notebook uses it, on MI300X | Also the framework Qwen points to for 2.1 LoRA training. |

Sources: bitgamma blog (Strix Halo guides), musubi-tuner docs, SimpleTuner README, ai-toolkit README, AMD AI developer hub. [primary READMEs; community blog]

Recommendation [inference]: musubi-tuner is the best-evidenced path on this exact hardware. The bitgamma `musubi.sh` wrapper
installs ROCm nightly wheels for gfx1151 and wraps cache/train steps.

### musubi-tuner specifics [primary: docs]
- Qwen: use the **bf16** Comfy-Org files (`qwen_image_edit_2511_bf16.safetensors`, `qwen_2.5_vl_7b.safetensors`,
  `qwen_image_vae.safetensors`); "do not use fp8_scaled or fp8_e4m3fn variants" as inputs. `--network_module networks.lora_qwen_image`,
  `--mixed_precision bf16`, `--timestep_sampling shift --discrete_flow_shift 2.2` (or `qwen_shift`), example lr 5e-5, dim 16,
  adamw8bit, `--sdpa`. 42 GB VRAM at 1024/bs1 with no memory options, so with 160 GB there is no need for fp8/block swap; skip
  `--fp8_base` given the fp8 issues in section 4.
- For character/style LoRAs you can train on the T2I `original` model or on edit-2511 with control images; edit training
  needs paired control images and more memory.
- FLUX.2: train on **klein Base 4B/9B** (docs and BFL both say distilled models are for inference), `--network_module networks.lora_flux_2`,
  `--timestep_sampling flux2_shift`, lr 1e-4, dim 32. Use `ae.safetensors` from the FLUX.2-dev repo; the klein repo VAE is not
  compatible (bitgamma). LoRAs trained on Base are used on the distilled model at inference (bitgamma tested this way).

### Dataset and captions
- bitgamma (klein on Strix Halo): 20-200 images, start with 50-100, 1024x1024 single resolution preferred; **style: empty
  captions worked**; **character: trigger word + short description**; dim 8-16 for simple styles, 32-64 for characters;
  10-50 epochs; in their run epoch 20 was best and 30 overtrained. [community]
- ai-toolkit convention: image + same-name `.txt`, `[trigger]` placeholder, automatic bucketing, no upscaling. [primary]
- General practice for a style LoRA: caption content, do not name the style, so the style binds to the trigger/unconditional;
  for a character: caption what varies (pose, outfit, setting), leave fixed traits to the trigger. [inference / common practice, not sourced here]

### Lettering and caption boxes in training images
- A Civitai guide on manga/comic datasets: text "really confuses" the model; remove text inside bubbles (white them out) and
  tag "blank speech bubble"; crop out sound effects/panel borders or tag them. [community, written for SD-era models]
- Alternative: masked loss (multiply the loss by a mask over lettered regions). [community write-up] I did not confirm
  masked-loss support in musubi-tuner's Qwen/FLUX.2 docs. [not verified]
- For you: train on the **un-lettered** page renders (you letter in code, so they exist), and preferably on single panels
  rather than whole pages, otherwise a style LoRA also learns "multi-panel page with boxes". [inference]

### Training time
- **No published step times for Qwen-Image or FLUX.2 LoRA training on Strix Halo were found.** bitgamma gives no timings;
  their Z-Image run used ~110 GB. [not verified]
- Rough estimate [inference]: a training step (forward + backward with gradient checkpointing) costs about 2.5-4x an inference
  step. At your 30-60 s/step for 20B at 1 MP that is 1.5-4 min/step, so 2000 steps is on the order of 2-5 days for Qwen 20B
  at 1024. Training at 512-768 cuts that 2-4x. klein 4B/9B Base should be several times faster and is the realistic target
  for iterating on this box; Qwen-Image-2.1 (7B) similar, if the licence is acceptable.

## 4. fp8 on ROCm / Strix Halo, flags and performance

### fp8 garbage output
- No report found that exactly matches "Qwen-Image-Edit 2509 fp8 dark smear on gfx1151". [not verified]
- Closest evidence:
  - lightx2v 2511 discussion #1 (Dec 2025): the `fp8_e4m3fn_scaled_lightning` file gives **pure noise in stock ComfyUI on any
    hardware**; fix was a separate `..._scaled_lightning_comfyui.safetensors` (LoRA already merged, do not stack the LoRA) or
    Comfy's `fp8mixed` file + bf16 LoRA, on ComfyUI >= 0.6.0. So fp8 file flavour (plain e4m3fn vs scaled vs fp8mixed vs
    ComfyUI-keyed) matters independent of GPU. [community, maintainer reply]
  - ComfyUI #11519 (gfx1201, open): fp8 weights are loaded then "manual cast: torch.bfloat16", i.e. fp8 on AMD is storage only,
    with no speed gain for Qwen; `fp8_e4m3fn_fast` / `--fast` changes the path. [community]
  - ComfyUI #15084 (gfx1201): `int8_convrot` diffusion models give black images; fp8_scaled fine. #15436: grey images with
    dynamic VRAM on ROCm 7.14 wheels, fixed by `--disable-dynamic-vram` or newer nightlies. #14249 (gfx1151): NaN/black in
    bf16 for one pixel-space model, fixed by `--force-fp32`. #12839: black/mosaic 2511 output was an undervolted GPU. [secondary summary of issues, Aug 2026; I did not open each issue]
- Practical position [inference]: with 160 GB there is no memory reason to use fp8 here, and fp8 gives no speed on ROCm
  (weights are cast to bf16 for compute). Use **bf16 diffusion weights** for everything; kyuz0 states "BF16 is the default
  because gfx1151 has native BF16 matrix support". [primary: kyuz0 README] If 2509 is wanted, fetch `qwen_image_edit_2509_bf16`.
- If a model only ships quantised: GGUF via ComfyUI-GGUF is the alternative path (kyuz0 ships Q4_K_M / Q6_K GGUF workflows
  using a fork, `kyuz0/ComfyUI-GGUF-H3`). GGUF dequantises per layer, so expect it to be slower than bf16, not faster. [primary for existence; inference on speed]
- Diagnostic order for black/garbage output: `--fp32-vae` (decode only), then `--force-fp32` (everything, slow), remove `--fast`,
  try `--disable-dynamic-vram`. [secondary]

### Launch flags used by the Strix Halo toolbox [primary: kyuz0 README + benchmark page]
`--disable-mmap --gpu-only --disable-smart-memory --cache-none --bf16-vae`
- `--disable-mmap`: "critical for Strix Halo"; mmap above 64 GB is very slow/hangs due to a ROCm issue.
- `--bf16-vae`: avoids OOM in VAE decode. Caveat: it breaks the LTX audio VAE on ComfyUI 0.33 (ComfyUI #13550); drop it for LTX. [community]
- `--cache-none`: frees models between nodes; costs reload time. With 160 GB and one model family per run you may prefer to
  keep caching on. [inference]
- VAE tiling cut decode "from minutes to seconds" (kyuz0, Sept 2025). [community]

### Attention backend [primary: AMD ROCm blog, 2026-07-20]
- Stable default: `--use-pytorch-cross-attention` (SDPA via AOTriton). Add `--disable-xformers` so xformers cannot override.
- Fastest measured: `--use-flash-attention` with the CK backend: on **Strix Halo, Wan 2.2 T2V ~43% and I2V ~50% faster** than
  SDPA/AOTriton. Requires the DAO-AILab flash-attn package built for ROCm; described as experimental on RDNA.
- `--use-split-cross-attention` / `--use-quad-cross-attention` are memory savers only; not useful with 160 GB.
- Sage attention: slower than SDPA on Strix Halo, not recommended.
- MIGraphX: found nothing current recommending it for these DiT models in ComfyUI. [not verified]

### Environment / system [community: ROCm/TheRock discussion #2845, Jan-Aug 2026]
- `HIP_FORCE_DEV_KERNARG=1`: -17.5% per-step time on LTX-2 on gfx1151; with `PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True`
  -33% at ~7k tokens (torch 2.15 + rocm 10.1 nightly, Aug 2026). Single report; cheap to test.
- `HSA_ENABLE_SDMA=0` / `HSA_USE_SVM=0`: no longer needed on current nightlies with a fixed kernel.
- Super-linear slowdown at long sequences (~15k tokens) remains open (TheRock #7569). Relevant to multi-reference pages:
  1.6 MP output + 3 x 1 MP refs is already ~18k tokens for a 2x2-patch DiT, so you may be in that regime. Fewer/smaller
  references and ~1 MP output may give a better-than-linear speedup. [inference from that report]
- Performance governor / CoreCtrl: only 2-4%. Kernel with the gfx1151 stability fixes is required for long runs (TheRock #2591, #2991).

### Published timings on Strix Halo (kyuz0, 128 GB Framework Desktop, 2026-02-13, cold runs) [primary: benchmark_results.json]
| Workflow | Size | Time |
|---|---|---|
| Qwen-Image 2512 bf16, 20 steps | 1328x1328 | 359 s |
| Qwen-Image 2512 bf16, 4-step LoRA | 1328x1328 | 75 s |
| Qwen-Image-Edit 2511 bf16, 20 steps | ~1.6 MP | 667 s |
| Qwen-Image-Edit 2511 bf16, 4-step LoRA | ~1.6 MP | 113 s |
| Wan 2.2 I2V 14B fp16, 4-step LoRA | 1280x720, 41 frames | 2029 s |
| Wan 2.2 T2V 14B fp16, 4-step LoRA | 1280x720, 41 frames | 2007 s |
| HunyuanVideo 1.5 I2V, 4-step LoRA | 1280x720, 61 frames | 947 s |
| LTX-2 I2V bf16 | 1280x720, 121 frames | 616 s |
Single-image-reference Qwen edit at ~30 s/step is consistent with your 30-60 s/step with three references.

## 5. Image-to-video for 3-5 s panel animation

- **LTX-2 / LTX-2.3** (Lightricks; 2.3 released 2026-03-05, 22B, audio+video): fastest published on Strix Halo: 121 frames at
  720p in ~10 min (LTX-2, kyuz0, Feb 2026). kyuz0 toolbox ships LTX-2.3 T2V/I2V bf16 and Q6_K GGUF workflows (128 GB
  recommended). Per-step at 544x960 8-step distilled: 35 s (73 frames), 49-73 s (97 frames). [primary/community]
- **LTX-2.5** (ComfyUI day-0 2026-08-12): dev + distilled open weights, T2V/I2V/first-last-frame, 2-20 s, up to 4K. Licence and
  size not stated in the Comfy post; no Strix Halo timings found. [primary for existence; rest not verified]
- **Wan 2.2 I2V 14B** + 4-step LightX2V LoRA: best-established quality and anime handling, but slow here: ~34 min for 41 frames
  at 720p (kyuz0); AMD's own Windows run: 640x640, 81 frames, 4 steps, ~27 min. Flash-attention CK reportedly gives ~50% on
  Strix Halo I2V. Running at 480p would cut this substantially. [primary] Wan 3.0 is API-only. [secondary]
- **HunyuanVideo 1.5** I2V with 4-step LoRA: ~16 min for 61 frames at 720p (kyuz0). [primary]
- **MiniMax H3 / HyperFlow H3 Flash** (Aug / Nov 2026): top open-weights video model by arena ranking, in kyuz0's toolbox
  (GGUF), but the licence excludes the US/EU/UK/South Korea. [secondary]
- Suggestion [inference]: start with LTX-2.3 distilled I2V (about 10 min per clip, more frames than needed), fall back to
  Wan 2.2 I2V at 480p for panels where LTX mangles the cel style.

## Suggested next experiments (cheapest first) [inference]
1. Qwen 2511 bf16, same page, 4-step LoRA at 8 steps and at CFG ~1.5-2 with reduced LoRA strength; drop the "previous page"
   reference; say what each Picture is for.
2. Per-panel generation with 1-3 separate character references, page composed in code.
3. FLUX.2 klein 9B (distilled, 4 steps) per panel with numbered references; then dev with 4-6 references for crowded panels.
4. Add `HIP_FORCE_DEV_KERNARG=1`, `PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True`, and try `--use-flash-attention`.
5. Style LoRA on klein Base (musubi-tuner) from un-lettered single panels; character LoRAs only for the cast members that drift.
6. Evaluate Qwen-Image-2.1 Turbo (7B, 8 steps, 10+ refs) if the research licence is acceptable for the project.

## Sources
- Qwen-Image-Edit-2511 model card: https://huggingface.co/Qwen/Qwen-Image-Edit-2511
- ComfyUI 2511 tutorial: https://docs.comfy.org/tutorials/image/qwen/qwen-image-edit-2511
- ComfyUI Qwen nodes source: https://github.com/comfyanonymous/ComfyUI/blob/master/comfy_extras/nodes_qwen.py
- TextEncodeQwenImageEditPlus docs: https://docs.comfy.org/built-in-nodes/TextEncodeQwenImageEditPlus
- lrzjason QwenEditUtils: https://github.com/lrzjason/Comfyui-QwenEditUtils
- HF forum, 3-ref artifacts at true CFG (May 2026): https://discuss.huggingface.co/t/multi-image-edit-3-refs-artifacts-at-true-cfg-fine-on-lightning-reference-content-dependent/175726
- Lightning LoRA card + discussions: https://huggingface.co/lightx2v/Qwen-Image-Edit-2511-Lightning , /discussions/1 , /discussions/7 , /discussions/11
- Third-party Qwen edit graph notes: https://unpkg.com/comfyui-mcp@0.52.205/plugin/skills/qwen-image-edit/SKILL.md
- Qwen-Image-2.1 README: https://github.com/QwenLM/Qwen-Image-2.1
- FLUX.2 repo (model/licence table): https://github.com/black-forest-labs/flux2
- FLUX.2 dev in ComfyUI: https://docs.comfy.org/tutorials/flux/flux-2-dev ; blog https://blog.comfy.org/p/flux2-state-of-the-art-visual-intelligence
- FLUX.2 klein in ComfyUI: https://docs.comfy.org/tutorials/flux/flux-2-klein ; Flux2Scheduler https://docs.comfy.org/built-in-nodes/Flux2Scheduler
- FLUX.2 workflow JSON: https://huggingface.co/datasets/stablediffusiontutorials/Flux2-Dev-Workflows/blob/main/Flux2_Dev_Fp8_workflow.json
- BFL prompting guides: https://docs.bfl.ai/guides/prompting_guide_flux2 , https://docs.bfl.ai/guides/prompting_guide_flux2_klein
- FLUX non-commercial licence: https://bfl.ai/legal/non-commercial-license-terms ; https://huggingface.co/black-forest-labs/FLUX.2-dev
- musubi-tuner Qwen docs: https://github.com/kohya-ss/musubi-tuner/blob/main/docs/qwen_image.md ; FLUX.2: https://github.com/kohya-ss/musubi-tuner/blob/main/docs/flux_2.md
- bitgamma Strix Halo training guides: https://bitgamma.github.io/ai-blog/blog/musubi-tuner , https://bitgamma.github.io/ai-blog/blog/z-image , https://bitgamma.github.io/ai-blog/blog/sd-scripts/
- SimpleTuner: https://github.com/bghira/SimpleTuner ; ai-toolkit: https://github.com/ostris/ai-toolkit (ROCm PR https://github.com/ostris/ai-toolkit/pull/559)
- Comic dataset tips: https://civitai.com/articles/7001
- kyuz0 Strix Halo toolbox: https://github.com/kyuz0/amd-strix-halo-comfyui-toolboxes ; benchmarks https://kyuz0.github.io/amd-strix-halo-comfyui-toolboxes/
- AMD attention backends blog (2026-07-20): https://rocm.blogs.amd.com/software-tools-optimization/comfyui-fa-backends/README.html
- AMD ComfyUI on Ryzen AI Max+ (2026-07-14): https://rocm.blogs.amd.com/artificial-intelligence/comfyui-windows/README.html
- TheRock LTX-2 on gfx1151: https://github.com/ROCm/TheRock/discussions/2845
- ComfyUI fp8 on AMD: https://github.com/Comfy-Org/ComfyUI/issues/11519 ; issue roundup https://localaimaster.com/blog/comfyui-amd-rocm-image-generation
- LTX-2.5 in ComfyUI: https://blog.comfy.org/p/ltx-25-day-0-support-in-comfyui
- Nov 2026 model roundup: https://www.kombitz.com/2026/11/14/ai-image-video-model-news-roundup-november-14-2026/
