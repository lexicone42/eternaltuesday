# Eternal Tuesday

The table and its campaigns. First up: **The Afterdark**
(`ondergang.eternaltuesday.com`) — an 1,100-page campaign codex, forged in Rust
end to end.

## Layout

```
content/           The campaign: characters, locations, factions, spells,
                   glossary, monsters, magic-items (typed markdown; strict
                   serde schemas validate every file at build time)
public/            Audio (character themes, the anthem), portraits, favicon
crates/
  site-gen         The static site generator (serde + maud + pulldown-cmark).
                   1,099 pages in ~400ms. `cargo run --bin site-gen`
  sheet            The interactive character sheet (Leptos -> WASM), live at
                   /sheet/ — rules as a property-tested pure state machine
  deploy           Infrastructure as typed Rust: synthesizes the CloudFormation
                   stack, deploys it, ETag-syncs content, invalidates the edge.
                   One binary replaces CDK + AWS CLI + jq.
  ddb-import       D&D Beyond character -> markdown stub (`cargo run -p ddb-import <url>`)
  srd-import       SRD reference content -> markdown (bestiary, magic items)
apps/
  afterdark-infra  The one deliberate CDK remnant: the GitHub OIDC deploy-role
                   stack (rare manual deploys only)
.github/workflows/
  deploy-afterdark.yml  PROD:    test-gated, pure-Rust pipeline (push to main)
  deploy-rusty.yml      STAGING: rusty.eternaltuesday.com (manual dispatch)
```

## Develop

```bash
cargo test                      # property tests + content-integrity deploy gates
cargo run --bin site-gen        # build the site -> dist-rusty/
(cd crates/sheet && trunk serve)  # iterate on the interactive sheet
```

## Deploy

Pushes to `main` touching `content/`, `public/`, or `crates/` run the prod
pipeline: `cargo test` (a typo'd spell name or dead cross-reference **blocks
the deploy**) → `site-gen` → `trunk` → the `deploy` binary. Staging deploys on
demand: `gh workflow run deploy-rusty.yml`.

## Content pipeline

- Character sheets import from D&D Beyond (`cargo run -p ddb-import <url> --write`)
  when the owner sets the sheet to Public.
- SRD reference (334 monsters, 262 magic items, 303 spells, 171 rules terms) is
  committed markdown with honest provenance labels; `srd-import` re-sources it.
- SRD content is used under
  [CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/) — attribution on the
  reference page.

## History

Born as an Astro teaser (2026-07-07), rewritten in Rust and cut over to prod
two days later. The Astro app served honorably and was retired 2026-07-09;
`git log` remembers. The flumph is not in the SRD and remains at large.
