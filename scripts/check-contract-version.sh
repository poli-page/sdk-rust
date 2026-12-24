#!/usr/bin/env bash
# scripts/check-contract-version.sh — the release's major.minor must be the
# pinned API contract's, and only a new major may remove a public symbol.
#
# Usage: scripts/check-contract-version.sh [X.Y.Z]   (or vX.Y.Z, or a prerelease)
#
# The SDK shares its major.minor with the Poli Page API, so a release X.Y.z
# must pass the API contract X.Y. This reads the contract commit pinned in
# api-contract.pin (never its `vX.Y.Z` label), lists the contract
# repository's tags, and
# fails unless that commit carries a stable tag vX.Y.Z with the release's
# major.minor. Patch numbers are free.
#
# It then compares the public symbols of the last release (the highest stable
# tag below X.Y.Z) with the working tree's, and fails when one is gone and X is
# not a new major. With no argument it does this alone, for Cargo.toml's
# version: main may pin a contract that is not released yet. This needs cargo,
# Python 3 and the network; it builds under target/release-check/.
#
# Run by scripts/release.sh and by the Release workflow. API_CONTRACT_REMOTE
# and SDK_REMOTE override the two repositories (a test points them at local
# ones).

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REMOTE="${API_CONTRACT_REMOTE:-https://github.com/poli-page/api-contract.git}"
SDK_REMOTE="${SDK_REMOTE:-https://github.com/poli-page/sdk-rust.git}"
WORK="$REPO_ROOT/target/release-check"

fail() { echo "check-contract-version: $1" >&2; exit 1; }

[ "$#" -le 1 ] || fail "usage: $(basename "$0") [X.Y.Z]"
given="${1:-$(awk -F'"' '/^version[[:space:]]*=/ {print $2; exit}' "$REPO_ROOT/Cargo.toml")}"
version="${given#v}"
if ! [[ "$version" =~ ^([0-9]+)\.([0-9]+)\.[0-9]+(-[A-Za-z0-9.-]+)?$ ]]; then
    fail "release version '$given' is not X.Y.Z"
fi
release_major="${BASH_REMATCH[1]}"
release_minor="${BASH_REMATCH[1]}.${BASH_REMATCH[2]}"

check_contract() {
    local contract_sha short_sha tags stable_tags tag pinned

    # The first line of api-contract.pin: "<40-hex commit> vX.Y.Z", read by every workflow that runs the contract.
    contract_sha="$(sed -n '1s/^\([0-9a-f]\{40\}\) v[0-9][0-9A-Za-z.-]*$/\1/p' "$REPO_ROOT/api-contract.pin" 2>/dev/null || true)"
    [ -n "$contract_sha" ] || fail "api-contract.pin: the first line must be '<40-hex commit> vX.Y.Z'"

    tags="$(git ls-remote --tags "$REMOTE")" || fail "cannot list the tags of $REMOTE"

    # An annotated tag is listed twice: its own object, then `^{}` with the commit
    # it points at. A lightweight tag is listed once, with its commit.
    stable_tags="$(
        awk -v sha="$contract_sha" '$1 == sha { ref = $2; sub(/^refs\/tags\//, "", ref); sub(/\^\{\}$/, "", ref); print ref }' <<<"$tags" \
            | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -u -V || true
    )"
    short_sha="${contract_sha:0:8}"
    if [ -z "$stable_tags" ]; then
        fail "release v$version needs the API contract v$release_minor.x, but the pinned contract commit $short_sha has no stable vX.Y.Z tag: pin a released contract"
    fi

    while IFS= read -r tag; do
        if [[ "$tag" =~ ^v([0-9]+)\.([0-9]+)\. ]] && [ "${BASH_REMATCH[1]}.${BASH_REMATCH[2]}" = "$release_minor" ]; then
            echo "API contract $tag ($short_sha) matches release v$version"
            return 0
        fi
    done <<<"$stable_tags"

    pinned="$(tr '\n' ' ' <<<"$stable_tags" | sed 's/ $//')"
    # The newest of the commit's tags, which may carry two (an unchanged contract).
    [[ "$(tail -n 1 <<<"$stable_tags")" =~ ^v([0-9]+)\.([0-9]+)\. ]]
    fail "release v$version and the pinned API contract $pinned ($short_sha) differ in major.minor: pin the contract v$release_minor.x, or release v${BASH_REMATCH[1]}.${BASH_REMATCH[2]}.x"
}

# The public symbols of the crate in $1, one per line, as rustdoc's JSON lists
# them with every feature on: each public path, the variants, fields and methods
# under it, and the traits implemented by hand or derived. $2 names its build
# directory, one each: in a shared one, cargo can take one crate for the other.
public_symbols() {
    (cd "$1" && RUSTC_BOOTSTRAP=poli_page RUSTDOCFLAGS="--cap-lints=allow" CARGO_TARGET_DIR="$WORK/$2" \
        cargo rustdoc --quiet --lib --all-features --locked -- -Z unstable-options --output-format json) >&2 &&
        python3 -I - "$WORK/$2/doc/poli_page.json" <<'PY' | LC_ALL=C sort -u
import json
import sys

with open(sys.argv[1], encoding="utf-8") as file:
    doc = json.load(file)
index = doc["index"]


def unpack(item):
    """An item's kind and what that kind holds."""
    return next(iter(item["inner"].items()))


def plain(node):
    """A type without what differs from one build to the other: ids, written paths."""
    if isinstance(node, list):
        return [plain(each) for each in node]
    if isinstance(node, dict):
        return {
            key: value.split("::")[-1] if key == "path" else plain(value)
            for key, value in node.items() if key != "id"
        }
    return node


def walk(id, path, seen):
    print(path)
    item = index.get(str(id))
    while item and unpack(item)[0] == "use":  # A re-export of a re-export.
        id = item["inner"]["use"]["id"]
        item = index.get(str(id))
    # No item: another crate's. Seen: a module that re-exports its parent.
    if item and id not in seen:
        members(item, path, seen | {id})


def children(ids, path, seen):
    for id in ids:
        if id is None:  # A private field of a tuple.
            continue
        item = index[str(id)]
        kind, inner = unpack(item)
        if kind == "module" and inner["is_stripped"]:
            continue
        if kind != "use":
            walk(id, f"{path}::{item['name']}", seen)
        elif not inner["is_glob"]:
            walk(inner["id"], f"{path}::{inner['name']}", seen)
        elif str(inner["id"]) not in index:
            print(f"{path}::* of {inner['source']}")
        elif inner["id"] not in seen:
            members(index[str(inner["id"])], path, seen | {inner["id"]})


def members(item, path, seen):
    kind, inner = unpack(item)
    if kind in ("module", "trait"):
        children(inner["items"], path, seen)
    elif kind == "enum":
        children(inner["variants"], path, seen)
    elif kind == "union":
        children(inner["fields"], path, seen)
    elif kind in ("struct", "variant"):
        shape = inner["kind"]
        if isinstance(shape, dict):  # A string ("unit", "plain") has no field.
            if "plain" in shape:
                children(shape["plain"]["fields"], path, seen)
            elif "struct" in shape:
                children(shape["struct"]["fields"], path, seen)
            else:
                children(shape["tuple"], path, seen)
    if kind not in ("struct", "enum", "union"):
        return
    for id in inner["impls"]:
        impl = index[str(id)]["inner"]["impl"]
        if impl["is_synthetic"] or impl["blanket_impl"]:  # Not written in the crate.
            continue
        trait = impl["trait"]
        if trait is None:
            children(impl["items"], path, seen)
        else:
            name = trait["path"].split("::")[-1]
            args = json.dumps(plain(trait["args"]), sort_keys=True)
            print(f"{path}: impl {name} {args}")


walk(doc["root"], "poli_page", frozenset())
PY
}

check_public_symbols() {
    local tags this last released current removed


    tags="$(git ls-remote --tags "$SDK_REMOTE")" || fail "cannot list the tags of $SDK_REMOTE"
    # The last release: the stable tag just before this version, in version order.
    this="v${version%%-*}"
    last="$(
        {
            sed -n 's|.*refs/tags/\(v[0-9]*\.[0-9]*\.[0-9]*\)$|\1|p' <<<"$tags"
            echo "$this"
        } | sort -u -V | awk -v this="$this" '$0 == this { print previous } { previous = $0 }'
    )"
    if [ -z "$last" ]; then
        echo "no release before v$version: no public symbol to compare"
        return 0
    fi
    [[ "$last" =~ ^v([0-9]+)\. ]]
    if [ "$release_major" -gt "${BASH_REMATCH[1]}" ]; then
        echo "v$version is a new major since $last: it may remove public symbols"
        return 0
    fi

    {
        git init -q "$WORK/release" &&
            git -C "$WORK/release" fetch -q --depth=1 "$SDK_REMOTE" "refs/tags/$last" &&
            git -C "$WORK/release" checkout -q --force FETCH_HEAD
    } || fail "cannot read the release $last of $SDK_REMOTE"
    released="$(public_symbols "$WORK/release" released)" || fail "cannot list the public symbols of $last"
    current="$(public_symbols "$REPO_ROOT" current)" || fail "cannot list the public symbols of v$version"

    removed="$(LC_ALL=C comm -23 <(echo "$released") <(echo "$current"))"
    if [ -n "$removed" ]; then
        fail "release v$version removes public symbols of $last, which takes a major bump:
$(sed 's/^/  /' <<<"$removed")"
    fi
    echo "no public symbol removed since $last"
}

[ "$#" -eq 0 ] || check_contract
check_public_symbols
