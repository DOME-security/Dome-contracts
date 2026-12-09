# Releasing the TypeScript bindings

`bindings/ts` is published to npm as [`@dome-security/registry-bindings`](https://www.npmjs.com/package/@dome-security/registry-bindings) by the *Release bindings* workflow (`.github/workflows/release-bindings.yml`). Nobody publishes from a laptop.

## Versioning

- The package version follows the contract version it was generated from: `0.2.0-beta.N` for contract 0.2.0 while it is in testnet beta, `0.2.0` once it is out of beta.
- Pre-releases (versions with a `-`) go to the npm dist-tag `beta`; others to `latest`.
- The version lives in [`bindings/package-meta.json`](../bindings/package-meta.json). `scripts/bindings.sh` copies it into `bindings/ts/package.json`, so the CI check *Bindings are current* fails if the two disagree.

## Steps

1. In a PR, bump `version` in `bindings/package-meta.json`, run `make bindings`, and commit both files. If the contract interface changed, the same PR updates `docs/events.md` / `docs/errors.md`.
2. After it is merged, tag the merge commit on `main` and push the tag:

   ```bash
   git tag -s bindings-v0.2.0-beta.1 -m "registry bindings 0.2.0-beta.1"
   git push origin bindings-v0.2.0-beta.1
   ```

3. The workflow checks that the tag matches the package version, rebuilds the Wasm and checks the committed bindings match it, builds the package, publishes it with [npm provenance](https://docs.npmjs.com/generating-provenance-statements), and creates a GitHub release with the npm tarball, the contract Wasm and `SHA256SUMS`.

Re-running the workflow is safe: it skips the publish if that version is already on npm and the release if it already exists.

## One-time setup

- An npm organization `dome-security` owned by the maintainers, with 2FA required.
- An npm granular access token with publish rights on `@dome-security/registry-bindings`, stored as the `NPM_TOKEN` secret of a GitHub environment named `npm` (Settings → Environments). Restrict the environment to tags matching `bindings-v*`.
- After the first publish, configure [npm trusted publishing](https://docs.npmjs.com/trusted-publishers) for this repository and workflow, then delete the token.

## Consumers

dome-backend and dome-frontend should depend on a published version, not a copy of `bindings/ts`:

```bash
npm install --ignore-scripts @dome-security/registry-bindings@0.2.0-beta.1
```
