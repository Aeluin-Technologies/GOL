#!/usr/bin/env bash
# Analyze only the checkout that produced the LCOV recording.
set -euo pipefail
out=target/coverage
mkdir -p "$out"
git diff --exit-code HEAD -- rust std Cargo.lock Cargo.toml
git rev-parse HEAD > "$out/revision"
git ls-files -z rust Cargo.toml Cargo.lock | xargs -0 sha256sum > "$out/sources.sha256"
cargo llvm-cov --workspace --locked --all-features --lcov --output-path "$out/lcov.info"
sha256sum --quiet -c "$out/sources.sha256"
grep -Eq '^SF:.*rust/src/authorization/kernel.rs$' "$out/lcov.info"
grep -Eq '^DA:[0-9]+,[1-9]' "$out/lcov.info"
sha256sum "$out/lcov.info" > "$out/lcov.sha256"
tool=$(mktemp -d)
curl -fsSL https://codeload.github.com/unclebob/crapper/tar.gz/6fd92c4c9bcc56efb64a2f8743d5a2993bcfd42d -o "$tool/tool.tar.gz"
echo "b132c09e2902da8e433e6b372cdfc84a6af61a79a32b52e148f3bfdef8eaa77d  $tool/tool.tar.gz" | sha256sum -c -
tar -xf "$tool/tool.tar.gz" --strip-components=1 -C "$tool"
patch -d "$tool" -p1 < tools/crapper-grammars.patch
status=0
PYTHONPATH="$tool/src" uv run --no-project --python 3.13 \
    --with tree-sitter==0.26.0 --with tree-sitter-rust==0.24.2 \
    --with tree-sitter-typescript==0.23.2 --with tree-sitter-python==0.25.0 \
    python -m crapper --use-existing-coverage --threshold 30 rust/src rust/wire/src || status=$?
test -s .metrics/crap.edn
cp .metrics/crap.edn "$out/"
if [[ "$status" == 2 && "${1:-}" == --annotate ]]; then
    echo "::warning::CRAP exceeds 30. Review the function report."
else
    exit "$status"
fi
