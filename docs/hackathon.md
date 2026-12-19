# Hackathon day

Saturday, with the whole table. This page is the day in order. Tick things
off as you go; nothing here needs a key, a password or a cloud account.

## Before you arrive (ten minutes, the night before is ideal)

- [ ] Accept the GitHub invitation to `lexicone42/eternaltuesday`.
- [ ] Install [Rust](https://rustup.rs) and the [GitHub CLI](https://cli.github.com), then run `gh auth login`.
- [ ] Clone and build once, so the slow first compile is behind you:

```bash
gh repo clone lexicone42/eternaltuesday
cd eternaltuesday
cargo test --workspace          # about ten minutes the first time
```

- [ ] If you use an AI assistant, open it in the repo folder. It reads
      [AGENTS.md](../AGENTS.md) on its own. Read the first section yourself
      too; it is one page and it is the house rules.
- [ ] Optional, on an Apple Silicon Mac or Linux: give the assistant a box to
      work in. [boxes.md](boxes.md) is the ten-minute setup.

## First half hour

- [ ] Build the site and look at it:

```bash
cargo run --release -p site-gen -- --out dist-rusty
python3 -m http.server -d dist-rusty 8000     # http://localhost:8000
```

- [ ] Pick something. The [hackathon issues](https://github.com/lexicone42/eternaltuesday/issues?q=is%3Aopen+label%3Ahackathon)
      are sized: **small** is an hour or so, **afternoon** is the afternoon.
      Your own idea is welcome too; say it out loud first so two people
      do not build the same thing.
- [ ] Writing a page, a backstory or a comic? Read [how-we-write.md](how-we-write.md)
      first. It is a tour of what already exists.
- [ ] Comment on the issue to claim it.
- [ ] Make a branch: `git switch -c your-name/what-you-are-doing`

## While you work

- [ ] Rebuild and look often. The site rebuilds in about a second.
- [ ] Run the fast check when you touch content:
      `cargo test -p site-gen --test content_integrity`
- [ ] Stuck for more than ten minutes? Ask the room. Someone has hit it.

## Shipping it

- [ ] `cargo test --workspace` passes.
- [ ] Commit, `git push -u origin your-branch`, then `gh pr create`.
- [ ] A check runs the tests and builds the site. Green means it can merge.
- [ ] Bryan merges. A few minutes later it is live. Go look at it.

## The four rules worth saying twice

1. **No spoilers, and never name what lies beyond the Mists.** Write only
   what the table has seen. If you know the adventure, keep it to yourself.
2. **Your character's secrets stay out of the repo.** Everyone here reads it.
3. **The DM's words stay the DM's.** Recaps are kept as written.
4. **Be kind in anything a player will read.**

## Things only Bryan can do

Deploying, drawing comic pages, registering a new bot command with Discord,
and anything involving AWS. If your change needs one, write it in the pull
request under "Needs the owner" and keep going.

## If something breaks

| What you see | What to do |
|---|---|
| `cargo test` fails on a file you did not touch | Pull the latest `main` and try again; then ask. |
| The content check names a field or a slug | It is telling you exactly what it wants. Copy how a neighbouring file spells it. |
| The check on your pull request is red | Open it and read the last lines; it is the same test you can run locally. |
| A test about "the Mists" fails | A forbidden word is in the file it names. Take the word out. |
| Your computer is crawling during a build | Run `cargo test -j 2 ...` to use fewer cores, and `cargo clean` if the disk is nearly full. |
