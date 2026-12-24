# Releasing

## Versions

`poli-page` shares its major.minor with the Poli Page API: crate `0.19.x`
talks to API `0.19` and passes the [API contract](https://github.com/poli-page/api-contract)
`v0.19.0`, and is released once the API runs that version. Patch numbers are
free: a fix to the SDK alone is a patch, whatever the API's patch. A change
of the API contract, a new SDK feature and a raise of the minimum supported
Rust version (MSRV) are each a minor. The SDK may skip minors when it has
nothing to ship for one. Both the Release workflow and `scripts/release.sh`
refuse a tag whose major.minor differs from the contract version pinned in
`api-contract.pin` (`scripts/check-contract-version.sh`).

`main` carries the next release's version in `Cargo.toml`, so that a commit of
it installs under that version: set the next one right after a release. Its
major.minor is the pinned contract's (`tests/git_install.rs` checks that), so a
repin to a new minor changes `Cargo.toml` too. A commit that carries a
prerelease version does not install with `version = "X.Y"`: give its exact one,
such as `version = "=X.Y.Z-rc.1"`.

Only a new major may remove a public symbol of the last release. At `0.x` that
is `1.0.0`: a new minor is not enough. The same script refuses such a release,
and `bash scripts/check-contract-version.sh`, with no argument, checks the
working tree. No CI job runs it on a pull request yet: until one does, run it
by hand on a change to the public API.

## Steps

The release steps, from the version bump to the crates.io approval, are in
[CONTRIBUTING.md](CONTRIBUTING.md#releases).
