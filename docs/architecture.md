# Architecture and contract design

The README covers what the registry is for and how to integrate it. This page is the reference: what each feature does, repository layout, storage model, roles and the full interface. The reasoning is in [`threat-model.md`](threat-model.md) and [`publication-policy.md`](publication-policy.md).

## Features

- **Scan attestations:** attesters publish signed results of a scan of one commit (`clean`, `review`, `block` or `unreadable`), together with the scanner version, a hash of the rule set used, and a hash of the full off-chain report. History is append-only: `latest` returns the newest result and `history` pages through all of them.
- **Malicious-file indicators:** curators propose SHA-256 fingerprints of malicious files (`task`, `font`, `config`, `script` or `package`). An indicator turns `active` only after **M-of-N curator approvals** (2 ≤ M ≤ number of curators; the proposer counts as the first), so one compromised curator key cannot poison the list. `is_known_bad(hash)` is the one-call check for other contracts and apps.
- **Visible retractions:** any curator can retract an indicator, and an attestation can be retracted by its attester or the admin. The entry stays readable with who retracted it and a hash of the public reason, so mistakes stay visible instead of disappearing. A retracted hash can be proposed again through the full M-of-N process, so a rogue retraction can be undone.
- **Events for every write:** role, admin, threshold and upgrade changes, attestations, proposals, approvals, activations and retractions, so the backend indexer can follow the registry without polling storage. Topics, data and codes are documented in [`events.md`](events.md) and [`errors.md`](errors.md).
- **TTL management:** writes extend the entries they touch to 120 days, as do `latest` and `is_known_bad` for entries in use, and anyone can pay to keep a repo's newest attestation or an indicator alive with `extend_repo` / `extend_indicator`. See [`ttl.md`](ttl.md).
- **Optional by design:** the Dome CLI and GitHub Action work fully offline. The registry adds shared, verifiable history on top, at the cost of network fees and a funded account for writers.
- **No personal data:** only hashes, short codes, addresses and timestamps. See [`publication-policy.md`](publication-policy.md).

## Architecture

```
contracts/
├── examples/         Integration examples that call the registry (bounty-escrow)
└── registry/         Dome Registry contract (Rust, soroban-sdk 29)
    └── src/
        ├── lib.rs        Contract entry points: roles, attestations, indicators, TTL
        ├── types.rs      Attestation, Indicator and their input types
        ├── storage.rs    Storage keys, TTL policy, role helpers
        ├── events.rs     #[contractevent] definitions
        ├── errors.rs     Error codes (stable, append-only)
        └── test/         testutils suites: roles, attestations, indicators, ttl;
                          props (proptest state machine); wasm (upgrade, budgets, size)

bindings/
└── ts/               Generated TypeScript client (@dome-security/registry-bindings), checked for staleness in CI

scripts/              Testnet deploy, init (roles), upgrade, seed and bindings generation
└── fixtures/         Inert look-alike files used for demo indicators (`echo DOME_FIXTURE`)

tools/
└── bindgen/          Pinned bindings generator (@stellar/stellar-sdk `stellar-js generate`, lockfile, installed with --ignore-scripts)

docs/                 Threat model, publication policy, events, errors, TTL, resource budgets, deployments

.github/workflows/    CI: hygiene, lint, tests, cargo audit, Wasm build and budgets, bindings check; OpenSSF Scorecard
```

`contracts/registry` and `contracts/examples/*` form a Cargo workspace, so future contracts (for example a self-attestation contract with verified repository ownership) can be added without a new repo.

| Layer | Tool | Members |
|---|---|---|
| Contracts | Cargo workspace | `contracts/registry` |
| Wasm build | [Stellar CLI](https://developers.stellar.org/docs/tools/cli/stellar-cli) `stellar contract build` | `contracts/registry` → `target/wasm32v1-none/release/dome_registry.wasm` |
| TypeScript bindings | `stellar-js generate` from `@stellar/stellar-sdk`, pinned in `tools/bindgen`, via `scripts/bindings.sh` | `bindings/ts` → `@dome-security/registry-bindings` (committed; npm publish planned) |

## Tech stack

- **Smart contract**: Rust, `soroban-sdk` 29, target `wasm32v1-none`, deployed on Stellar
- **Tooling**: Stellar CLI v25.2+ (v28.1.0 in CI) for Wasm builds, `@stellar/stellar-sdk` 17.2.1 `stellar-js generate` for bindings (Node 22.12+), `make`, Bash scripts checked with shellcheck
- **Tests**: `soroban-sdk` testutils (mocked and explicit auth, event and TTL assertions, resource metering), `proptest` for the approval state machine
- **CI**: GitHub Actions, every action pinned by commit SHA, read-only token; `cargo audit` and OpenSSF Scorecard
- **Clients**: TypeScript bindings generated from the contract spec, for `dome-backend` and `dome-frontend`

## Contract design

The contract design (storage model, roles and interface) is documented below, with the reasoning in [`threat-model.md`](threat-model.md) and [`publication-policy.md`](publication-policy.md). One record of truth, as little data as possible, and every write attributable.

**Attestation**: the result of a scan of one commit.

| Field | Type | Notes |
|---|---|---|
| `repo` | `BytesN<32>` | SHA-256 of the normalized repo id, e.g. `github.com/owner/repo` (fixed length, not secret) |
| `commit` | `Bytes` | Raw git commit id: 20 bytes (SHA-1) or 32 bytes (SHA-256) |
| `verdict` | `Symbol` | `clean`, `review`, `block`, `unreadable` |
| `scanner` | `u32` | Dome engine version that produced it (non-zero) |
| `rules` | `BytesN<32>` | Hash of the rule and indicator set used |
| `report` | `BytesN<32>` | SHA-256 of the full JSON report (stored off-chain) |
| `attester` | `Address` | Who signed it |
| `at` | `u64` | Ledger timestamp |
| `retracted_by` | `Option<Address>` | Attester or admin who retracted it |
| `retract_reason` | `Option<BytesN<32>>` | Hash of the public retraction notice |

**Indicator**: a fingerprint of a file confirmed as malicious.

| Field | Type | Notes |
|---|---|---|
| `hash` | `BytesN<32>` | SHA-256 of the file |
| `kind` | `Symbol` | `task`, `font`, `config`, `script` or `package` |
| `campaign` | `Symbol` | e.g. `polinrider`, `ghostaction`, `unknown` (`demo` for seed data) |
| `evidence` | `BytesN<32>` | Hash of the public write-up or advisory |
| `status` | `Symbol` | `proposed`, `active`, `retracted` |
| `approvals` | `Vec<Address>` | Curators who approved it; the proposer is the first |
| `proposed_at` | `u64` | Ledger timestamp of the proposal |
| `retracted_by` | `Option<Address>` | Curator who retracted it |
| `retract_reason` | `Option<BytesN<32>>` | Hash of the public retraction notice |

**Roles**

| Role | Can | Set by |
|---|---|---|
| **Admin** | Add and remove curators and attesters, set the approval threshold, hand over the admin role (offer, then the new admin accepts), retract any attestation, upgrade the contract | Constructor; a multisig Stellar account, never a single key |
| **Curator** | Propose, approve and retract indicators | Admin |
| **Attester** | Publish scan attestations and retract its own | Admin (v1); repo self-attestation planned (v2) |
| **Anyone** | Read everything, pay to extend TTLs | — |

**Contract accounts as role holders:** Every role (`admin`, `curator`, `attester`) is stored as a plain `Address`, so a Soroban contract (for example a DAO, timelock or custom multisig) can hold any role on equal footing with a classic Stellar account:
- **Direct cross-contract calls:** When a role-holding contract `C` calls `propose`, `approve`, `retract`, `attest`, `retract_attestation` or an admin entrypoint directly from its own code and passes `env.current_contract_address()`, Soroban's invoker authorization automatically satisfies `require_auth()` for that immediate sub-call without an external signature entry for `C`.
- **Nested / routed calls:** Invoker authorization is non-transitive. If an outer router or executor contract `R` calls `DomeRegistry` on behalf of `C` (`R → DomeRegistry` naming `C`), the host rejects the call unless `C` explicitly authorizes the `DomeRegistry` sub-invocation in the transaction's authorization tree (via `C`'s `__check_auth` custom account implementation or an inner `C.require_auth_for_args` frame). Another contract can never impersonate `C` merely by passing `C`'s address.
- **Role revocation:** Removing a contract curator or attester immediately stops its past pending approvals from counting toward activation and blocks further writes or self-retractions, matching classic account behavior.

**Interface** ([`contracts/registry/src/lib.rs`](../contracts/registry/src/lib.rs)):

```rust
// setup: runs once at deploy time, so initialization can't be front-run
fn __constructor(env: Env, admin: Address, threshold: u32) -> Result<(), Error>; // threshold >= 2
fn admin(env: Env) -> Address;
fn pending_admin(env: Env) -> Option<Address>;
fn threshold(env: Env) -> u32;
fn transfer_admin(env: Env, new_admin: Address);                    // admin: step 1, offer
fn accept_admin(env: Env) -> Result<(), Error>;                     // pending admin: step 2
fn cancel_admin_transfer(env: Env) -> Result<(), Error>;            // admin
fn set_threshold(env: Env, threshold: u32) -> Result<(), Error>;    // admin, 2..=curator_count
fn add_curator(env: Env, curator: Address) -> Result<(), Error>;    // admin
fn remove_curator(env: Env, curator: Address) -> Result<(), Error>; // admin, never below threshold
fn add_attester(env: Env, attester: Address) -> Result<(), Error>;  // admin
fn remove_attester(env: Env, attester: Address) -> Result<(), Error>; // admin
fn curator_count(env: Env) -> u32;
fn is_curator(env: Env, account: Address) -> bool;
fn is_attester(env: Env, account: Address) -> bool;
fn upgrade(env: Env, wasm_hash: BytesN<32>);                        // admin

// attestations
fn attest(env: Env, attester: Address, a: AttestationInput) -> Result<u32, Error>; // attester; returns index
fn latest(env: Env, repo: BytesN<32>) -> Option<Attestation>;
fn attestation_count(env: Env, repo: BytesN<32>) -> u32;
fn history(env: Env, repo: BytesN<32>, start: u32, limit: u32) -> Result<Vec<Attestation>, Error>; // limit 1..=50
fn retract_attestation(env: Env, by: Address, repo: BytesN<32>, index: u32, reason: BytesN<32>) -> Result<(), Error>; // its attester or admin

// indicators
fn propose(env: Env, curator: Address, i: IndicatorInput) -> Result<(), Error>;   // curator; counts as 1st approval
fn approve(env: Env, curator: Address, hash: BytesN<32>) -> Result<(), Error>;    // curator, once per curator
fn retract(env: Env, curator: Address, hash: BytesN<32>, reason: BytesN<32>) -> Result<(), Error>; // curator
fn is_known_bad(env: Env, hash: BytesN<32>) -> bool;
fn indicator(env: Env, hash: BytesN<32>) -> Option<Indicator>;

// TTL: anyone may call
fn extend_repo(env: Env, repo: BytesN<32>) -> bool;
fn extend_indicator(env: Env, hash: BytesN<32>) -> bool;
```

Error codes are listed in [`errors.md`](errors.md) and never renumbered; events in [`events.md`](events.md); storage layout and TTL in [`ttl.md`](ttl.md). Approvals only count while the approving address is still a curator, so removing a compromised curator stops their approvals counting toward pending indicators. Once there are at least `threshold` curators, a removal that would drop below it is rejected: add the replacement first.

**Publication policy** in short: indicators describe files, not people; `block` attestations about someone else's repo wait for private notice (default 72 hours) unless the payload is actively spreading; every entry can be retracted visibly; only public repositories; `clean` means "no known pattern found at this commit with this rule set", never "safe". Full text, with what the contract enforces and what is process, in [`publication-policy.md`](publication-policy.md).

