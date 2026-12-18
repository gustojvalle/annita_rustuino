#!/usr/bin/env bash
# Builds the website into site/public: the project page, the documentation
# (docs/*.md rendered by site/docgen) and the simulator compiled to
# WebAssembly (it runs entirely in the visitor's browser).
# Deploy by pointing a Vercel project at this `site` folder (no build step
# on Vercel; the built files are committed).
#
# Needs: the Rust wasm32 target and the wasm-bindgen CLI at the exact
# version the wasm crate pins:
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version 0.2.130
# Set WASM_BINDGEN=/path/to/wasm-bindgen to use one not on PATH.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
want="0.2.130"
# Links from the docs to source files point here.
repo_url="${REPO_URL:-https://github.com/gustojvalle/annita_rustuino}"
host="$(rustc +stable -vV | sed -n 's/^host: //p')"
bindgen="${WASM_BINDGEN:-wasm-bindgen}"
have="$("$bindgen" --version 2>/dev/null | awk '{print $2}' || true)"
if [ "$have" != "$want" ]; then
  echo "error: needs wasm-bindgen $want (found: ${have:-none})." >&2
  echo "       cargo install wasm-bindgen-cli --version $want" >&2
  exit 1
fi

echo "Building the simulator for WebAssembly…"
(cd "$root/simulator/wasm" && cargo build --release)

out="$here/public/simulator"
rm -rf "$out"
mkdir -p "$out/pkg"
"$bindgen" --target web --no-typescript --out-dir "$out/pkg" \
  "$root/simulator/wasm/target/wasm32-unknown-unknown/release/annita_sim_wasm.wasm"

python3 "$here/simulator_page.py" "$root/simulator/web/index.html" "$out/index.html"

echo "Rendering the docs…"
(cd "$here/docgen" && cargo run --release -q --target "$host" -- "$root/docs" "$here/public/docs" "$repo_url")
echo "Done: $here/public ($(du -sh "$here/public" | cut -f1))"
