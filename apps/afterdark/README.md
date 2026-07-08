# The Afterdark — teaser

Teaser landing page for **ondergang.eternaltuesday.com**, the first campaign of the
Eternal Tuesday table.

Deliberately vague: roster only (name / level / race / class), no sheets, no backstory.
Those arrive later.

## Pages & secrets

- `/` — the teaser. Roster of 5; the two McGloomface characters are linked as "kin".
  **Easter egg:** clicking Radek's sigil quietly plays a hidden track
  (`/audio/brother-radek.mp3`). No signposting — it glows once you find it.
- `/eternal-tuesday` — the meme/anthem page. A play button starts the table's theme
  song (`/audio/eternal-tuesday.mp3`, looping). Linked subtly from the teaser footer.

Both MP3s are self-hosted under `public/audio/` (the original Discord CDN links were
ephemeral). The only client JS on the site is the small inline audio handlers.

## Develop

```bash
pnpm install          # from repo root
pnpm --filter @eternaltuesday/afterdark dev   # http://localhost:4330
```

## Build

```bash
pnpm --filter @eternaltuesday/afterdark build   # -> apps/afterdark/dist
```

Static output (`dist/`) is deployed to S3 + CloudFront by
[`../afterdark-infra`](../afterdark-infra) via the `deploy-afterdark` GitHub Action.

## Content

The party roster lives inline in [`src/pages/index.astro`](src/pages/index.astro) —
edit the `party` array. Heroes that share a `kin` value are quietly linked in the UI
(currently the two McGloomface characters).
