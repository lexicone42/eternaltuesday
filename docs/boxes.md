# Working in a box

Optional, and worth ten minutes if you let an AI assistant run commands for
you. A box is a small Linux machine on your own computer that holds a copy
of this project. The assistant works inside it, so it can build, test and
make a mess without touching the rest of your computer, and it can reach
only three places: GitHub, Claude and the Rust package index.

The tool is `min`, from [minimal.dev](https://minimal.dev/docs). The setup
for this project is [`minimal.toml`](../minimal.toml) at the top of the
repo. Everything on this page was tried with `min` 0.8.0.

You do not need a box to contribute. Rust and git on your own machine work
exactly as [CONTRIBUTING.md](../CONTRIBUTING.md) says.

## What you need

- A Mac with Apple Silicon (M1 or later), or Linux where `/dev/kvm` opens
  for your user. Intel Macs and Windows do not run it.
- Your GitHub account, added to this repo.
- For the assistant: a Claude subscription, and Claude Code installed on
  your own machine once, to make a token.

## Set up, once

```bash
curl --proto "=https" --tlsv1.2 -fsSL https://go.minimal.dev/preview/docs | sh
min auth login                        # sign in to GitHub in your browser
claude setup-token                    # prints a Claude token
min secret set claude-code-oauth-token   # asks for that token; it is not shown
```

`min auth login` prints a link to install the Minimal GitHub App. Choose
your own account, then pick this repository. If the repository is not
offered, ask Bryan: the app has to be allowed on the account that owns it.

Type the token only into the `min secret set` question. Not into a chat,
not into a file, not on a command line (rule 6 in [AGENTS.md](../AGENTS.md)).

## Every time

```bash
cd eternaltuesday
min                # starts a box and puts you in it
claude             # inside the box
```

The first start asks whether this project may use your GitHub sign-in and
your Claude token. Choose "Yes, for every box in eternaltuesday". The first
answer on the list is No, so do not just press Enter.

Inside, the project is at `/workbench`. The toolchain is the one the
pull request check uses (Rust 1.100.1), with `git`, `gh`, `rg`, `jq` and
`uv`. Work as usual: make a branch, change things, run the tests, commit,
`git push -u origin your-branch`, `gh pr create`.

Leave with `exit`, or press `ctrl-]` then `d` to step out and leave the
assistant working. `min` puts you back in. `min ls` lists your boxes and
`min box rm NAME` removes one.

Without a Claude token, `min session start shell` gives the same terminal
with no assistant in it.

## Things that will surprise you

- **The box holds a copy.** Edits in the box do not appear in the folder on
  your computer, and the other way round. Push from the box and pull on
  your machine, or skip GitHub with `git pull min://BOXNAME`.
- **A box is a snapshot of the folder when it started,** whatever branch
  you were on. Uncommitted files come along too. Start a new box after you
  pull.
- **Everything in the folder is copied,** ignored files included, except
  `target` and `node_modules`. If you keep a private file in the project
  folder, move it out first.
- **The first build in a box compiles everything,** as it does anywhere.
  The build cache is kept between boxes, so the second box is quick.
- **A box that cannot reach a site is working as intended.** The list is in
  `minimal.toml`. If a real task needs another host, say so in your pull
  request instead of opening the list on your own.

## The checks, each in a fresh box

```bash
min task run gate --name gate     # the fast content gate, about a minute
min task run test --name test     # every test, as the pull request check runs them
min task run site --name site     # build the site
```

A task box stays afterwards so you can read its output: `min task logs gate`,
then `min box rm gate`.

## Where the secrets are

Your GitHub sign-in and your Claude token are in your computer's keychain.
The box holds stand-ins. A proxy outside the box (the Box Egress Proxy)
swaps in the real value on the way out, and only for requests to GitHub or
Claude. So nothing the assistant runs can read either one, and neither can
be sent anywhere else. `min box audit NAME` lists every request a box made
and every one that was refused.

No box here has a Discord, AWS or picture-drawing credential, and none
should get one. Drawing comic pages for real, deploying and shipping the
bot stay with Bryan, as before.

## Your own tools

`minimal.toml` is shared; a loadout is yours. It adds your editor and your
name to every box you start. Save this as
`~/.config/minimal/loadouts/afterdark/loadout.toml` with your own details:

```toml
description = "My tools for the Afterdark workshop"

packages = ["bat", "fd", "tree", "vim"]

[env_vars]
EDITOR = "vim"
# Who the commits made in the box are by. Use the name and address GitHub
# knows you by (the noreply address on your GitHub email settings is fine).
GIT_AUTHOR_NAME = "Your Name"
GIT_AUTHOR_EMAIL = "you@users.noreply.github.com"
GIT_COMMITTER_NAME = "Your Name"
GIT_COMMITTER_EMAIL = "you@users.noreply.github.com"
# Two build jobs at a time keeps a laptop usable.
CARGO_BUILD_JOBS = "2"
```

Then tell `min` to use it, in `~/.config/minimal/config.toml`:

```toml
[loadouts]
default_loadouts = ["default", "afterdark"]
```

`min loadout list` shows what will be applied. Do not put a token, a key or
your `~/.ssh` folder in a loadout: everything in one is readable inside the
box.
