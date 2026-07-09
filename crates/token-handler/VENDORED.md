Vendored from lexicone42/l42-cognito-passkey at tag v0.22.0 (2026-07-09).
Do not edit by hand — re-vendor on upgrade:
  gh api repos/lexicone42/l42-cognito-passkey/tarball/vX.Y.Z | tar -xz
  cp -R <src>/rust crates/token-handler  (drop Cargo.lock)
  cp <src>/src/auth.js public/auth/auth.js
No local modifications. (The ttrpg deployment's only patch — multi-origin
callback — is upstream since v0.18 via CALLBACK_USE_ORIGIN.)
