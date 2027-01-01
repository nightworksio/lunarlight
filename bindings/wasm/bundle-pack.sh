#!/usr/bin/env bash
# Packs one of the packages bundle.sh builds, @nightworksio/lunarlight-<bundle>,
# from the directory bundle.sh wrote, into the tarball a release attaches
# and an application installs by its address. The bundle is `auth` or
# `web`, or `wasm` for the module alone, which npm.sh writes and npm takes,
# and the package of one is never packed as another.
#
#   bundle-pack.sh <bundle> <directory> [<version>]
#
# It checks that the directory holds the package of that name, at
# <version> where one is given, that it needs no other package and runs
# nothing when it is installed, that it carries both licences and the
# notices, and that SHA256SUMS names every other file it holds and each
# one's sum. Then it packs it with npm into
# target/lunarlight-<bundle>-pack/ and prints the tarball's path. Its
# SHA-256 and npm integrity are written beside it.
#
# release.sh runs it on what bundle.sh built from the release's tag, in the
# job of release.yml that attests the tarball.
set -euo pipefail

cd "$(dirname "$0")/../.."

usage="usage: bundle-pack.sh <auth|web|wasm> <directory> [<version>]"
bundle="${1:-}"

fail() {
  echo "${bundle:-bundle}-pack: $*" >&2
  exit 1
}

case "$bundle" in
  auth | web | wasm) ;;
  *)
    bundle=""
    fail "$usage"
    ;;
esac
[[ $# -ge 2 && $# -le 3 ]] || fail "$usage"
package="$2"
version="${3:-}"
name="@nightworksio/lunarlight-${bundle}"
[[ -d "$package" ]] || fail "there is no directory ${package}"
if [[ -n "$version" && ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
  fail "\"${version}\" is no version X.Y.Z"
fi

node - "$package/package.json" "$name" "$version" <<'EOF' || fail "the package is not ${name}${version:+ at ${version}} as it is shipped"
const [file, name, version] = process.argv.slice(2);
const manifest = JSON.parse(require('node:fs').readFileSync(file, 'utf8'));
if (manifest.name !== name) throw new Error(`the directory holds ${manifest.name}, not ${name}`);
if (version !== '' && manifest.version !== version) throw new Error(`the directory holds version ${manifest.version}, not ${version}`);
for (const field of ['dependencies', 'optionalDependencies', 'peerDependencies']) {
  if (manifest[field] && Object.keys(manifest[field]).length > 0) throw new Error(`the package has ${field}: it is meant to need nothing`);
}
if (manifest.scripts && Object.keys(manifest.scripts).length > 0) throw new Error('the package has scripts: nothing may run when it is installed');
EOF

# What its licence asks to be passed on (ADR-0004).
for carried in LICENSE-APACHE LICENSE-MIT NOTICE.md NOTICE-THIRD-PARTY.txt; do
  [[ -s "$package/$carried" ]] || fail "the package holds no ${carried}"
done

# Every file but SHA256SUMS named in it, each with its sum, and nothing
# named that is not there.
node - "$package" <<'EOF' || fail "SHA256SUMS is not the package's"
const { createHash } = require('node:crypto');
const { existsSync, readFileSync, readdirSync, statSync } = require('node:fs');
const { join, relative, sep } = require('node:path');
const root = process.argv[2];
if (!existsSync(join(root, 'SHA256SUMS'))) throw new Error('the package holds no SHA256SUMS');
const walk = (dir) => readdirSync(dir).flatMap((entry) => (statSync(join(dir, entry)).isDirectory() ? walk(join(dir, entry)) : [join(dir, entry)]));
const files = walk(root).map((file) => relative(root, file).split(sep).join('/')).filter((file) => file !== 'SHA256SUMS').sort();
const sums = new Map(readFileSync(join(root, 'SHA256SUMS'), 'utf8').trim().split('\n').map((line) => {
  const match = /^([0-9a-f]{64}) {2}(.+)$/.exec(line);
  if (!match) throw new Error(`SHA256SUMS: "${line}" is no line of a sum and a file`);
  return [match[2], match[1]];
}));
const unnamed = files.filter((file) => !sums.has(file));
const missing = [...sums.keys()].filter((file) => !files.includes(file));
if (unnamed.length > 0) throw new Error(`SHA256SUMS does not name ${unnamed.join(', ')}`);
if (missing.length > 0) throw new Error(`SHA256SUMS names ${missing.join(', ')}, which the package does not hold`);
const wrong = files.filter((file) => createHash('sha256').update(readFileSync(join(root, file))).digest('hex') !== sums.get(file));
if (wrong.length > 0) throw new Error(`the sum of ${wrong.join(', ')} is not the one SHA256SUMS names`);
console.error(`SHA256SUMS: ${files.length} files, every sum as named`);
EOF

out="target/lunarlight-${bundle}-pack"
rm -rf "$out"
mkdir -p "$out"
# npm reads "folder/name" as a repository on GitHub: the path it is given is absolute.
source="$(cd "$package" && pwd)"
packed="$(cd "$out" && npm pack "$source" --ignore-scripts --json --pack-destination .)"
tarball="$out/$(node -e 'const [p] = JSON.parse(process.argv[1]); process.stdout.write(p.filename)' "$packed")"
integrity="$(node -e 'const [p] = JSON.parse(process.argv[1]); process.stdout.write(p.integrity)' "$packed")"
[[ -f "$tarball" ]] || fail "npm pack wrote no ${tarball}"
sha="$(node -e 'process.stdout.write(require("node:crypto").createHash("sha256").update(require("node:fs").readFileSync(process.argv[1])).digest("hex"))' "$tarball")"
printf '%s  %s\n' "$sha" "$(basename "$tarball")" >"$tarball.sha256"
printf '%s\n' "$integrity" >"$tarball.integrity"
echo "packed ${name} from ${package}: sha256 ${sha}, integrity ${integrity}" >&2
echo "$tarball"
