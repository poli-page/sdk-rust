# Contributing to `poli-page`

Thanks for your interest. A few short rules below; the
[implementation plan](sdk-rust-specifications.md) and the
[Node SDK CONTRIBUTING](https://github.com/poli-page/sdk-node/blob/main/CONTRIBUTING.md)
provide the wider context.

## Working method

We use **TDD**: write a failing test first, then the minimum code to pass.
Every Phase-1+ commit in the history follows that pattern.

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org/):
`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`.

## Local development

The repo uses `rust-toolchain.toml` to pin the stable channel, so the
right toolchain installs automatically the first time you `cargo` anything.

Both `cargo test` commands below also run the API contract tests, which fail
without `POLI_CONTRACT`: set it first (see
[API contract tests](#api-contract-tests)).

```bash
cargo fmt --all                                            # format
cargo clippy --all-targets --all-features -- -D warnings   # lint
cargo test --all-features                                  # unit + doctests + wiremock + API contract
cargo doc --no-deps --all-features                         # check the rustdoc
```

The `blocking` Cargo feature gates the synchronous wrapper:

```bash
cargo build --features blocking
cargo test  --features blocking
```

To verify against the MSRV (Rust 1.93):

```bash
rustup install 1.93 --profile minimal
cargo +1.93 build --locked --all-features
```

`--locked` is critical — without it, a regenerated `Cargo.lock` can pull
dep versions that have silently bumped past 1.93 and mask the regression.

## API contract tests

`cargo test` also runs `tests/contract.rs` against the
[Poli Page API contract](https://github.com/poli-page/api-contract), pinned by
commit in `api-contract.pin`: every SDK case of `contract.json` runs
as its own test, named by the case id, against a local mock server. With the
`blocking` feature, each case also runs on `blocking::PoliPage`, as
`<case id>::blocking`; cancellation cases run on neither client and are listed
as ignored. The suite fails without `POLI_CONTRACT`, so download the pinned
`contract.json` and export its path first:

```bash
curl -fsSL -o /tmp/poli-page-contract.json \
  "https://raw.githubusercontent.com/poli-page/api-contract/$(cut -d' ' -f1 api-contract.pin)/contract.json"
export POLI_CONTRACT=/tmp/poli-page-contract.json
cargo test --all-features --test contract
```

No case is allowed to fail: a full run also fails unless every SDK case passed
on each client, apart from those that need what the client does not have
(cancellation, a local project check). `scripts/release.sh` downloads the pinned
version unless `POLI_CONTRACT` is set.

The same run checks the SDK's surface with the contract repository's census: no
public method, param or error code missing, none extra. `surface.map` names the
files it reads: the client types, the namespace types, their options types, and
`src/error_codes.rs`, where every code is a `pub const`. The test downloads the
census of the pinned commit and installs its grammars in a temporary venv, so it
needs the network, `curl` and Python 3.9+.

It also checks docs coverage: the reference extractor (`scripts/extract-api/`)
generates the pages, then the contract's `check-consumer.py docs` requires a
page and an example per method and every code on the errors page. This needs
`npm` (it runs the `tsx` that `docs/package-lock.json` locks) and `rustup`,
which installs the nightly toolchain the extractor pins. On a shallow clone it
also fetches the history and tags from `origin`. A method's error table is the
contract's list for its route, then the SDK's own codes: a new method needs
those in `method-pages.ts`, and a new code a text in `errors-page.ts`. The
extractor fails without them.

## Pre-push hook

Install once:

```bash
./scripts/install-hooks.sh
```

The hook runs `cargo fmt --check`, `cargo clippy -D warnings`, and
`cargo test --all-features` on every `git push`, so `POLI_CONTRACT` must be
set (see [API contract tests](#api-contract-tests)). Skips integration tests
by default; opt in with:

```bash
RUN_INTEGRATION=1 git push
```

## Integration tests

Integration tests hit the live API. They're gated by both the
`integration` Cargo feature **and** `--ignored`:

```bash
export POLI_PAGE_API_KEY=pp_sandbox_...
cargo test --features integration --test integration -- --ignored
```

Override the target template / project via env vars:

```bash
POLI_PAGE_TEST_PROJECT=billing \
POLI_PAGE_TEST_TEMPLATE=invoice \
cargo test --features integration --test integration -- --ignored
```

The CI workflow `.github/workflows/integration.yml` runs the same suite
nightly with `POLI_PAGE_API_KEY` injected as a GitHub secret.

## Releases

Which version to release is set out in [RELEASING.md](RELEASING.md#versions):
the crate shares its major.minor with the Poli Page API, and the release
refuses a tag whose major.minor differs from the pinned API contract's.

Releases are **tag-driven**. Pushing a `vX.Y.Z` tag triggers
`.github/workflows/release.yml`, which runs the full verify gate, pauses
for a manual approval on the `crates-io-publish` environment, and then
publishes to crates.io via **Trusted Publishing** (OIDC — no token is
stored in the repo) and cuts the GitHub Release. `scripts/release.sh` is
kept only as a local emergency fallback; the bootstrap of `0.9.0` (the
first publish, which crates.io requires to be done by hand) is already
behind us.

1. Check that `version` in `Cargo.toml` is the one to release (`main` already
   carries the next one), and change it if not.
2. Move `[Unreleased]` → `[X.Y.Z] - YYYY-MM-DD` in `CHANGELOG.md`. Keep the
   heading exactly `## [X.Y.Z] - YYYY-MM-DD` — the workflow extracts that
   section verbatim as the GitHub Release notes.
3. If the release is breaking (a MAJOR, or a MINOR while on `0.x`), add a section to `MIGRATION.md`.
   A MINOR removes no public symbol, on `0.x` too: that waits for a new major
   ([RELEASING.md](RELEASING.md#versions)).
4. Open a pull request titled `chore(release): vX.Y.Z`, merge it once `CI` is
   green, then pull `main`.
5. Tag the same version and push the tag:
   ```bash
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```
   The tag is only the trigger — the version of record is `Cargo.toml`. The
   `verify` job refuses to publish if `vX.Y.Z` ≠ the `Cargo.toml` version,
   so always bump-commit *then* tag. It also refuses a tag whose
   major.minor is not the pinned API contract's, or that removes a public
   symbol of the last release without a new major
   (`scripts/check-contract-version.sh X.Y.Z` runs the same checks locally).
6. Watch the run (`gh run watch` or the Actions tab). After `verify`
   passes, the `publish` job waits on the `crates-io-publish` environment
   for **your approval** — click *Review deployments → Approve*. On
   approval it publishes via OIDC and creates the Release.
7. Confirm `https://docs.rs/poli-page/<version>` built (~5 minutes after
   publish).
8. Set the next version through a pull request: change `version` in `Cargo.toml` (the next
   patch) and run `cargo update --workspace` for `Cargo.lock`.

No crates.io token is needed for normal releases. Trusted Publishing is
configured on the crate (repo `poli-page/sdk-rust`, workflow `release.yml`,
environment `crates-io-publish`). A token in `~/.cargo/credentials.toml` is
only needed for the local `scripts/release.sh` fallback.

### Stable vs. prerelease

Cargo uses semver prerelease suffixes natively. `cargo add poli-page`
ignores prereleases; users opt in by pinning explicitly (no prerelease
has been published yet; `X.Y.Z-rc.1` stands for the real version):

```bash
cargo add poli-page@X.Y.Z-rc.1
```

To cut a prerelease:

1. Set `version` in `Cargo.toml` to e.g. `2.0.0-rc.1`.
2. Move CHANGELOG entries under `[2.0.0-rc.1] - YYYY-MM-DD`.
3. Merge that through a pull request, pull `main`, then `git tag v2.0.0-rc.1 && git push origin v2.0.0-rc.1`.
   The workflow detects the `-rc.1` suffix and marks the GitHub Release as a
   prerelease; crates.io publishes it as a prerelease automatically.

To promote to stable: bump version to the form without the suffix
(`2.0.0`), move CHANGELOG entries to the stable heading, merge that through a pull request, and push
tag `v2.0.0`.

Stable and prerelease tags must never point at the same commit. Once a
prerelease promotes, the next prerelease starts a new suffix sequence
(e.g. `2.1.0-beta.0`).
