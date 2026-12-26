#!/usr/bin/env bash
# Analyze only the checkout that produced the LCOV recording.
set -euo pipefail
out=target/coverage
# CI uploads this directory even if the new run fails before collecting data.
if [[ -e "$out" || -L "$out" ]]; then
    previous=$(mktemp -d target/coverage-previous.XXXXXXXX)
    mv -- "$out" "$previous/report"
fi
mkdir -p "$out"
inputs=(rust std tools Cargo.lock Cargo.toml rust-toolchain.toml)
git diff --exit-code HEAD -- "${inputs[@]}"
test -z "$(git ls-files --others --exclude-standard -- "${inputs[@]}")"
git rev-parse HEAD > "$out/revision"
git ls-files -z -- "${inputs[@]}" | xargs -0 sha256sum > "$out/sources.sha256"
tool=$(mktemp -d)
trap 'rm -rf -- "$tool"' EXIT
curl -fsSL https://codeload.github.com/unclebob/crapper/tar.gz/6fd92c4c9bcc56efb64a2f8743d5a2993bcfd42d -o "$tool/tool.tar.gz"
echo "b132c09e2902da8e433e6b372cdfc84a6af61a79a32b52e148f3bfdef8eaa77d  $tool/tool.tar.gz" | sha256sum -c -
tar -xf "$tool/tool.tar.gz" --strip-components=1 -C "$tool"
patch -d "$tool" -p1 < tools/crapper-grammars.patch
with_analyzer() {
    PYTHONPATH="$tool/src" uv run --no-project --python 3.13 \
        --with tree-sitter==0.26.0 --with tree-sitter-rust==0.24.2 \
        --with tree-sitter-typescript==0.23.2 --with tree-sitter-python==0.25.0 \
        python "$@"
}
with_analyzer tools/test_quality.py
cargo llvm-cov --version | tee "$out/collector.txt" | grep -Fx 'cargo-llvm-cov 0.9.4'
# The parser-only fallback and the archive implementation are mutually exclusive.
cargo llvm-cov clean --workspace
cargo llvm-cov --locked -p galadril-ontology --no-default-features --features parser --no-report
cargo llvm-cov --workspace --locked --all-features --no-report
cargo llvm-cov report --lcov --no-default-ignore-filename-regex --output-path "$tool/raw.info"
sha256sum < "$tool/raw.info" > "$out/raw.sha256"
sha256sum --quiet -c "$out/sources.sha256"
status=0
with_analyzer tools/quality.py "$tool/raw.info" "$out" || status=$?
[[ "$status" == 0 || "$status" == 2 ]] || exit "$status"
test "$(git rev-parse HEAD)" = "$(cat "$out/revision")"
sha256sum --quiet -c "$out/sources.sha256"
grep -Eq '^SF:rust/src/authorization/kernel.rs$' "$out/lcov.info"
grep -Eq '^DA:[0-9]+,[1-9]' "$out/lcov.info"
sha256sum "$out/lcov.info" > "$out/lcov.sha256"
test -s "$tool/.metrics/crap.edn"
mkdir -p .metrics
cp "$tool/.metrics/crap.edn" .metrics/
cp "$tool/.metrics/crap.edn" "$out/"
sha256sum "$out/crap.edn" > "$out/crap.sha256"
if [[ "$status" == 2 && "${1:-}" == --annotate ]]; then
    echo "::warning::CRAP exceeds 30. Review the function report."
else
    exit "$status"
fi
