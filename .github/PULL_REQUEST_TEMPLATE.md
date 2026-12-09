<!-- Wave contributors: you must be assigned to the issue in the Drips Wave app before opening a PR. -->

Closes #

## What and why

<!-- One concern per PR. What changes, and why. -->

## Tests

<!-- New tests, and what you ran. Paste failures instead of hiding them. -->

- [ ] `make lint`
- [ ] `make test`
- [ ] `make test-wasm` (needs stellar-cli; required if `contracts/` changed)

## Checklist

- [ ] Every new or changed `require_auth` path has the allowed, unsigned and wrong-signer tests (CONTRIBUTING.md, *Testing requirements*).
- [ ] Every write asserts its events; every rejected input asserts its exact error code.
- [ ] Contract interface changed? Bindings regenerated (`make bindings`) and `docs/events.md` / `docs/errors.md` updated. Error codes and events stay append-only.
- [ ] Budgets: no budget raised, or raised in both `test/wasm.rs` and `docs/resources.md` with the reason here.
- [ ] No secrets, identity files, `.env`, install scripts or `.vscode/tasks.json`; no real malware, only hashes or inert fixtures.
- [ ] Conventional Commit title (`feat:`, `fix:`, `test:`, `docs:`, `chore:`, `ci:`).
