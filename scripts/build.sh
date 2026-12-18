#!/usr/bin/env sh
# Builds the plugin into dist/<id>/ (the package folder, with its test cases) and dist/<id>.zip
# (the same without tests: the file you install and attach to a release). <id> is plugin.json's
# "id" and the component is plugin.json's "runtime.module".
# Needs: rustup (it reads rust-toolchain.toml) and wasm-tools (cargo install wasm-tools).
set -eu
cd "$(dirname "$0")/.."

id=$(sed -n 's/^  "id": *"\([^"]*\)".*/\1/p' plugin.json)
module=$(sed -n 's/^    "module": *"\([^"]*\)".*/\1/p' plugin.json)
if [ -z "$id" ] || [ -z "$module" ]; then
  echo 'plugin.json has no "id" or "runtime.module" line' >&2
  exit 1
fi

cargo build --release --target wasm32-unknown-unknown
rm -rf "dist/$id" "dist/$id.zip"
mkdir -p "dist/$id/tests"
wasm-tools component new target/wasm32-unknown-unknown/release/laser_slicer.wasm -o "dist/$id/$module"
cp plugin.json "dist/$id/"
cp plugin-tests/*.json "dist/$id/tests/"
(cd "dist/$id" && zip -qr "../$id.zip" plugin.json "$module")

if command -v solidcraft-cli >/dev/null 2>&1; then
  solidcraft-cli plugin check "dist/$id"
  solidcraft-cli plugin test "dist/$id" --require-cases
fi

# In GitHub Actions, later steps read the id from PLUGIN_ID.
if [ -n "${GITHUB_ENV:-}" ]; then echo "PLUGIN_ID=$id" >> "$GITHUB_ENV"; fi
echo "Built dist/$id/ and dist/$id.zip"
