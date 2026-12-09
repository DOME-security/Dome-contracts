# Dome Registry

[![CI](https://github.com/DOME-security/Dome-contracts/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/DOME-security/Dome-contracts/actions/workflows/ci.yml)
[![coverage](https://codecov.io/gh/DOME-security/Dome-contracts/graph/badge.svg)](https://codecov.io/gh/DOME-security/Dome-contracts)
[![status: testnet beta](https://img.shields.io/badge/status-testnet%20beta-orange)](#status-testnet-beta)
[![license: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

**Check whether a file is known malware with one call to a Soroban contract on Stellar.** The Dome Registry keeps a public list of SHA-256 fingerprints of malicious files. A fingerprint only becomes active after **M-of-N independent curators** approve it, so no single key can add one. Any Soroban contract, wallet, dApp or CI job can call `is_known_bad(hash)` and get the same answer, with no API key and no trusted server, and with a public on-chain record of who approved or retracted each entry. The registry also stores signed scan results for commits of public repositories.

Built by Dome Security for the [Stellar Wave Program on Drips](https://www.drips.network/wave), alongside [dome-backend](https://github.com/DOME-security/Dome-backend) (scanner, CLI, indexer) and [dome-frontend](https://github.com/DOME-security/Dome-frontend) (explorer, curator console).

## Live contract

| Network | Contract | Version | Explorer |
|---|---|---|---|
| Testnet | `CCHLCPUBLL4ROEFP5PR3JY4LUB32TLNB2KDF3DQLG3R53IK5OUW7TZUY` | 0.1.0 | [stellar.expert](https://stellar.expert/explorer/testnet/contract/CCHLCPUBLL4ROEFP5PR3JY4LUB32TLNB2KDF3DQLG3R53IK5OUW7TZUY) |

The code in this repo is 0.2.0; its testnet deployment is pending. [`docs/deployments.md`](docs/deployments.md) is the source of truth for contract ids and Wasm hashes. Testnet holds **demo data only**: two indicators for the inert files in [`scripts/fixtures/`](scripts/fixtures) (campaign `demo`) and one `clean` attestation for a demo repo.

## Integrate in 5 minutes

### From a Soroban contract

Copy this trait into your contract. There's no crate to depend on:

```rust
use soroban_sdk::{contractclient, BytesN, Env};

#[contractclient(name = "DomeRegistryClient")]
pub trait DomeRegistry {
    fn is_known_bad(env: Env, hash: BytesN<32>) -> bool;
}

// Anywhere in your contract: refuse a file the registry lists as malicious.
let dome = DomeRegistryClient::new(&env, &registry_id); // id from docs/deployments.md
if dome.is_known_bad(&artifact_sha256) {
    return Err(Error::KnownBadArtifact);
}
```

[`contracts/examples/bounty-escrow`](contracts/examples/bounty-escrow) is a complete, tested example: an escrow that won't pay out for a deliverable the registry lists as known bad.

### From TypeScript

The bindings will be published to npm as `@dome-security/registry-bindings` (first release `0.2.0-beta.1`, dist-tag `beta`). **They are not on npm yet.** Until they are, build them from this repository:

```bash
git clone https://github.com/DOME-security/Dome-contracts.git
cd Dome-contracts/bindings/ts
npm install --ignore-scripts && npm run build

# then, in your project:
npm install --ignore-scripts /path/to/Dome-contracts/bindings/ts
```

Once it is published, this becomes `npm install --ignore-scripts @dome-security/registry-bindings@beta`. The import below is the same either way.

```ts
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { Client } from "@dome-security/registry-bindings";

const registry = new Client({
  contractId: "CCHLCPUBLL4ROEFP5PR3JY4LUB32TLNB2KDF3DQLG3R53IK5OUW7TZUY", // docs/deployments.md
  networkPassphrase: "Test SDF Network ; September 2015",
  rpcUrl: "https://soroban-testnet.stellar.org",
});

const hash = createHash("sha256").update(await readFile("scripts/fixtures/demo-tasks.json")).digest();
const { result } = await registry.is_known_bad({ hash }); // simulated: no fees, no wallet
console.log(result); // true: this inert fixture is a demo indicator on testnet
```

Reads are simulated, so they need no account or signature. Writes (`propose`, `approve`, `attest`, …) return a transaction for the role holder's wallet to sign. More in the [bindings README](bindings/ts/README.md).

**What `is_known_bad` means:** `true` only for indicators that reached M-of-N approval and were not retracted. A proposal still collecting approvals, a retracted indicator and an unknown hash are all `false`. Retractions can flip the answer, so record the hash you checked.

## Status: testnet beta

0.2.0 is feature-complete for its scope and tested: unit tests for every allowed and rejected path, with event and auth assertions; a property test of the approval state machine; and upgrade, CPU/memory budget and size tests against the real Wasm. It is **not** ready for production.

Known limitations:

- **No independent security review yet.** The scripts refuse to deploy to mainnet, and mainnet is gated on that review.
- **Testnet admin is a single throwaway key**, not the multisig the design requires for mainnet.
- **Demo data only.** No real-world indicators have been published yet.
- **One curator can retract an `active` indicator** (fail-open, visible in events); M-of-N retraction is planned ([threat model](docs/threat-model.md)).
- **Approvals aren't bound to proposal content**, so an in-flight approval can apply to a re-proposed hash; see *Front-running* in the threat model.
- **No upgrade timelock**: the admin can replace the contract logic immediately.
- **Attesters are appointed by the admin.** Nothing on-chain proves that an attester ran the scan; self-attestation by repo owners is planned.
- **Testnet is reset by the network** from time to time, which wipes the contract, so the id can change.
- **Budget numbers come from testutils**: a regression guard, not a fee quote ([`docs/resources.md`](docs/resources.md)).

## Quick start

```bash
# Rust via rustup; the pinned toolchain installs itself on first use
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none

git clone https://github.com/DOME-security/Dome-contracts.git
cd Dome-contracts
make test        # unit tests, no Stellar CLI needed
```

With [stellar-cli](https://developers.stellar.org/docs/tools/cli/install-cli) v25.2+: `make test-wasm` (tests against the built Wasm), `make budgets` (CPU, memory and size report) and `make check-bindings`. Deploying to testnet is covered in [`docs/deployments.md`](docs/deployments.md) and the scripts in [`scripts/`](scripts).

## Contribute

Contributions come through the **Stellar Wave Program on Drips**:

1. Pick an [open issue labelled *Stellar Wave*](https://github.com/DOME-security/Dome-contracts/issues?q=is%3Aissue%20is%3Aopen%20label%3A%22Stellar%20Wave%22). Each lists its context, acceptance criteria and expected tests, and is labelled `wave:trivial`, `wave:medium` or `wave:high`.
2. Apply in the [Drips Wave app](https://www.drips.network/wave) and wait to be assigned.
3. Open a PR with `Closes #<issue>`. CI runs lint, tests, the dependency audit, the Wasm budget report and the bindings check.

Read [`CONTRIBUTING.md`](CONTRIBUTING.md) (setup and testing rules) and the [Code of Conduct](CODE_OF_CONDUCT.md) first.

## Documentation

| | |
|---|---|
| [Architecture and contract design](docs/architecture.md) | Features, layout, storage model, roles, full interface |
| [Threat model](docs/threat-model.md) · [Publication policy](docs/publication-policy.md) | What the design defends against; what may be published and how |
| [Events](docs/events.md) · [Errors](docs/errors.md) · [TTL](docs/ttl.md) | Interfaces for indexers and clients (append-only) |
| [Resource budgets](docs/resources.md) | CPU, memory, read and size budgets enforced in CI |
| [Deployments](docs/deployments.md) | Contract ids, Wasm hashes, deploy and upgrade history |
| [Dome repos and shared interfaces](docs/dome-repos.md) | How dome-backend and dome-frontend use this repo |
| [Roadmap](docs/roadmap.md) | What's done and what's next |

## Security

The registry decides which files the ecosystem treats as malicious, so its keys and logic are high-value targets. Please don't open a public issue for a vulnerability: report it privately as described in [`SECURITY.md`](SECURITY.md).

## License

[Apache-2.0](LICENSE).

## Acknowledgments

- Stellar smart contracts (Soroban) documentation: https://developers.stellar.org/docs/build/smart-contracts/overview
- OpenSourceMalware, PolinRider (blockchain dead-drop C2 and published indicators): https://github.com/OpenSourceMalware/PolinRider
- Stellar Light repo-security holds, a per-project version of this idea: https://github.com/Stellar-Light/stellarlight/pull/1833
- Drips Wave docs: https://docs.drips.network/wave
