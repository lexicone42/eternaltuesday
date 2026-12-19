# Contributing

Welcome to the table's workshop. You play here, so you already know the
most important thing about this project: it exists to make Tuesdays better.

> **Here for the hackathon?** [docs/hackathon.md](docs/hackathon.md) is the day in order.

## Before you start

- Read [AGENTS.md](AGENTS.md). It is short, and the first section matters.
  If you work with an AI assistant, it will read the same file.
- You need [Rust](https://rustup.rs), git, and a GitHub account that Bryan
  has added to the repo. The [GitHub CLI](https://cli.github.com) makes
  signing in painless (`gh auth login`). Nothing else: no keys, no cloud
  access.
- Optional: if an AI assistant runs commands for you, [docs/boxes.md](docs/boxes.md)
  sets it up in a box that can reach GitHub, Claude and nothing else.

```bash
gh repo clone lexicone42/eternaltuesday      # the GitHub CLI; or:
# git clone https://github.com/lexicone42/eternaltuesday.git
cd eternaltuesday
cargo test --workspace
cargo run --release -p site-gen -- --out dist-rusty
python3 -m http.server -d dist-rusty 8000    # then open http://localhost:8000
```

The first build compiles everything and takes around ten minutes. After
that the site rebuilds in about a second.

New pages start from a template: copy one from `content/_templates/` into
the matching folder, fill it in, and run
`cargo test -p site-gen --test content_integrity`. It tells you exactly
which field or cross-reference it does not like.

## Making a change

1. `git switch -c your-name/what-you-are-doing`
2. Change things. Rebuild and look at the result in your browser.
3. `cargo test --workspace`
4. Commit, push the branch, open a pull request.
5. A check runs the tests and builds the site. It has to pass before a
   merge; the first run on a branch can take ten minutes.
6. Bryan merges. The site and the bot update a few minutes later.

Please do not push to `main` directly. It is the live site.

## Ideas for an afternoon

**Your own character**
- Start with [docs/how-we-write.md](docs/how-we-write.md): how the pages, the
  pictures and the comics so far were written, with the real examples.
- Write or polish your character's page in `content/characters/`.
- Add a theme song or a secret to your page (see how others use `egg:`).
- Describe a new outfit and add it to the wardrobe gallery.

**The chronicle**
- Add a location, a faction or someone the party met, from
  `content/_templates/`. Only what the table has seen.
- Write a comic script for a session in `content/comics/` and run
  `comic check` on it. Bryan can draw it.

**The flumph (Discord bot)**
- A new slash command in `crates/flumph`. Ideas: `/roll` with a character's
  real modifiers, `/recap` of the last session, `/who` for an NPC.
- Teach the Academy something new about your class in `crates/academy`.

**The site**
- A new page or a better one in `crates/site-gen/src/templates.rs`.
- A small game or toy in the spirit of the snail race at `/grand-slime`.
- Accessibility and phone-layout fixes are always welcome.

**Tools**
- Importers, checks and helpers. `crates/doctor` and `crates/transcript`
  are good places to read first.

## Things only Bryan can do

Deploying, drawing comic pages with the paid image model, registering bot
commands with Discord, and anything touching AWS. If your change needs one
of those, say so in the pull request and he will take it from there.

## House style

- Kind, plain words in anything a player reads.
- Small pull requests that do one thing.
- If you are unsure whether something is a spoiler, it is. Ask the DM, not
  the internet.
