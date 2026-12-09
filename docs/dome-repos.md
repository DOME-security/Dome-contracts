# Dome repositories and shared interfaces

How dome-backend and dome-frontend use this repo, and the interfaces all three share. For integrating the registry into your own Stellar project, start with the README's *Integrate in 5 minutes* and [`contracts/examples`](../contracts/examples).


```
dome-frontend ──reads──────────────┐
      │ curators sign with Freighter│
      ▼                             ▼
          dome-contracts (this repo): Dome Registry on Stellar
      ▲                             ▲
      │ publishes attestations      │ indexer follows events
dome-backend ──────────────────────┘
```

Both sibling repos consume exactly three things from this one: the **bindings package**, the **event schema** and the **error codes**. Anything else they need (contract ids, symbol values, hashing rules) is listed in the table below.

**[dome-backend](https://github.com/DOME-security/Dome-backend)** (engine, CLI, GitHub Action, API, indexer)

- *Bindings:* imports `@dome-security/registry-bindings` for every call. It sends `attest` after release scans, signed by an attester key the admin registered, and `retract_attestation` for its own mistaken results. It holds `block` results for someone else's repository until the notice period in the publication policy has passed.
- *Reads:* active indicators via `is_known_bad` / `indicator`, which it pulls into the scanner (`dome intel update`, planned in the CLI).
- *Events:* the indexer follows every event in [`events.md`](events.md) via RPC `getEvents`, decoding them with `parseEvent` from the bindings. It stores them for fast reads and as the full history if entries are archived, and alerts on admin, role, threshold and upgrade events.
- *Errors:* maps the codes in [`errors.md`](errors.md) to API errors.
- *TTL:* calls `extend_repo` / `extend_indicator` for entries that are still in use ([`ttl.md`](ttl.md)).

**[dome-frontend](https://github.com/DOME-security/Dome-frontend)** (explorer and curator console)

- *Bindings:* imports `@dome-security/registry-bindings`. The explorer reads `latest`, `history`, `attestation_count`, `indicator` and `is_known_bad` through Stellar RPC simulation (no fees, no wallet), or from the backend's index. The curator console builds `propose`, `approve` and `retract` transactions and has curators sign them with Freighter. Admin actions are signed by the admin multisig, not through the frontend.
- *Events:* shows activations and retractions from the backend's index, with who signed them.
- *Errors:* shows the messages suggested in [`errors.md`](errors.md), for example "Add another curator before removing this one" for code 19.

**Shared interfaces**

| Interface | Owned here | Used by |
|---|---|---|
| `@dome-security/registry-bindings`: TypeScript client generated from the contract spec by `scripts/bindings.sh`, committed in `bindings/ts` and checked for staleness in CI (npm publish planned; use a path or git dependency until then) | Yes | backend, frontend |
| Contract id per network: [`deployments.md`](deployments.md) | Yes | backend, frontend config |
| Event names, topics and data: [`events.md`](events.md) (append-only) | Yes | backend indexer, frontend activity views |
| Error codes: [`errors.md`](errors.md) (append-only) | Yes | backend, frontend error messages |
| Verdict, kind and status symbols | Yes | backend scanner output, frontend labels |
| Repo id hashing: SHA-256 of the normalized `github.com/owner/repo` | Convention shared with dome-backend | backend (writes), frontend (looks up) |

