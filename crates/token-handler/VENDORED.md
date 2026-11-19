Vendored from lexicone42/l42-cognito-passkey, branch fix/internals-review-round
(2026-11-18; becomes v0.23.0). Do not edit by hand — re-vendor on upgrade:
  gh api repos/lexicone42/l42-cognito-passkey/tarball/vX.Y.Z | tar -xz
  rsync -a --delete --exclude target --exclude Cargo.lock --exclude .env <src>/rust/ crates/token-handler/
  cp <src>/src/auth.js public/js/auth.js
  (then restore this file)
No local modifications: the aws-lc crypto convergence and dependency bumps
that used to live only here are upstream as of this round.
