# @dome-security/registry-bindings

TypeScript client for the Dome Registry contract, generated from the contract spec by `scripts/bindings.sh` (using the pinned `stellar-js generate` in `tools/bindgen`) in [DOME-security/Dome-contracts](https://github.com/DOME-security/Dome-contracts). **Do not edit by hand.** Regenerate with `make bindings` and commit the result. CI fails if these files are stale.

## Use

```ts
import { Client } from "@dome-security/registry-bindings";

const registry = new Client({
  contractId: "C...", // registry contract id for the network
  networkPassphrase: "Test SDF Network ; September 2015",
  rpcUrl: "https://soroban-testnet.stellar.org",
});

// Reads are simulated: no fees, no signature.
// Byte arguments are Uint8Array; a Node Buffer works too.
const { result: bad } = await registry.is_known_bad({ hash: Buffer.from(sha256Hex, "hex") });
const { result: last } = await registry.latest({ repo: repoIdHash });
if (last && last.retracted_by) {
  // retracted: show the retraction, don't treat the verdict as current
}
```

Writes (`attest`, `propose`, `approve`, `retract`, `retract_attestation`, …) return an `AssembledTransaction` to sign with the role holder's wallet and send.

For indexers, `registry.parseEvent(topics, data)` decodes a raw contract event into a typed event, and filters such as `registry.attestedEventFilter({ verdict: "block" })` build topic filters for `server.getEvents`.

## Install

```bash
npm install --ignore-scripts @dome-security/registry-bindings@beta
```

Pre-releases are published under the `beta` dist-tag while the contract is in testnet beta. Each version is built in CI by the *Release bindings* workflow from a tagged commit, with [npm provenance](https://docs.npmjs.com/generating-provenance-statements), so `npm audit signatures` can tie it to that commit. The package version matches the contract version it was generated from (`0.2.0-beta.N` for contract 0.2.0); contract ids per network are in [docs/deployments.md](https://github.com/DOME-security/Dome-contracts/blob/main/docs/deployments.md).

`--ignore-scripts`: this package has no install scripts and never needs them. Don't regenerate it in a `postinstall` hook.
