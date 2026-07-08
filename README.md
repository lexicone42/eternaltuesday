# Eternal Tuesday

The table and its campaigns. First up: **The Afterdark** (`ondergang.eternaltuesday.com`).

A pnpm + Turborepo monorepo, ready to grow from a teaser into a full campaign site
(chronicles, player portal) later.

## Layout

```
apps/
  afterdark/         Astro static teaser  ->  ondergang.eternaltuesday.com
  afterdark-infra/   AWS CDK: S3 + CloudFront + Route53 + ACM, and the GitHub OIDC deploy role
.github/
  actions/setup/     Composite pnpm/Node/Turbo setup
  workflows/         deploy-afterdark.yml (OIDC -> CDK -> S3 sync -> invalidate)
```

## Prerequisites

- Node 20 (`.nvmrc`), pnpm 9.15.0 (`packageManager`)
- AWS account `651804262336`, `us-east-1`, Route53 hosted zone `eternaltuesday.com`

## Develop

```bash
pnpm install
pnpm --filter @eternaltuesday/afterdark dev   # http://localhost:4330
```

## Build

```bash
pnpm build          # turbo: astro build + infra tsc typecheck
```

## Deploy

Pushes to `main` that touch `apps/afterdark/**` or `apps/afterdark-infra/**` trigger
`deploy-afterdark.yml`, which assumes the OIDC role, deploys the CDK stacks, syncs
`dist/` to S3, and invalidates CloudFront.

### First-time bootstrap (once)

```bash
cd apps/afterdark-infra
# 1. Create the OIDC deploy role, then add its ARN to repo secret AWS_DEPLOY_ROLE_ARN
npx cdk deploy EternaltuesdayOidcStack --context githubRepo=lexicone42/eternaltuesday
# 2. Deploy the site stack (also runs automatically from CI thereafter)
npx cdk deploy AfterdarkSiteStack \
  --context domainName=ondergang.eternaltuesday.com \
  --context hostedZoneDomain=eternaltuesday.com
```

The GitHub OIDC *provider* is shared account-wide and already exists — the stack
imports it and only creates this repo's deploy role.

## Roadmap / research

See [`docs/`](docs/) for the supply-chain feasibility study (Rust / minimal.dev)
once it lands.
