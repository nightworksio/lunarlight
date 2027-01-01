"""Each published crate says what crates.io and docs.rs ask of it:
python3 -m unittest discover .github/scripts

crates.io finds a crate by its keywords and its categories, and passes over
a category it does not know with a warning nobody reads. docs.rs documents
one target alone unless the manifest names others
(https://docs.rs/about/metadata), so a crate whose code is for WebAssembly
would show an empty page."""
import pathlib
import re
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
# What crates.io takes: five of each, and a keyword of twenty characters.
MOST = 5
KEYWORD = re.compile(r"[A-Za-z0-9][A-Za-z0-9_+-]{0,19}", re.ASCII)
# The categories of crates.io that the crates are in, as its list spells
# them (src/boot/categories.toml of rust-lang/crates.io).
CATEGORIES = {
    "accessibility", "algorithms", "api-bindings", "artificial-intelligence", "asynchronous", "authentication",
    "caching", "command-line-interface", "command-line-utilities", "compression", "concurrency", "config",
    "cryptography", "database", "date-and-time", "development-tools", "development-tools::build-utils",
    "development-tools::debugging", "development-tools::procedural-macro-helpers", "development-tools::profiling",
    "development-tools::testing", "email", "encoding", "filesystem", "finance", "gui", "internationalization",
    "localization", "mathematics", "multimedia::video", "network-programming", "os", "parser-implementations",
    "parsing", "rust-patterns", "security", "text-processing", "value-formatting", "wasm", "web-programming",
    "web-programming::http-client", "web-programming::http-server", "web-programming::websocket",
}
# The target docs.rs is told of, by what a manifest writes of the platform a
# dependency is for.
TARGETS = {
    'cfg(all(target_family = "wasm", target_os = "unknown"))': "wasm32-unknown-unknown",
    'cfg(all(target_os = "wasi", target_env = "p2"))': "wasm32-wasip2",
    'cfg(all(target_arch = "wasm32", target_os = "wasi"))': "wasm32-wasip1",
}


def published(root: pathlib.Path = ROOT) -> dict[str, dict]:
    """The manifest of each crate a release publishes, by its name."""
    read = [tomllib.loads(path.read_text()) for under in ("crates", "standalone")
            for path in sorted((root / under).glob("*/Cargo.toml"))]
    return {manifest["package"]["name"]: manifest for manifest in read
            if manifest["package"].get("publish") is not False}


def lacks(manifest: dict) -> list[str]:
    """What is wrong with what a manifest tells crates.io and docs.rs."""
    package = manifest["package"]
    found = []
    for field in ("keywords", "categories"):
        said = package.get(field, [])
        if not 1 <= len(said) <= MOST or len(set(said)) != len(said):
            found.append(f"{field}: one to {MOST}, each once")
    found += [f"keywords: crates.io refuses {word}" for word in package.get("keywords", [])
              if not KEYWORD.fullmatch(word)]
    found += [f"categories: {slug} is not in the list" for slug in package.get("categories", [])
              if slug not in CATEGORIES]
    docs = package.get("metadata", {}).get("docs", {}).get("rs", {})
    if docs.get("all-features") is not True:
        found.append("docs.rs: all-features is not on")
    wanted = {TARGETS[platform] for platform, table in manifest.get("target", {}).items()
              if platform in TARGETS and "dependencies" in table}
    found += [f"docs.rs: targets lacks {target}" for target in sorted(wanted - set(docs.get("targets", [])))]
    return found


class Manifests(unittest.TestCase):
    maxDiff = None

    def test_every_published_crate_says_how_it_is_found_and_documented(self):
        crates = published()
        self.assertIn("lunarlight-egress-fastly", crates)
        self.assertNotIn("lunarlight-arch", crates)
        self.assertEqual({name: wrong for name, manifest in crates.items() if (wrong := lacks(manifest))}, {})

    def test_a_manifest_that_says_nothing_is_told_all_it_lacks(self):
        self.assertEqual(lacks({"package": {}}), ["keywords: one to 5, each once", "categories: one to 5, each once",
                                                  "docs.rs: all-features is not on"])

    def test_a_manifest_is_held_to_what_each_registry_takes(self):
        platform = 'cfg(all(target_os = "wasi", target_env = "p2"))'

        def manifest(**changed) -> dict:
            package = {"keywords": ["a"], "categories": ["os"], "metadata": {"docs": {"rs": {"all-features": True}}}}
            return {"package": package | changed}

        self.assertEqual(lacks(manifest()), [])
        self.assertEqual(lacks(manifest(keywords=["a" * 20, "b_c", "d-e", "f+", "9"])), [])
        for keywords in ([], ["a", "a"], list("abcdef")):
            self.assertEqual(lacks(manifest(keywords=keywords)), ["keywords: one to 5, each once"])
        for word in ("a" * 21, "-a", "a b", ""):
            self.assertEqual(lacks(manifest(keywords=[word])), [f"keywords: crates.io refuses {word}"])
        self.assertEqual(lacks(manifest(categories=["oss"])), ["categories: oss is not in the list"])
        for_wasi = manifest() | {"target": {platform: {"dependencies": {}}}}
        self.assertEqual(lacks(for_wasi), ["docs.rs: targets lacks wasm32-wasip2"])
        for_wasi["package"]["metadata"]["docs"]["rs"]["targets"] = ["wasm32-wasip2"]
        self.assertEqual(lacks(for_wasi), [])
        tested = manifest() | {"target": {platform: {"dev-dependencies": {}}, "cfg(unix)": {"dependencies": {}}}}
        self.assertEqual(lacks(tested), [])


if __name__ == "__main__":
    unittest.main()
