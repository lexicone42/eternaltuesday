# comic — a campaign comic book from a script

`comic` turns a YAML script into drawn comic-book pages with real lettering:
caption boxes in the chronicle's own words, speech bubbles with the exact
lines you wrote, a cover with the title. It knows nothing about any site,
bot or bucket, so it works for any campaign: a script, a folder of portrait
references, an output directory.

The one lesson behind it (measured 2026-11-18 on gpt-image-2.6-sunburst):
the model letters text perfectly when handed the exact words, and garbles
it when left to invent them. So every word a reader sees is in the script,
quoted into the prompt as "says exactly", the lettering style is pinned
(yellow caption boxes and white bubbles, bold uppercase comic type), and
the prompt forbids any other text. A full page at 1024x1536, high quality, costs roughly a dime and
takes under a minute.

## Install

From this repository (private; needs git access):

    cargo install --git ssh://git@github.com/lexicone42/eternaltuesday comic

or from a checkout: `cargo install --path crates/comic`. One binary, no
runtime dependencies. `OPENAI_API_KEY` must be in the environment; it is
read there and never printed or written anywhere.

## Script

```yaml
title: The Afterdark          # lettered on the cover by `title:` on the cover page, not this
issue: 3
subtitle: "Episode III: What the Dark Remembers"
style: eclipse                # which of `styles` to draw in
styles:
  eclipse: "1990s dark fantasy anime cel animation still: ..."
size: 1024x1536               # WxH, multiples of 16, ratio within 1:3..3:1 (1664x2496 for print-ish)
quality: high                 # low | medium | high | xhigh | max
compression: 85               # WebP 0-100; 85 ≈ 0.5 MB a page, 100 ≈ 2.3 MB

cast:                         # everyone who may appear; slugs are yours
  radek:
    name: Radek
    look: "human warlock, about twenty-seven, tousled black hair, clean-shaven, dark hooded robes, glowing red orb"
    portrait: ../../public/img/radek.webp     # path relative to this file, or an https URL
  sparkly:
    name: Sparkly McTwilight
    look: "drow cleric, ..."
    portrait: ../../public/img/rhylfryn.jpeg
    character: rhylfryn                        # the site's id, when the cast key differs;
                                               # a site can credit his pages to his profile
  gerald:
    name: Gerald
    look: "a large, unbothered frog"           # no portrait: `comic sheets` draws a model sheet
                                               # into sheets/gerald.webp next to the script, and
                                               # pages then match it (or set `sheet:` explicitly)

pages:
  - cover: true
    title: "THE AFTERDARK"                     # exact lettering
    subtitle: "Episode III: What the Dark Remembers"
    badge: "No. 3"
    cast: [radek]
    scene: "the party descends a root-choked tunnel toward a glowing cavern"

  - rows: [1, 3]                               # panels per row, top to bottom (1 = full width)
    panels:
      - scene: "a tall splash panel: the party dwarfed by house-sized glowing mushrooms"
        cast: [radek]
        caption: "The Underdark was not dark."  # narration, set in a caption box verbatim
      - scene: "Doom whispers to Gloomy among crystals"
        cast: [doom, gloomy]
        say:                                   # speech, set in bubbles verbatim
          - who: doom
            text: "I don't think I'm cool enough for my brother."
```

Rules the checker enforces: every cast slug used must be declared; `rows`
must sum to the panel count (omit `rows` for a sensible default); a cover
has `title` and `scene` and no panels; captions and lines may not contain a
double quote (use “curly” ones); portraits must exist.

What the experiments taught about writing scenes:

- **Carry the full look.** Anything unsaid drifts: a wizard described as
  "human wizard" grows a beard; say "clean-shaven, about twenty-seven".
- **Write the negative space.** Underground means "no sky, a ceiling of
  stalactites", or a moon appears.
- **Name everyone in the panel.** An empty `cast` is an invitation to
  invent strangers.
- **Keep bubbles short and captions verbatim.** Long captions still render,
  but a page reads better with one caption and one line per panel.
- **Give everyone a face.** A cast member with neither `portrait` nor
  `sheet` is reinvented on every page. Run `comic sheets book.yaml` once:
  it draws a model sheet (front, three-quarter, back, two expressions) for
  each such member into `sheets/<slug>.webp` beside the script, and pages
  match it from then on. Sheets are shared by every script in the folder.
  `comic sheets book.yaml --only <slug>` draws a sheet for a member who
  *has* a portrait, riding the portrait along as the reference: the way to
  turn a figurine photo or a painted portrait into a canonical turnaround.
  A file with a `cast` and no `pages` is accepted by `sheets`, so one
  cast-only file can hold the whole campaign's looks.
- **Give everyone a range.** One standing turnaround makes the model
  reach for the same pose on every page. `comic sheets book.yaml --poses`
  draws a second sheet per grounded member, six expressions and five
  action poses, into `sheets/<slug>-poses.webp`, and pages ride it along
  beside the design reference. The edits endpoint takes sixteen images,
  so on a crowded page the poses sheets of the last-named cast are
  dropped first; designs are never dropped.
- **One grid per book.** By default each panel page is drawn over a blank
  template with the borders already in place (generated by the crate,
  16 px gutters), so every page has the same exact grid. `--no-template`
  or `template: false` lets the model lay out the page itself.
- **The safety filter is size-sensitive.** A page that passed at
  1024×1536 can be refused at 2048×3072 with the same words. Reword the
  scene, never the caption (a caption is the recap's words): "figures in
  wet clay" and "a swaddled infant" passed where "sunk into the meat"
  and "crying baby" did not, and `continuity: false` on that page keeps
  the previous page's image out of the request.
- **End on art.** A saddle-stitched book is a multiple of four pages; a
  26-page book ends on two blanks. A back-cover page (one wide panel,
  one caption) makes the blank the inside cover instead.
- **Continuity is on by default:** each page rides the previous page's
  image along as a reference, and from page 3 on the cover as well, so
  designs, palette and lettering stay consistent instead of wandering a
  little further every page. Draw in order; redraw one page with
  `--page N` and it still sees the cover and N-1.

## Commands

    comic check  book.yaml
    comic sheets book.yaml [--only slug] [--dry-run]
    comic draw   book.yaml --out out/book [--page N] [--quality Q] [--size WxH] [--compression C] [--no-continuity] [--no-template] [--dry-run]
    comic stamp  book.yaml --out out/book
    comic reader out/book
    comic print  out/book [--reading [--bleed]] [--sheet tabloid|letter] [--fill] [--quality 90]

`draw` writes `page-NN.webp`, `book.json` and `index.html`, a self-contained
dark reader with arrow-key page turns. The manifest records, per page: the
file, whether it is the cover, every word lettered on it, who is on it (the
campaign's ids), when it was drawn, the references that rode along, the
exact prompt, and token usage. Each page file is also stamped with an XMP
packet (title, lettering as description, cast as subjects, date, tool, and
book/issue/page), so a page copied out of the folder still says what it is;
`exiftool page-11.webp` or Finder's Get Info shows it. `comic stamp` writes
or refreshes those packets from the manifest for a book drawn earlier. A page that fails is reported and the
rest continue; rerun with `--page N`. `--dry-run` prints the compiled
prompts and spends nothing.

## Using it from another campaign

1. Put a script next to your content, e.g. `content/comics/session-07.yaml`,
   with portraits pointed at your own image folder.
2. `comic check`, `comic sheets` for anyone without a portrait, then
   `comic draw --out public/comics/session-07`.
3. Either serve `index.html` as is, or read `book.json` in your site
   generator and render the pages in your own chrome (this repository's
   site-gen does that: `ComicBook` in `crates/site-gen/src/models.rs`,
   `comic_page` in `templates.rs`).

The script and the pages are ordinary files: commit them, and the book is
part of the campaign's record.

## Painting with your own machine

Who paints is a backend, the same for `draw`, `sheets` and `wardrobe`. The
default is the image API. `--backend comfy` sends the same prompt and
references to a [ComfyUI](https://github.com/comfyanonymous/ComfyUI) server
running an open model, over its plain HTTP API: nothing to install on
either side beyond ComfyUI itself.

    comic draw book.yaml --out out/book --backend comfy --comfy-url http://192.168.3.42:8188
    COMFY_URL=http://127.0.0.1:8188 comic draw book.yaml --out out/book --backend comfy   # e.g. over an SSH tunnel

The built-in graph is Qwen-Image-Edit 2511 with the Lightning 4-step LoRA
(`--comfy-model`, `--comfy-lora FILE|none`, `--steps`, `--cfg`, `--shift`,
`--seed`, `--latent empty|first` tune it). Qwen looks at three images, so the
page template and the previous page keep their slots and the rest of the
references are tiled into one contact sheet, with a line added to the prompt
saying so. `--comfy-engine flux2` paints with FLUX.2 dev instead: twenty
steps, guidance 4 (set with `--cfg`), and up to eight references sent one
by one with no contact sheet. Any graph you build in the ComfyUI browser page can take over:
export it in API format, put `{{prompt}}`, `{{seed}}`, `{{width}}`,
`{{height}}` and `{{image1}}`..`{{imageN}}` where they belong, and pass
`--workflow api.json` (with `--max-refs N` for how many images it takes).
The manifest records which model painted (`comfy:<model>`), and the log
shows seconds instead of tokens. Expect open models to garble lettering
more than the API does; a page is cheap to redraw with another `--seed`.

## One panel at a time

A long page prompt overwhelms a small or distilled model: it copies its
references and forgets the scenes. `--panels` draws each panel as its own
picture, with a short prompt naming only that panel's cast and scene, at
the panel's own shape; the crate lays them into the page grid, rules the
borders and letters the page. Covers are still drawn whole.

    comic draw book.yaml --out out/book --backend comfy --panels --style-ref a-good-panel.png

`--style-ref` rides along with every panel as a sample of the book's art,
and `--panel-pixels N` sets how big each panel is painted (about one
megapixel by default). It works with the image API too, at its fixed sizes.

Each panel's art is kept in `out/book/art/panels/`. To redo one panel and
put the page back together from the others:

    comic draw book.yaml --out out/book --backend comfy --panels --page 3 --panel 2 --seed 11

## Lettering set by the crate

Open models garble words, so with `--backend comfy` (or `--letter` on any
backend; `--no-letter` turns it off) the painter is asked for clean art with
no text, and the crate typesets every word itself: captions top-left in
their panels, bubbles alternating right and left, the cover's title,
subtitle and badge. The words are exactly the script's, every time. A
bubble can be pinned with `at: [x, y]` on its line, the bubble's centre as
fractions of the panel.

    comic letter book.yaml --out out/book                      # re-set every page from out/book/art/
    comic letter book.yaml --out out/book --page 3 --art any.png   # letter art from anywhere

The clean art is kept in `out/book/art/`, so a caption edit costs a second,
not a redraw. The bundled fonts are Comic Neue Bold Italic and Bangers,
both under the SIL Open Font License (`fonts/OFL-*.txt`).

## Wardrobe

A cast member in different gear, as a second model sheet:

```
comic wardrobe book.yaml --only doom --variant "full plate" \
    --outfit "heavy full plate over the chainmail, a wolf-head great helm under one arm"
```

writes `sheets/doom--full-plate.webp`, drawn from the design reference so
the face, hair and build hold and only the gear changes. Point a book's
`sheet:` at it for an episode where they wear it. The Afterdark site shows
every `<key>.webp`, `<key>-poses.webp` and `<key>--<variant>.webp` on the
character's page and at `/sheets`; its Discord bot's `/wardrobe` draws the
same thing on request.

## Film

A motion comic of a drawn book, no video model involved:

```
comic video book.yaml --out out/book --mp4 book.mp4 --music track.mp3 [--voice ash] [--silent]
```

Every panel is panned in reading order (down a tall one, across a wide
one, from the template grid the pages were drawn over), narrated from its
own captions and speech by the speech API (cached under `out/book/
narration/`, about a cent and a half a minute), with the track underneath
and faded out at the end. ffmpeg does the cutting; 1080p by default.
Episode II is six pages, twenty-eight shots, four minutes, rendered in two.

## Printing

`comic print <dir>` writes a PDF of the drawn book from `book.json`:

```
comic print public/comics/session-iv                 # book.pdf: saddle-stitch sheets
comic print public/comics/session-iv --reading       # book-reading.pdf: one page per page
comic print public/comics/session-iv --reading --bleed  # the same with 0.125 in bleed and a TrimBox, for a shop
comic print public/comics/session-iv --sheet letter  # digest size, half-letter pages
comic print public/comics/session-iv --fill          # art covers the trim, long edges cropped
```

The default is imposed for a duplex printer and a booklet maker: landscape
tabloid sheets, two pages a side, padded to a multiple of four, in
saddle-stitch order (`8|1, 2|7, 6|3, 4|5`), with crop marks at the
6.625 × 10.25 in comic trim and a slug line naming the sheet and side.
The PDF asks the printer for a short-edge flip; fold the stack in the
middle and staple on the fold. `--reading` is what a print shop wants:
trim-size pages in order, so they can impose for their own press.

Each page is one JPEG XObject (`--quality 1-100`, default 90); the PDF is
hand-written, so the only image work is decoding the WebP pages. At
1024 × 1536 a page is about 150 ppi on the comic trim, soft for line art
on a laser; draw at `size: 2048x3072` for anything you mean to print.
