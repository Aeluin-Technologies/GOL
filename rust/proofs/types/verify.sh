#!/usr/bin/env bash
# Verify local set and interval implications and reject missing premises.
set -euo pipefail

cd "$(dirname "$0")"
verifier="${VERUS_BIN:-verus}"
version="$("$verifier" --version)"
[[ "$version" == *0.2026.10.04.426d8b0* ]] || exit 1
work="$(mktemp -d "${TMPDIR:-/tmp}/gol-types.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
"$verifier" family.rs --no-cheating | tee "$work/positive"
grep -Fxq 'verification results:: 3 verified, 0 errors' "$work/positive"

for premise in 'c <=' 'else { b }) <= d' 'source.subset_of' 'branch.subset_of' 'joint.subset_of'; do
    case "$premise" in
        source*) claim='target.contains(tag)' ;;
        branch*|joint*) claim='history.contains(guard)' ;;
        *) claim='c <= x <= d' ;;
    esac
    awk -v needle="$premise" 'index($0,needle) && !index($0,"c <= x <= d") { n++; next } { print } END { if (n != 1) exit 1 }' family.rs > "$work/missing.rs"
    if "$verifier" "$work/missing.rs" --no-cheating > "$work/report" 2>&1; then
        echo "Unexpected success without $premise" >&2
        exit 1
    fi
    if ! grep -Fxq 'verification results:: 2 verified, 1 errors' "$work/report" ||
       ! grep -Fxq 'error: postcondition not satisfied' "$work/report" ||
       ! grep -Fq "$claim" "$work/report"; then
        cat "$work/report" >&2
        exit 1
    fi
    echo "Expected failure without $premise"
done
