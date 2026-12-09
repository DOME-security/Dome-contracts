# Example: bounty escrow with a Dome check

A funder locks tokens for a payee. To release them, the funder names the deliverable by its SHA-256 (a release tarball, a build artifact, a patch). If the [Dome Registry](../../registry) lists that hash as known bad, `release` fails with `KnownBadArtifact` and the tokens stay in escrow; the funder can still `refund`.

## The integration

Everything Dome-specific is this trait and one call:

```rust
#[contractclient(name = "DomeRegistryClient")]
pub trait DomeRegistry {
    fn is_known_bad(env: Env, hash: BytesN<32>) -> bool;
}

// in release():
let registry = DomeRegistryClient::new(&env, &registry_id);
if registry.is_known_bad(&artifact) {
    return Err(Error::KnownBadArtifact);
}
```

Copy the trait into your own contract; there is no dependency on the registry crate. Take the registry's contract id from [`docs/deployments.md`](../../../docs/deployments.md).

What `is_known_bad` means:

- `true` only for indicators that reached M-of-N curator approval and were not retracted. A proposal still waiting for approvals, a retracted indicator and an unknown hash all return `false`.
- An indicator can be retracted later, so a `false` today may have been `true` yesterday and the other way round. Store the hash you checked (this example keeps it in `Bounty.artifact`) so the decision can be audited.
- The call fails closed: if the registry traps, so does `release`, and nothing is paid.
- It costs about 0.53M CPU instructions and 3 read entries on the registry side ([`docs/resources.md`](../../../docs/resources.md)), and extends the TTL of an active indicator it finds.

## Interface

| Function | Who | Does |
|---|---|---|
| `__constructor(registry, token)` | deployer | Sets the Dome Registry id and the token bounties are paid in |
| `create(funder, payee, amount) -> u32` | funder | Locks `amount`, returns the bounty id |
| `release(id, artifact)` | funder | Pays the payee unless `artifact` is known bad |
| `refund(id)` | funder | Returns the tokens of an open bounty |
| `bounty(id)`, `registry()` | anyone | Reads |

Errors: `InvalidAmount = 1`, `BountyNotFound = 2`, `BountyClosed = 3`, `KnownBadArtifact = 4`.

## Tests

```bash
cargo test -p dome-example-bounty-escrow   # against the registry crate
make test-wasm                             # also against the registry's built Wasm
```

The tests cover: payout for an unlisted hash; refusal for an `active` indicator, with the funds kept; no block from an indicator still waiting for approvals or one that was retracted; missing and wrong signatures on `release` and `refund`; closed and unknown bounties; and the same refusal against the registry's built Wasm.
