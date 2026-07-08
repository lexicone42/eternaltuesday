# The Afterdark — teaser

Teaser landing page for **ondergang.eternaltuesday.com**, the first campaign of the
Eternal Tuesday table.

Deliberately vague: roster only (name / level / race / class), no sheets, no backstory.
Those arrive later.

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
