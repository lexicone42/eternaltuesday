# Eternal Tuesday

A D&D table's workshop. The campaign is **The Afterdark**, and this repo is
everything around it: the campaign site, the Discord bot, the comic books,
and the tools that keep them honest. Rust end to end.

**[ondergang.eternaltuesday.com](https://ondergang.eternaltuesday.com)**

> New here? Start with [CONTRIBUTING.md](CONTRIBUTING.md). Working with an
> AI assistant? It should read [AGENTS.md](AGENTS.md) first, and so should you.

## What is in here

| | |
|---|---|
| **The site** | About 1,200 pages built from markdown in about a second: the chronicle of every session, the party, locations and factions, a spellbook and rules glossary, music, and a darkness clock. |
| **The flumph** | The table's Discord bot. Looks up spells and lore, reads live character sheets, sends letters from the Eaglesnout Academy about what your level still has to give, and dreams pictures. |
| **The comics** | Each session retold as a comic book, drawn from a script with the DM's own words as captions. Read them on the site, print them, or watch them as a film. |
| **The live table** | Character sheets that track hit points, spell slots and rests during play, with a board for the DM. |

## Quick start

You need [Rust](https://rustup.rs). No accounts, keys or cloud access.

```bash
cargo test --workspace                               # everything, including the content gates
cargo run --release -p site-gen -- --out dist-rusty  # build the site
python3 -m http.server -d dist-rusty 8000            # preview at http://localhost:8000
```

## Layout

```
content/     The campaign as typed markdown: characters, sessions, locations,
             factions, spells, glossary, comic scripts. Strict schemas check
             every file, so a typo'd spell name fails the build.
public/      Portraits, audio, and the drawn comic pages
crates/
  site-gen       The static site generator
  flumph         The Discord bot
  academy        Sheet audits against the 2024 rules tables
  comic          Comic script -> lettered pages, print PDFs, motion comics
  sheet          The interactive character sheet (Leptos -> WASM)
  sheet-model    The sheet's rules: a pure, property-tested state machine
  api            The live table's backend
  deploy         Infrastructure and deploys as one typed Rust CLI
  ddb-import     D&D Beyond character -> markdown
  ...            and a handful of smaller tools
docs/        Design notes and runbooks
```

## How changes ship

Work happens on branches and arrives by pull request. Every pull request
runs the full test suite and builds the site. Merging to `main` deploys:
the content gates run first, and a dead cross-reference or a broken schema
**blocks the deploy**.

## The house rules

Three of them, in short. [AGENTS.md](AGENTS.md) has the rest.

- **No spoilers.** The site holds only what the table has seen.
- **The DM's words stay the DM's.** Recaps are kept as written.
- **Kind to players.** Nothing here scores or shames anyone.

## Credits and licences

Reference content (monsters, magic items, spells, rules terms) is from the
D&D 5e SRD 5.1 under
[CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/), with attribution
on the reference page. The comic lettering fonts are Comic Neue and Bangers
under the SIL Open Font License.

The code (everything under `crates/` and `scripts/`) is under the
[Apache License 2.0](LICENSE). The campaign itself is not: the session
recaps, the characters and their backstories, the portraits, the comic
pages and the songs belong to the people at the table who made them, and
are here to be read, not reused. Ask before copying any of it elsewhere.

Born as an Astro teaser in July 2026 and rewritten in Rust two days later.
