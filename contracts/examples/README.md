# Integration examples

Small contracts that show how another Stellar project can use the Dome Registry. They are examples, not audited code: don't hold real value with them.

| Example | What it shows |
|---|---|
| [`bounty-escrow`](bounty-escrow) | A cross-contract call to `is_known_bad`: an escrow that refuses to pay out for a deliverable whose SHA-256 the registry lists as known bad |

Each example is a member of the Cargo workspace, so `make test` runs its tests and `stellar contract build` builds its Wasm. Tests run the real registry contract next to the example; `make test-wasm` also runs them against the registry's built Wasm.

Want to add one? See the open issues labelled `Stellar Wave`.
