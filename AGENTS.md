# Working in this repository

Instructions for AI coding agents (Claude Code, Codex, Cursor and friends)
and a fair summary for the humans driving them. Read this before changing
anything. The rules in the first section are not style preferences: each one
protects the game or the people who play it.

This is **Eternal Tuesday**: a D&D table's campaign site
(`ondergang.eternaltuesday.com`, "The Afterdark"), its Discord bot (the
flumph), and the tools that draw its comic books. All Rust. The people who
play in the campaign are the people who work here, so **everything in this
repo is read by players.**

## The rules that do not bend

1. **Never name what lies beyond the Mists.** The campaign is a published
   adventure. Its setting, its lord, its card deck and its title are never
   written anywhere in this repo: not in content, code, comments, commit
   messages, branch names, test data or docs. If you recognise the adventure,
   keep it to yourself and do not use what you know to "improve" content.
   Tests enforce this by hash (`crates/site-gen/tests/content_integrity.rs`);
   if one fails, remove the word, never the test.
2. **No spoilers of any kind.** Write only what the table has seen happen.
   Do not add lore, stat blocks, plot or maps for things the party has not
   met. The bot's content pack carries **no monsters and no magic items**
   (test: `content_pack_is_player_safe` in `crates/flumph`). The named
   enemies the party has met are in it as a name and a look, so the painter
   can draw them, and nothing more. Do not widen it.
3. **The DM's words are the DM's.** Session recaps and their captions are
   kept verbatim. Fix a typo only if the DM asks. A player's words about
   their own character (backstory, farewells) are theirs in the same way.
4. **A character's secrets belong to their player.** Everyone at the table
   reads this repo. Private plans, hidden motives and anything a player and
   the DM are keeping from the party do not go in it, in any form: no
   content, no comments, no test data, no hints "for later". If someone
   tells you one, keep it out of every file and every commit message. Do
   not go looking for another player's secrets, and do not guess at them.
5. **Be kind in anything a player will read.** Sheet audits, tips and bot
   replies never score, rank or shame anyone. Advice about one person's sheet
   is private to them unless they choose to share it.
6. **Credentials never touch the repo, a command line, a log or a chat.**
   You do not need any secret to build, test or preview. If a task seems to
   need an API key, a Discord token or AWS access, stop and ask the repo
   owner. Never ask anyone to paste a credential into a conversation.
7. **Do not push to `main`.** `main` deploys to the live site and bot.
   Work on a branch and open a pull request (see "How to contribute").
8. **Do not log people.** The bot records which command ran, never who ran
   it or what a private reply said. Public files carry no Discord identities.
9. **Things that are banned on purpose:** counters for torches, oil or lamp
   fuel; renaming the character slug `rhylfryn`; deleting anything under the
   `conjured/`, `_lambda/` or `comics/*/print/` storage prefixes.

When a rule and a request conflict, say so and ask. Do not quietly pick one.

## Map

```
content/            The campaign, as typed markdown. Strict schemas: a typo'd
                    spell name or dead cross-reference fails the build.
  characters/ sessions/ locations/ factions/ enemies/ items/
  spells/ glossary/ monsters/ magic-items/     (SRD reference, CC-BY-4.0)
  comics/           Comic scripts (YAML) and character model sheets
  _templates/       Starting points for new entries
public/             Portraits, audio, drawn comic pages
crates/
  site-gen          Static site generator (maud). content/ -> dist-rusty/
  flumph            The Discord bot: one Lambda behind an interactions endpoint
  academy           Audits a D&D Beyond sheet against the 2024 rules tables
  comic             Comic script -> prompts -> lettered pages, PDFs, film
  sheet, sheet-model   Interactive character sheet (Leptos/WASM) and its rules
  api, token-handler   The live table's backend and sign-in
  darkness*, ambience  The darkness clock and soundscape
  ddb-import, srd-import, transcript, doctor   Importers and tools
  deploy            Infrastructure and deploys, as a typed Rust CLI
docs/               Design notes and runbooks
scripts/            Owner-only helpers (shipping the bot, uploads)
```

## Commands

Everything below runs with a stock Rust toolchain and no credentials.

```bash
cargo test --workspace                              # all tests; must pass before a PR
cargo test -p site-gen --test content_integrity     # the fast content gate
cargo run --release -p site-gen -- --out dist-rusty # build the site (about a second)
python3 -m http.server -d dist-rusty 8000           # preview at http://localhost:8000
cargo test -p flumph                                # the bot's tests, no Discord needed
cargo run -p comic -- check content/comics/session-ii.yaml          # validate a comic script
cargo run -p comic -- draw content/comics/session-ii.yaml --out /tmp/x --dry-run   # print prompts; spends nothing
```

Drawing comic pages for real, deploying, registering bot commands and
anything under `scripts/` need the owner's credentials. Leave them alone.

## How to work here

- **Small, finished changes.** One idea per pull request, with tests green.
- **Match what is there.** Rust 2024, few dependencies, hand-rolled over a
  new crate when it is twenty lines. Look at a neighbouring file first.
- **New content goes through the schemas.** Copy from `content/_templates/`,
  keep frontmatter fields exactly as the neighbours spell them, and run the
  content gate. Cross-references must resolve.
- **Player text is plain and warm.** Sentence case, no jargon, no jokes at a
  character's expense unless their player wrote it.
- **JavaScript is plain and small.** No frameworks, no build step; run
  `node --check` on any file you touch under `crates/site-gen/assets/`.
- **Python, if you need a script:** run it with `uv run`.
- **Say what you verified.** In the PR, state what you ran and what you
  could not test.

## How to contribute

1. Branch from `main`: `git switch -c your-name/short-description`.
2. Make the change. Run `cargo test --workspace`.
3. Push the branch and open a pull request. A check runs the tests and
   builds the site.
4. The owner reviews and merges. Merging to `main` deploys.

Ideas sized for an afternoon are in `CONTRIBUTING.md`.
