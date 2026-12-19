# How the pages and comics here were written

For anyone starting a page, a backstory or a comic of their own. There is no
form to fill in. This is a tour of what already exists, why it reads the
way it does, and the habits that made the pictures come out right. Open the
files as you go; they are the real examples.

## Good things to open first

| To see | Open |
|---|---|
| A backstory told in full | `content/characters/ruby.md` |
| A page that says little, on purpose | `content/characters/radek.md` |
| A player's own words, kept exactly | "His farewell" in `content/characters/grozz.md` |
| A session recap and its storyboard | `content/sessions/session-iii.md` |
| A finished comic script | `content/comics/session-iii.yaml` |
| How each face is described for the painter | `content/comics/cast.yaml` |
| The drawings every picture is matched to | `content/comics/sheets/` |
| How a recap is written from a recording | [retelling.md](retelling.md) |

## A character page

A page is a file in `content/characters/`: a block of facts at the top
(between the `---` lines) and ordinary writing underneath. Three lines of
the top block do most of the work.

**`description`** is one sentence, and it is what the party page and the
bot show. The ones that work are a hook, not a summary:

> A hermit who came back down the mountain with a voice in his ear and a
> bargain already struck.

**`appearance`** is one plain sentence of what a stranger would see. It is
the line the painter reads, so it decides how your character looks in every
picture. More on writing it below.

**The writing underneath** is yours. Two pages show the two ways to do it.

Ruby's page tells the whole childhood, in small concrete things:

> Other children had siblings. Ruby had the back storage room, where broken
> things went to wait, so she built her own company. A wind-up mouse that
> patrolled the shelves. A brass songbird that sang one note, slightly flat.

Radek's page says almost nothing and ends on *More of his story will be
told as the campaign unfolds.* Both are right. A backstory page holds what
you want the table to know today. Everyone at the table reads this
repository, so anything you are saving for later stays in your head or with
the DM, and out of every file (rule 4 in [AGENTS.md](../AGENTS.md)).

What the good pages have in common:

- **Objects and habits, not adjectives.** "A journal he writes in and shows
  no one" tells you more than "secretive".
- **Short.** Five or six paragraphs. A page that is read beats one that is
  complete.
- **A picture or two with a line under each,** written like a caption in a
  photo album: *Some nights he studies it. Some nights it studies back.*
- **Your words stay your words.** Grozz's farewell is on his page exactly
  as his player wrote it, under a line that says so. Nobody edits another
  player's writing, and an assistant should not tidy yours unless you ask.

When the page is written, run the fast check. It names the exact field or
link it does not like:

```bash
cargo test -p site-gen --test content_integrity
```

## Describing someone for the painter

Every picture of a character starts from a sentence. These are in
`appearance:` on the page and `look:` in a comic's cast. One that works:

> small halfling druid, sandy-blond hair in a topknot, bushy sideburns, warm
> weathered face, serene half-smile, simple travelling robes, a wooden flute
> tucked through his belt (not in his hands unless the scene says so), a
> staff on his back

What we learned writing them:

- **Lead with what they are,** then go top to bottom: hair, face, clothes,
  what they carry.
- **Name colours and materials.** "Mustard-yellow tinkerer's coat with two
  rows of brass buttons" is drawn the same way twice. "A nice coat" is not.
- **Say what is not there.** Radek's line says "clean-shaven, no beard"
  because the painter kept giving him one. Hiram's flute stays in his belt
  because otherwise he plays it in every panel.
- **Say what is unusual in ordinary words.** Ohm is "an animal-like machine
  with no humanoid body or face", because "construct" alone came back as a
  metal man.
- **Leave mood out.** Mood belongs to the scene. The look is only what
  stays the same from picture to picture.

A sentence gets a face roughly right. A **model sheet** fixes it: one
drawing of the character from several sides, kept in
`content/comics/sheets/`, which every later picture is matched against. New
outfits get their own sheet, named for the look (`doom--full-plate.webp`).
In Discord, anyone can ask for one:

```
/wardrobe name: Doom  outfit: full plate armour, polished, with the crescent-moon shield  variant: full plate
```

Write the outfit the same way as a look: the clothes, the materials, what
is carried. The sheet turns up on the character's page.

Someone or somewhere with no sheet yet can be given a first one:

```
/sheet name: Durst Manor  notes: boarded windows, mist to the knees
```

It works for a character, a place or a named enemy the party has met, and
draws from what their page already says. The notes are optional. From then
on `/conjure` matches them to that sheet whenever they are picked or named.

## A comic script

A comic is a text file in `content/comics/`. The tool reads it, paints each
page, and sets the words itself, so the lettering is always spelled as you
wrote it. `session-iii.yaml` is the one to copy from. It has three parts.

**The header:** title, issue, a `style`, and a page size.

**The cast:** each person who appears, with their `look` and, when there
is one, a portrait or sheet. Anyone not in the cast is drawn fresh every
time and will not look like themselves twice.

**The pages.** A page is a list of panels, and each panel has up to three
kinds of words that do different jobs:

```yaml
- scene: >-
    A tall splash panel filling the top two-thirds of the page: the five
    adventurers stand small on a ledge inside a vast cavern, dwarfed by
    mushrooms the size of houses pulsing blue and violet. No sky; a ceiling
    of stalactites.
  cast: [radek, doom, gloomy, grozz, hiram]
  caption: >-
    The Underdark was not dark. Mushrooms the size of houses pulsed blue
    and violet, glowing moss ran down the walls like rivers, and every
    drip of water bloomed into rings of green light.
  say:
    - who: gloomy
      text: "I said that tooo."
```

- **`scene`** is a note to the painter. It is never printed. Say who is
  where, what they are doing, where the light comes from.
- **`caption`** is the narrator's box, printed exactly. In the session
  comics it is always a sentence from the DM's recap, word for word. In a
  backstory comic it would be a sentence from your own page.
- **`say`** is speech, printed exactly. Keep it to what was really said, or
  to a few words. A panel does not need any.

`rows` lays the page out: `rows: [1, 2]` is one wide panel above two side
by side. The numbers must add up to the number of panels.

What we learned drawing the books so far:

- **One moment a panel.** "She opens the box and then runs" is two panels.
  The painter draws one instant, and given two it draws both at once.
- **Say where and when in every scene,** even when it has not changed.
  Each panel is painted on its own, and one that does not say "night, in
  the rain" will come back at noon.
- **Say what must not appear.** "No sky." "No people in the hall." A cave
  gets a moon unless told otherwise.
- **Each person once.** If a scene mentions someone twice, they are drawn
  twice. This catches ghosts and reflections most often.
- **Three or four panels a page** reads best. A cover and a back cover
  frame it; five to eight pages is a whole short story.
- **Keep heads away from the top-left corner** of a panel with a caption.
  The box goes there.
- **Some things the painter will not draw,** cruelty to a person most of
  all. Show what was left behind instead: the empty chair, the open door.
  It is usually the better panel anyway.
- **Only what the table has seen.** A session comic shows what happened at
  the table and nothing the party has not met. A backstory comic shows your
  own past, and the same line holds for where the story is going.

Two commands cost nothing and need no key. The first checks the script; the
second prints exactly what the painter would be told, so you can read it
back as a stranger would:

```bash
cargo run -p comic -- check content/comics/your-script.yaml
cargo run -p comic -- draw content/comics/your-script.yaml --out /tmp/x --dry-run
```

Drawing the pages for real uses the paid painter, which is Bryan's. Open a
pull request with the script and he draws it. A panel costs about ten
cents, so nobody needs to be shy about a redraw.

## A backstory and its comic, start to finish

Nobody has made one of these yet, so this is a suggestion, not a rule.

1. Write the page first, in your own words, on your character's file.
   Keep it to what the table may know.
2. Get the look right: read your `appearance` line as a stranger would,
   then ask `/wardrobe` for a sheet of how you looked back then, if it was
   different.
3. Pick five or six sentences from the page that are each a picture. Those
   are your captions, and each one is a panel.
4. Write a `scene` for each: one moment, where, when, who, what is not
   there.
5. Run the two free commands, read the printout, fix what a stranger would
   misread, and open a pull request.

If you get stuck, the room has done all of this before. Ask.
