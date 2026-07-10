# Design: the live table (persistent sheets + DM board)

*2026-07-10. Turns the hardcoded-Radek WASM demo into every player's saving
character sheet, and gives the DM a responsive board to monitor — and act on —
the whole party. Builds directly on the auth shipped this session.*

## Principles

- **Secure**: authorization is server-side and typed. Players write their own
  character; the GM writes anyone's. The client never decides access.
- **Elegant**: one `apply(state, action)` state machine, compiled into both the
  WASM client and the server Lambda — the rules physically cannot drift.
- **Cost-effective**: DynamoDB on-demand + a Lambda behind a Function URL.
  Zero idle cost; a session evening is pennies. No always-on anything.

## The shared model — `crates/sheet-model`

Extract `crates/sheet/src/state.rs` into a standalone crate with
`serde` derives. Consumed by:
- the **WASM sheet** (optimistic local `apply`),
- the **API Lambda** (authoritative `apply` before persist),
- the **seed** step (initial state from imported content).

`SheetState` carries both the live-mutable fields (hp, temp, expended slots,
conditions, concentration, death saves) and the character's static maxes
(max_hp, slot totals) so the item is self-describing. Identity (name, class,
slug) rides alongside for display. Property tests move here and grow.

`Action` already covers what a player *or a DM* needs to apply: Damage, Heal,
AddTemp, ToggleSlot, ShortRest, Death saves, Add/RemoveCondition,
SetConcentration. "The DM sets a condition on a player" is the same
`AddCondition` action, authorized differently. New GM-only actions
(e.g. `SetMaxHp`, `Revive`) can be added and gated in the API.

## Data — DynamoDB `character-state`

- PK `slug` (S). One item per PC.
- `state` (S): the serialized `SheetState` JSON.
- `version` (N): optimistic-concurrency guard.
- `updated_at`, `updated_by`: audit.
- Seeded once from content (imported sheets); DynamoDB owns live values after.

## The API — `crates/api` (cargo-lambda, axum)

**Stateless authn**: the browser already has its Cognito **id_token** from
`/auth/token` (handler mode returns it in the body). The client sends it as a
Bearer token; the API verifies it against Cognito's JWKS (RS256 sig + `iss` +
`aud` = client id + `exp` + `token_use=id`). No sessions-table coupling — the
API is a pure function of (token, body).

**Claims → authorization** (typed, tested, auditable — Cedar is a later
upgrade, not needed for five friends):
- `is_gm` = `cognito:groups` contains `gm`.
- `own(slug)` = `custom:characterSlug` == slug.

| Route | Who |
|---|---|
| `GET  /api/state` | GM only — the board |
| `GET  /api/state/{slug}` | GM or owner |
| `PATCH /api/state/{slug}` (body: `{action}`) | GM or owner |

**PATCH is read-modify-write with optimistic locking**: GetItem → deserialize →
`apply(action)` → conditional PutItem (`version == read`). On
ConditionalCheckFailed (player and DM racing the same character), re-read and
retry, bounded. The authoritative `apply` runs server-side regardless of what
the client computed — the client's optimistic update is cosmetic.

## Infra — `AfterdarkApiStack` (bootstrapped locally)

Same security split as auth: the table, the Lambda, and its IAM role are
**control-plane** — created once by `deploy api-bootstrap` under human
credentials. CI's only new power is `lambda:UpdateFunctionCode` on the one API
function. The site deploy reads the stack's outputs and adds an `/api/*`
CloudFront behavior (CachingDisabled) to the Function URL. Absent stack →
deploy proceeds without the API route (self-healing, like auth).

`deploy seed-states` reads the site-gen build's per-character initial states and
`PutItem`s any that are missing (idempotent — never clobbers live play).

## Frontend

- **`/sheet/`** loads the logged-in user's character (redirect to `/login` if
  no session), renders from real state, and PATCHes each action — debounced,
  optimistic, reconciled with the server's returned state + version.
- **`/dm`** (GM-gated): a responsive grid of all five. Each card shows HP bar,
  temp, conditions, concentration, down/stable/dead — and carries the same
  controls as the sheet, **targeting that character**: deal damage, add a
  condition (frightened, prone…), toggle concentration. This is "set it on
  people." Polls every ~2s and diffs (tabletop-responsive); the WebSocket
  upgrade to true push is additive and already has its dashboard row reserved.

## Build order

1. `sheet-model` (this is the keystone; everything imports it)
2. API Lambda (JWKS validation + routes + DynamoDB + shared apply)
3. `AfterdarkApiStack` template + bootstrap + seed + edge route + OIDC delta
4. Wire `/sheet/` to the API; build `/dm`
5. *(later)* WebSocket push; Cedar for authorization if the rules grow

## Cost sketch (five players, weekly)

DynamoDB on-demand: a few thousand tiny reads/writes a session → cents/month.
Lambda: sub-second invocations, arm64, 256 MB → free-tier-adjacent. Function
URL: free. No provisioned capacity, no idle cost. The whole live table runs for
less than the coffee it's played over.
