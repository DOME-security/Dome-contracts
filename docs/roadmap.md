# Roadmap


Milestones from the original specification, compared with the code in this repo:

- [x] **M1 Contract core:** roles, attestations, `latest`, `history`, events, unit tests (constructor instead of a separate `init`, so setup can't be front-run)
- [x] **M2 Indicators:** propose/approve/retract with M-of-N threshold, `is_known_bad`
- [x] Attestation retraction by the attester or the admin, so every entry can be retracted visibly
- [x] TTL extension strategy for active entries (`extend_repo`, `extend_indicator`) and docs
- [x] `docs/threat-model.md` and `docs/publication-policy.md`
- [x] CI: hygiene checks, lint, tests, Wasm build with Stellar CLI, upgrade test against real Wasm
- [x] Testnet deploy, upgrade and seed scripts with inert demo indicators
- [x] **M3 Bindings + testnet:** generated `bindings/ts` committed and checked for staleness in CI; registry deployed and seeded on testnet
- [x] Move `scripts/bindings.sh` off the deprecated `stellar contract bindings typescript` to the pinned JavaScript Stellar SDK generator
- [x] Exercise `scripts/upgrade.sh` against the testnet deployment: upgraded in place to the soroban-sdk 29 build with storage intact
- [x] **0.2.0 hardening:** two-step admin transfer, threshold bounded by curator count, re-proposal of retracted indicators, `activate` event, TTL extension on in-use reads, property and Wasm budget tests, `cargo audit`, Scorecard, event, error, TTL, resource and deployment docs
- [ ] Deploy 0.2.0 to testnet (fresh deployment; see [`deployments.md`](deployments.md))
- [ ] Publish `@dome-security/registry-bindings` to npm (use a path or git dependency until then)
- [ ] M-of-N approval for retracting `active` indicators (from the threat model)
- [ ] Bind approvals to proposal content (from the threat model)
- [ ] Upgrade timelock or upgrade limits, to discuss in review
- [ ] **M4 Integration:** backend indexer and attestation publishing, frontend explorer and curator console (work happens in dome-backend and dome-frontend)
- [ ] **M5 Review:** independent security review, then mainnet. **Mainnet deployment is gated on this review**
- [ ] **M6 Self-attestation:** repo owners attest their own releases with verified repository ownership

