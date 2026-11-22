# Retelling a session from the recording

Episode IV was the first recap written from a table recording instead of
the DM's notes. This is the pipeline, what went wrong, and the habits
that fix it.

## The pipeline

1. **Record.** Whatever app the table uses; it exports a transcript of
   `[h:mm:ss] Label: words` lines. The transcript stays on a Desktop. It
   never enters the repo: it is four hours of raw table talk, and it may
   name the realm beyond the Mists.
2. **Comb it.** The recorder labels *voices*, not people, and merges
   several players into one label (Episode IV: four labels for seven
   people, one of them carrying half the table). So before anyone writes:

       cargo run --release -p transcript -- comb ~/Desktop/"Session N.txt" \
           --dm Geoff \
           --names "Radek,Doom,Gloomy,Hiram,Sparkly,Ruby,Ohm" \
           --labels "Gloomy=Gloomy,Sparkly=Sparkly" \
           --out ~/Desktop/"Session N - attribution.md"

   Every line that announces a roll, a spell, an attack or a check is
   listed with its time, its label, a **Guess** at the character (a label
   that is one person, else the name spoken in or just before the line)
   and a blank **Who**. The DM fills in Who where the guess is wrong or
   blank. Ten minutes of the DM's time saves three corrections later.
3. **Retell.** Write the episode as a story from the transcript and the
   corrected sheet, in the house voice, with the DM's own phrasings kept
   where they are good. Save it beside the transcript first; the player
   reads it; corrections land before it becomes a session file.
4. **File it.** `content/sessions/session-N.md` with a first line that
   says *Retold from the table recording of <date>*. The spoiler grep and
   the integrity tests run on it like any other content.
5. **Entities, then the comic.** New characters, enemies, places, items
   and factions get their pages (with `firstAppearance`); the session
   gets `monsters:` for what the bestiary already holds; then the comic
   script, then the book.

## What went wrong in Episode IV

All three corrections the player sent were the same mistake: an action
by Hiram credited to Radek. Their voices were merged under one label, and
nothing in the transcript distinguishes them except what the DM said
around the line. Guessing from nearby names is right about half the time
and wrong in the worst way the rest.

## Habits that fix it

- **Say the character's name with the roll.** "Hiram, 19." The DM
  already narrates results by name most of the time; the players doing
  it too makes the sheet nearly self-correcting.
- **Everyone says their character's name once, early.** Some recorders
  learn voices from that.
- **If the app allows naming speakers, name them before export.** Labels
  that are one person are the only guesses the comb trusts outright.
