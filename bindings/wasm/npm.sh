#!/usr/bin/env bash
# Writes @nightworksio/lunarlight-wasm, the module on npm, from a build of
# it: the files of bindings/wasm/npm, which start it in Node, in a Worker and
# in a browser, the module with its glue, the licences, the notices of its
# crates and the sum of each file. It prints the directory it wrote,
# target/lunarlight-wasm, which bundle-pack.sh packs.
#
# usage: npm.sh <directory build.sh wrote, with NOTICE-THIRD-PARTY.txt> [<version>]
#
# The package is imported in Node once it is whole, so one whose module does
# not start is never packed.
set -euo pipefail

cd "$(dirname "$0")/../.."

built="${1:?usage: npm.sh <directory build.sh wrote> [<version>]}"
version="${2:-}"
out=target/lunarlight-wasm
rm -rf "$out"
mkdir -p "$out"
cp bindings/wasm/npm/* "$out/"
for file in engines.js engines.d.ts engines_bg.wasm NOTICE-THIRD-PARTY.txt; do
  cp "${built}/${file}" "$out/"
done
cp LICENSE-APACHE LICENSE-MIT NOTICE.md "$out/"
if [[ -n "$version" ]]; then
  node - "${out}/package.json" "$version" <<'EOF'
const { readFileSync, writeFileSync } = require('node:fs');
const [file, version] = process.argv.slice(2);
const manifest = { ...JSON.parse(readFileSync(file, 'utf8')), version };
writeFileSync(file, `${JSON.stringify(manifest, null, 2)}\n`);
EOF
fi
(cd "$out" && find . -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort | while IFS= read -r file; do
  shasum -a 256 "$file"
done > ../lunarlight-wasm.sums && mv ../lunarlight-wasm.sums SHA256SUMS)
node --input-type=module - "$(pwd)/${out}/node.js" >&2 <<'EOF'
import { pathToFileURL } from 'node:url';
const module = await import(pathToFileURL(process.argv[2]).href);
const engines = Object.keys(module).filter((name) => name !== 'initSync');
if (engines.length === 0) throw new Error('the module exports no engine');
EOF
echo "$out"
