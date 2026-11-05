# CI v2 — faster, cheaper deploys for the Afterdark

Repo: `lexicone42/eternaltuesday` (private — Actions minutes are billed). Workflow: `.github/workflows/deploy-afterdark.yml`, single serial job on `ubuntu-latest`, runs on every push to `main`.

This document is written to be applied cold. Every change lists exact edits; anything requiring a one-time verification is flagged **VERIFY**.

---

## 1. Measured baseline (last two weeks, `gh run view` job timings)

### Run-time bands

| Class | Duration | Evidence |
|---|---|---|
| Warm-cache run | **8m16s – 9m54s** (9 of 10 completed runs) | 30653953455=8m34s, 30652746674=8m38s, 30652438429=8m28s, 30651451666=9m53s, 30651235342=8m53s, 30650046436=8m16s, 29626206166=8m22s, 29626115729=9m54s, 29625861711=8m17s |
| Cold-cache run | **33m04s** (run 30648532627) | 13-day push gap (Jul 18 → Jul 31) > GitHub's 7-day cache retention; its Cargo cache step logged `No cache found.` |

### Per-step, warm vs cold

| Step | Warm | Cold |
|---|---|---|
| Checkout | 4s – 73s (noisy) | 61s |
| Cargo cache restore | 51–58s (1645 MB blob) | 2s (miss) |
| Test (`cargo test`, full workspace, debug) | 54s | **8m42s** |
| Build site (site-gen + deploy, release, fat LTO) | 2m37s – 3m00s | **10m01s** |
| Build Lambdas (incl. `pip3 install cargo-lambda` every run) | 3m16s – 3m20s | **9m52s** |
| Deploy binary (stack + ETag sync + invalidate) | ~35s | ~35s |

Cold penalty ≈ **25 extra minutes**, concentrated in three steps.

### Queue vs run (Jul 31 burst: 7 pushes, 16:47–18:16)

- Queue waits were **self-inflicted** by `concurrency: {group: deploy-afterdark, cancel-in-progress: false}`, not runner scarcity: run 30650046436 started **4s** after the prior run finished; runs with no in-flight predecessor started in 3–4s. Measured waits: 4s, 6m55s, 3m00s, 7m56s, 1m10s, **10m57s**, 4s (~30 cumulative minutes), mostly behind the single 33-minute cold run.
- Total billed: **~86 minutes**, ~33 of which were the one cold run.

### Superseded runs cost $0 today

Both cancelled runs this week (30649959150, 30649577026) died **while still pending with zero jobs** (`"jobs":[]`) — zero billed minutes. This is why `cancel-in-progress: true` is a cost *increase*, not a saving (see Rejected).

---

## 2. DO NOW (land this week, in this order)

### 2.1 Cache keepalive cron + explicit rust-cache config

GitHub cache eviction is **last-access-based**; a restore-only cron resets the 7-day clock permanently. This kills the 25-min cold-run class for ~3 billed min/week.

**Timing note:** adding `shared-key` changes the cache key → exactly **one deliberate cold run** (~33 min). Land immediately after a warm push and eat it on purpose.

**New file** `.github/workflows/cache-keepalive.yml`:

```yaml
name: Cache Keepalive
on:
  schedule:
    - cron: '0 6 * * 1,4'   # Mon + Thu: two touches/week, margin inside the 7-day window
  workflow_dispatch:

jobs:
  keepalive:
    runs-on: ubuntu-latest
    if: github.repository == 'lexicone42/eternaltuesday'
    steps:
      - uses: actions/checkout@v7
      - run: rustup toolchain install stable --profile minimal && rustup default stable
      - uses: Swatinem/rust-cache@v2
        with:
          shared-key: afterdark
          save-if: 'false'    # read-only: the restore itself resets eviction; only the deploy job ever writes
```

**Edit** `deploy-afterdark.yml` — replace the bare cache step (lines 50–51):

```yaml
      # OLD
      - name: Cargo cache
        uses: Swatinem/rust-cache@v2

      # NEW
      - name: Cargo cache
        uses: Swatinem/rust-cache@v2
        with:
          shared-key: afterdark
          cache-on-failure: true          # a failed deploy step no longer discards the whole compile
          cache-workspace-crates: true    # TRY-AND-VERIFY, see below
```

**VERIFY** on `cache-workspace-crates`: fresh-checkout mtimes are newer than cached fingerprints, so cargo may rebuild workspace crates anyway. After one warm run, confirm the build logs actually skip workspace-crate recompiles before crediting it — and **drop it immediately if site-gen output ever looks stale**.

Caveat: GitHub disables scheduled workflows after 60 days of repo inactivity — a multi-month hiatus still gets one cold run (acceptable).

**Saves:** ~25 min per former eviction event; removes the head-of-line-blocking outlier class entirely.

### 2.2 Tool-install hygiene

Three per-run downloads no cache covers. All failure modes are loud (build errors), not silent.

**Edit 1** — fold the wasm target into the toolchain step (line 46–47), and delete `rustup target add wasm32-unknown-unknown` from the trunk step (line 65):

```yaml
      - name: Rust toolchain
        run: |
          rustup toolchain install stable --profile minimal
          rustup default stable
          rustup target add wasm32-unknown-unknown
```

**Edit 2** — cache trunk's tool dir (wasm-bindgen/wasm-opt live in `~/.cache/trunk`, outside both rust-cache paths). Insert after the Cargo cache step:

```yaml
      - name: Trunk tool cache (wasm-bindgen / wasm-opt)
        uses: actions/cache@v4
        with:
          path: ~/.cache/trunk
          key: trunk-tools-${{ runner.os }}-v0.21.14   # bump key with TRUNK_VERSION
```

**Edit 3** — replace `pip3 install cargo-lambda==1.9.1` (line 82) with the prebuilt binary. **Critical pairing:** the pip wheel bundles a zig toolchain for the arm64 cross-compile; the bare musl binary does **not** — you MUST add zig alongside it:

```yaml
      - name: Zig (required by cargo-lambda binary for arm64 cross-compile)
        uses: mlugg/setup-zig@v2

      - name: Build Lambdas (cargo-lambda)
        run: |
          CL_VERSION=v1.9.1
          curl -fsSL "https://github.com/cargo-lambda/cargo-lambda/releases/download/${CL_VERSION}/cargo-lambda-${CL_VERSION}.x86_64-unknown-linux-musl.tar.gz" \
            | tar -xz -C /usr/local/bin cargo-lambda
          cargo lambda build --release --arm64 -p l42-token-handler -p api
          (cd target/lambda/l42-token-handler && zip -q bootstrap.zip bootstrap)
          (cd target/lambda/api && zip -q bootstrap.zip bootstrap)
```

**VERIFY** the exact asset name on the cargo-lambda v1.9.1 GitHub release before landing (naming has changed across releases). If it differs or the musl binary misbehaves, use `zerj9/setup-cargo-lambda` instead — it handles binary + zig together.

**Saves:** ~30–60s per run; removes three network-flake points from the critical path.

### 2.3 Scoped test gate + kill debuginfo

Two-tier gate: scoped content-integrity tests always; full workspace too. (The full tier becomes conditional on `crates/**` changes only after change 3.2's scope detection exists — until then run both unconditionally; the win comes from `debug = 0` and a smaller cache. **Do not** drop the full tier now: the flumph NO-monsters test lives in `crates/flumph` and must keep gating flumph-touching pushes.)

**Edit** `deploy-afterdark.yml` — replace the test step (lines 53–56):

```yaml
      # Deploy gate: property tests + content-integrity tests. A typo'd spell
      # name, dead relationship link, or missing egg audio BLOCKS the deploy.
      - name: Test (content integrity + properties)
        run: cargo test -p site-gen -p sheet-model -p darkness-model

      - name: Test (full workspace)
        run: cargo test --workspace
```

**Edit** root `Cargo.toml` — append:

```toml
[profile.dev]
debug = 0   # no debuginfo in CI test builds: faster compiles, much smaller cache blob
```

Trade-off: test-failure backtraces lose line info (names survive) — acceptable for a deploy gate.

**Saves:** modest warm (test is 54s), large cold (8m42s → ~3–4 min), and shrinks the 1.65 GB cache, cutting the ~55s restore/save every run.

---

## 3. SECOND WAVE

### 3.1 Thin LTO for native targets; keep fat + `-Oz` for wasm only

Fat-LTO link work is uncacheable by design and paid 7× per run (site-gen, deploy, sheet.wasm, darkness.wasm, ambience.wasm, token-handler, api). Thin LTO gives ~95% of the runtime benefit at ~half the link cost (cargo-lambda's own guidance uses thin); runtime perf is irrelevant for site-gen/deploy which run once per job.

**Edit** root `Cargo.toml` — replace the release profile:

```toml
# Keep the dependency graph small and auditable — that's the point.
[profile.release]
lto = "thin"
strip = true

# Max size-optimization reserved for the shipped WASM bundles
[profile.wasm-release]
inherits = "release"
lto = true
opt-level = "z"
```

**VERIFY** before wiring the wasm profile: trunk v0.21.14 must support a custom cargo profile (`trunk build --help`, look for `--cargo-profile` / Trunk.toml `cargo_profile`) — otherwise the config silently no-ops. If unsupported: thin-LTO the wasm too and let the existing `wasm-opt -Oz` pass recover the size.

**Honest claim:** the 1–2 min/run saving is an **estimate** — no step timing isolates link time. Land it, then measure one before/after run AND sheet/darkness/ambience `.wasm` sizes.

### 3.2 Content-only fast path (in-job, no job split)

Most pushes are content-only; they currently pay ~6 min of compilation producing byte-identical outputs. Safety premises **verified in source**: (a) `crates/deploy/src/main.rs` guards `--auth-lambda-zip`/`--api-lambda-zip` with `is_some()` — omitting them skips lambda updates entirely; (b) site-gen's `include_str!` usage is confined to `crates/site-gen/assets/**` — nothing under `content/**`/`public/**` is compiled in, and no crate has a build.rs; (c) the deploy binary updates lambda code *before* stack/sync/invalidate, so ordering is intrinsic.

Land **last** — it's the only change with real moving parts.

**Edits** to `deploy-afterdark.yml` (after checkout, before the cache steps):

```yaml
      - name: Detect change scope
        id: scope
        run: |
          BEFORE='${{ github.event.before }}'
          if [ -z "$BEFORE" ] || [ "$BEFORE" = "0000000000000000000000000000000000000000" ] \
             || ! git fetch --depth=1 origin "$BEFORE" 2>/dev/null; then
            echo rust=true >> "$GITHUB_OUTPUT"   # dispatch / force-push: full build
          elif git diff --quiet "$BEFORE" HEAD -- crates Cargo.toml Cargo.lock .github/workflows/deploy-afterdark.yml; then
            echo rust=false >> "$GITHUB_OUTPUT"
          else
            echo rust=true >> "$GITHUB_OUTPUT"
          fi

      - name: Rustc version (cache-key input)
        id: rustc
        run: echo "version=$(rustc --version | tr ' ' '-')" >> "$GITHUB_OUTPUT"

      - name: Built-artifact cache
        id: bins
        uses: actions/cache@v4
        with:
          path: built
          # EXACT-MATCH ONLY — no restore-keys, ever. Key covers rustc version,
          # the workflow file, and every compile input.
          key: built-${{ runner.os }}-${{ steps.rustc.outputs.version }}-${{ hashFiles('Cargo.lock', 'Cargo.toml', 'crates/**', '.github/workflows/deploy-afterdark.yml') }}
```

Gate every heavy step (Build site's cargo portion, the trunk step, Zig, Build Lambdas) with:

```yaml
        if: steps.scope.outputs.rust == 'true' || steps.bins.outputs.cache-hit != 'true'
```

Each heavy step copies outputs into `built/` — **`built/ambience-dist` is mandatory** (ambience is already trunk-built in CI; omit it and the fast path ships a broken `/ambience/`):

```yaml
          # end of Build site step:
          mkdir -p built && cp target/release/site-gen target/release/deploy built/
          # end of trunk step:
          cp -R crates/sheet/dist built/sheet-dist
          cp -R crates/darkness/dist built/darkness-dist
          cp -R crates/ambience/dist built/ambience-dist
          # end of Build Lambdas step:
          cp target/lambda/l42-token-handler/bootstrap.zip built/l42-token-handler.zip
          cp target/lambda/api/bootstrap.zip built/api.zip
```

Assembly and deploy always run from `built/`:

```yaml
      - name: Generate site
        run: |
          ./built/site-gen --out dist-rusty
          mkdir -p dist-rusty/sheet dist-rusty/darkness dist-rusty/ambience
          cp -R built/sheet-dist/. dist-rusty/sheet/
          cp -R built/darkness-dist/. dist-rusty/darkness/
          cp -R built/ambience-dist/. dist-rusty/ambience/

      - name: Deploy (stack + auth + sync + invalidate, one binary)
        run: |
          ARGS=( --stack AfterdarkSiteStack
                 --domain "${DOMAIN_NAME}"
                 --hosted-zone "${HOSTED_ZONE_DOMAIN}"
                 --dist dist-rusty
                 --auth-stack AfterdarkAuthStack
                 --api-stack AfterdarkApiStack
                 --replace-foreign )
          if [ "${{ steps.scope.outputs.rust }}" = "true" ] || [ "${{ steps.bins.outputs.cache-hit }}" != "true" ]; then
            ARGS+=( --auth-lambda-zip built/l42-token-handler.zip
                    --api-lambda-zip built/api.zip )
          fi
          ./built/deploy deploy "${ARGS[@]}"
```

Also make the full-workspace test tier conditional now that scope detection exists:

```yaml
      - name: Test (full workspace)
        if: steps.scope.outputs.rust == 'true'
        run: cargo test --workspace
```

Keep the rust-cache step on the fast path — the scoped test gate still compiles site-gen/sheet-model/darkness-model.

**Mandatory before trusting it:**
1. **Forced-miss test:** touch a file under `crates/`, push, confirm a full rebuild runs.
2. **One-time check** of the `production` environment for wait timers / required reviewers (the unexplained-queueing suspect): `gh api repos/lexicone42/eternaltuesday/environments/production`

**Saves:** ~5–6 min per content push. Realistic floor is **~3–4 min** (scoped test still compiles site-gen and needs the rust-cache restore), not 2.5.

---

## 4. LATER (blocked on owner decision or measurement — do not land unprompted)

- **Flumph in CI:** honestly minutes-negative (~30–60s/crate push); needs a deploy-binary addition (no `--flumph-zip` arg exists today). Memory says manual flumph deploys are *intentional* during the current spike — requires an explicit owner decision first.
- **Checkout variance (4s–73s):** cause unmeasured. `filter: blob:none` is **actively dangerous** here — deploy syncs working-tree media, so lazy blob fetches move cost rather than removing it. Run `git count-objects -vH` locally first; working tree is only ~65M, so history bloat or network is the likelier culprit.

---

## 5. REJECTED (with reasons)

| Idea | Why rejected |
|---|---|
| **Split into cancellable build job + guarded deploy job** | Cancellation saves $0 — superseded runs already die pending with zero jobs, unbilled. `cancel-in-progress: true` would *bill* discarded partial builds. The job split adds per-run artifact upload/download of `dist-rusty` (**`public/` is 61M** — measured) plus billed artifact storage on a private repo, and its latency benefit shrinks to ~3 min max once the fast path lands. Revisit only if burst wall-clock still hurts after §3.2 — and if revived, re-run cached site-gen in the deploy job instead of shipping dist as an artifact. |
| **Flipping `cancel-in-progress` to `true`** | Same evidence: it converts free pending-cancellations into billed partial runs. Keep lines 23–25 exactly as they are; keep the batch-push habit. |
| **Test scoping that drops crates from the gate entirely** | As originally proposed it removed the flumph NO-monsters test from ALL pushes, including flumph-touching ones. The two-tier version in §2.3 keeps it (flumph's content.json lives inside `crates/flumph`, so any change triggers the full tier). |
| **cargo-nextest** | Warm test step is 54s; nextest speeds test *execution*, not the compile that dominates here. |
| **sccache (GHA backend)** | Measured 16.8% *slower* cold, only 11.5% faster warm (Depot benchmark). rust-cache is the right default for this shape. |
| **mold / linker tuning** | Measured 0.7% slower than baseline in Zed's CI; Rust ≥1.90 stable already defaults to lld on x86_64-linux — this is done for free. |
| **Larger runners** | Free minutes don't apply to them; sub-linear speedup vs. price multiple on a paid-minutes repo. |

---

## 6. Expected end state (honest numbers)

| Scenario | Today | After CI v2 |
|---|---|---|
| Content-only push | 8m16s–9m54s (+0–11 min queue) | **~3–4 min** |
| Crate-touching push | 8m16s–9m54s | **~6–7 min** |
| Cold-cache run | 33m04s per idle-gap event | **eliminated** (~25 min saved/event; keepalive costs ~3 min/week) |
| Jul-31-style burst (7 pushes) | ~86 billed minutes | **~35–45 billed minutes** |
| Queue wait behind an in-flight run | up to 10m57s | ≤ ~3–4 min (shorter runs = shorter queues) |

One-time costs to budget: one deliberate ~33-min cold run when the `shared-key` lands (§2.1), one verification run each for the cargo-lambda binary+zig swap (§2.2) and the forced-miss test (§3.2).

---

## Appendix: verified facts worth keeping on record

- **`crates/ambience` is already in workspace members AND already trunk-built by CI** (deploy-afterdark.yml lines 75–77). Earlier analyses calling it "untracked/ignored by CI" are stale. Any artifact-caching scheme MUST include its dist or `/ambience/` ships broken.
- **Deploy binary ordering is intrinsic:** `crates/deploy/src/main.rs deploy()` updates lambda code first (steps 0/0b), then ensures stacks, then syncs content, then invalidates — server-before-clients holds as long as the binary itself is never cancelled mid-flight. Both `--auth-lambda-zip`/`--api-lambda-zip` are optional (`is_some()`-guarded), which is what makes content-only deploys safe with zero deploy-crate changes.
- **site-gen embeds only `crates/site-gen/assets/**` via `include_str!`**; `content/**` and `public/**` are pure runtime inputs; no crate has a build.rs. This is the precondition making the content fast path sound.
- **Superseded runs under `cancel-in-progress: false` die pending with zero jobs = zero billed minutes.** On paid-minutes repos, `cancel-in-progress: true` is a cost increase, not a saving.
- **GitHub cache eviction is last-ACCESS-based:** a restore-only cron with `save-if: 'false'` keeps a cache alive indefinitely at ~3 billed min/week, with no risk of cache poisoning from the cron side.
- **The pip cargo-lambda wheel bundles zig; the bare musl binary does not** — any binary-install swap must pair with a zig setup or arm64 cross-compiles fail.
---

## 7. CI v3 — landed 2026-11-05 (commit c6a9a67), measured

Owner asked for it ("why our CI so long"), which lifts §4's hold. What
landed: §3.1 (thin LTO native, `wasm-release` = fat + `-Oz` for the three
bundles via `trunk --cargo-profile`, verified supported in trunk 0.21.14),
and §3.2's fast path — but as a **job split**, not in-job. §5 rejected the
split on two grounds; both are addressed: `cancel-in-progress` stays
`false`, and nothing is uploaded as an artifact — the deploy job restores
three hash-keyed caches (binaries, Lambda zips, WASM dists) and re-runs
site-gen, which is exactly the condition §5 set for reviving it.

Mechanics: `prep` (11 s) hashes each output's sources (+ the workflow
file) and probes the cache with `lookup-only`. Every build job and
`test-full` is gated on its own miss; `test-content` always runs. Four
cargo caches (`afterdark-test|release|wasm|lambda`), one per job, so no
job ever restores another job's subset; the keepalive cron touches all
four plus the three artifact caches.

### Measured

| scenario | before (run 42109694703) | after |
|---|---|---|
| crate push, caches cold (first v3 run 42125678599) | 33 min (historic cold) | **8 m 53 s wall** (test-full 486 s, bins 475 s, lambdas 470 s, wasm 191 s, in parallel) |
| crate push, caches warm (run 42126975418) | 20 m 15 s | **4 m 10 s wall** (bins 203 s, lambdas 200 s, test-full 100 s, wasm 53 s) |
| content-only push (warm, run 42128215567) | 20 m 15 s | **2 m 00 s wall** (prep 17 s, content gate 81 s, deploy 16 s; all four builds skipped) |
| deploy job alone | — | 29 s (restores 5 s, deploy binary 7 s) |
| sheet_bg.wasm | 627 KB (183 KB br) | 331 KB (117 KB br) |

Gotcha found on the first warm run: `actions/cache` folds the **path
list** into a cache's identity. `prep` probed with one path per cache
while the builds saved two or three — same key, "Cache not found", full
rebuild. Probe, save, restore, and the keepalive must name identical
path lists (fixed in e207483).

Billing note: a crate push now bills the sum of parallel jobs plus ~1 min
of checkout/restore per job — a few minutes more than serial — in
exchange for half the wall time; content pushes bill ~3 min instead of 20.

Thin-LTO local measurement (M-series, deps warm, touch two bins): fat
223 s / 107 s, thin 37 s; `deploy` binary 12.3 MB → 19.0 MB stripped.
