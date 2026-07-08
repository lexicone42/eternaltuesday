# afterdark-infra

AWS CDK infrastructure for the Afterdark teaser (`ondergang.eternaltuesday.com`).

## Stacks

| Stack | Purpose |
| --- | --- |
| `EternaltuesdayOidcStack` | GitHub OIDC deploy role for `lexicone42/eternaltuesday` (imports the account's shared OIDC provider) |
| `AfterdarkSiteStack` | S3 (private) + CloudFront (OAC, OWASP headers) + Route53 A/AAAA + ACM cert |

All resources deploy to **us-east-1** (CloudFront requires the ACM cert there).

## Constructs

`secure-bucket`, `cdn-distribution`, `dns-records`, and `shared/csp-config` are copied
from the proven `ttrpg-platform` infra and kept self-contained so this repo has no
cross-repo dependency. `github-oidc` is trimmed to this project's stacks and buckets
(`afterdarksitestack-*`).

## Commands

```bash
pnpm --filter @eternaltuesday/afterdark-infra typecheck
npx cdk diff  AfterdarkSiteStack --context domainName=ondergang.eternaltuesday.com --context hostedZoneDomain=eternaltuesday.com
npx cdk deploy AfterdarkSiteStack --context domainName=ondergang.eternaltuesday.com --context hostedZoneDomain=eternaltuesday.com
```

Domain values default to `ondergang.eternaltuesday.com` / `eternaltuesday.com` in
`bin/infra.ts`, so the context flags are optional for the standard deploy.
