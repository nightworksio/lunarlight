"""site.json is written from the sources and each of its rules holds
(site_json.py): python3 -m unittest discover .github/scripts

The line itself is read once, and each test breaks one rule in a copy of
what was read, or of what was written, and is answered with the problem."""
import copy
import importlib.util
import json
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("site_json", HERE / "site_json.py")
site_json = importlib.util.module_from_spec(spec)
spec.loader.exec_module(site_json)

ROOT = HERE.parents[1]
SOURCES = site_json.load(ROOT)
SITE, PROBLEMS = site_json.build(copy.deepcopy(SOURCES))
SCHEMA = json.loads((ROOT / site_json.SCHEMA).read_text())


def module(site: dict, name: str) -> dict:
    return next(m for m in site["modules"] if m["name"] == name)


class TheLine(unittest.TestCase):
    """What the line's sources write."""

    def test_the_line_has_no_problem(self):
        self.assertEqual(list(PROBLEMS), [])
        self.assertEqual(site_json.check(SITE, ROOT), [])

    def test_every_module_the_table_places_is_written(self):
        placed = {r["crate"] for r in SOURCES["rows"]
                  if r["layer"] in SOURCES["arch"]["kit"] + SOURCES["arch"]["framework"] + [site_json.TOOLS]}
        self.assertEqual({m["crate"] for m in SITE["modules"]}, placed)

    def test_an_example_is_the_text_of_its_lines(self):
        example = module(SITE, "webhook")["examples"]["rust"][0]
        path, lines = example["from"].split("#")
        first, last = (int(n) for n in lines[1:].split("-L"))
        source = (ROOT / path).read_text().splitlines()
        self.assertEqual(example["code"], "".join(line + "\n" for line in source[first - 1:last]))

    def test_no_module_is_called_a_host(self):
        self.assertNotIn("host", {m["role"] for m in SITE["modules"]})
        self.assertEqual(module(SITE, "check")["role"], "tool")
        self.assertEqual(module(SITE, "moth-derive")["role"], "macro")
        self.assertEqual(module(SITE, "moth-tokio")["role"], "runtime-glue")

    def test_what_nobody_has_written_is_listed_and_fails_nothing(self):
        src = copy.deepcopy(SOURCES)
        src["vocabulary"]["layers"].pop("engines")
        src["pages"][".docs/components/secrets.md"] = src["pages"][".docs/components/secrets.md"].replace("goal: Keep secrets secret\n", "")
        site, problems = site_json.build(src)
        self.assertEqual(list(problems), [])
        self.assertTrue(any("layer engines has no `says`" in n for n in problems.notes))
        self.assertTrue(any("area secrets has no `goal`" in n for n in problems.notes))
        self.assertTrue(any("module ip has no `plain`" in n for n in problems.notes))
        codeless = next(n for n in problems.notes if "no example in Rust or Go" in n)
        self.assertIn(" cbor ", f"{codeless} ")
        self.assertNotIn(" secret ", f"{codeless} ")
        self.assertNotIn("says", next(layer for layer in site["layers"] if layer["id"] == "engines"))


class TheSources(unittest.TestCase):
    """Each rule of the sources, broken."""

    def problems(self, change) -> list[str]:
        src = copy.deepcopy(SOURCES)
        for manifest in src["manifests"].values():
            manifest.pop("data", None)
        change(src)
        return list(site_json.build(src)[1])

    def assertProblem(self, change, said: str):
        found = self.problems(change)
        self.assertTrue(any(said in p for p in found), found)

    def test_a_module_without_a_description(self):
        def change(src):
            manifest = src["manifests"]["lunarlight-webhook"]
            manifest["text"] = "\n".join(l for l in manifest["text"].splitlines() if not l.startswith("description"))
        self.assertProblem(change, "webhook: its manifest has no description")

    def test_a_module_without_a_section_of_its_own(self):
        page = ".docs/components/webhooks.md"
        self.assertProblem(lambda src: src["pages"].__setitem__(page, src["pages"][page].replace("## `webhook`", "## Verifying")),
                           "webhook: no area page has a section of its own")

    def test_a_moth_crate_without_its_page(self):
        def change(src):
            manifest = src["manifests"]["lunarlight-moth-sql"]
            manifest["text"] = manifest["text"].replace('docs = ".docs/moth/sql.md"', "")
        self.assertProblem(change, "moth-sql: no area page has a section of its own")

    def test_a_page_that_is_not_there(self):
        def change(src):
            manifest = src["manifests"]["lunarlight-moth-sql"]
            manifest["text"] = manifest["text"].replace(".docs/moth/sql.md", ".docs/moth/gone.md")
        self.assertProblem(change, "moth-sql: its docs .docs/moth/gone.md are no page")

    def test_an_anchor_that_is_not_there(self):
        def change(src):
            manifest = src["manifests"]["lunarlight-moth-spin"]
            manifest["text"] = manifest["text"].replace("#spin", "#nowhere")
        self.assertProblem(change, "moth-spin: .docs/moth/hosts.md has no section #nowhere")

    def test_a_row_without_a_crate(self):
        self.assertProblem(lambda src: src["manifests"].pop("lunarlight-redact"),
                           "redact: the arch table places lunarlight-redact, which has no manifest")

    def test_rows_read_wrong(self):
        def change(src):
            next(r for r in src["rows"] if r["crate"] == "lunarlight-webhook")["rank"] = 3
        self.assertProblem(change, "webhook: the rows read as")

    def test_a_host_without_offers(self):
        self.assertProblem(lambda src: src["hosts"].pop(0), "lunarlight-moth-tokio: a host of the arch table with no offers")

    def test_offers_for_a_crate_that_is_no_host(self):
        self.assertProblem(lambda src: src["hosts"].append(dict(src["hosts"][0], crate="lunarlight-moth-cli")),
                           "lunarlight-moth-cli: offers in")

    def test_an_offer_of_a_module_the_host_does_not_depend_on(self):
        def change(src):
            src["hosts"][0]["offers"]["sql"]["modules"] = ["store-d1"]
        self.assertProblem(change, "lunarlight-moth-tokio/sql: offers store-d1, which it does not depend on")

    def test_a_page_with_no_section(self):
        self.assertProblem(lambda src: src["pages"].__setitem__(".docs/layout.md", src["pages"][".docs/layout.md"].replace("section: contribute\n", "")),
                           ".docs/layout.md: no `section`")

    def test_an_area_with_no_name(self):
        page = site_json.MOTH_AREA
        self.assertProblem(lambda src: src["pages"].__setitem__(page, src["pages"][page].replace("name: Moth\n", "")),
                           "an area page with no name and no title")

    def test_a_tag_that_is_not_the_version(self):
        src = copy.deepcopy(SOURCES)
        problems = site_json.build(src, tag="v9.9.9")[1]
        self.assertTrue(any("the tag v9.9.9 is not" in p for p in problems), list(problems))

    def test_a_release_names_a_registry_it_does_not_publish_to(self):
        src = copy.deepcopy(SOURCES)
        src["release_registries"] = {"pypi"}
        tag = f"v{src['version']}"
        self.assertTrue(any("registry crates: release.yml does not publish to it" in p
                            for p in site_json.build(copy.deepcopy(src), tag=tag)[1]))
        preview = site_json.build(src)[1]
        self.assertFalse(any("registry crates" in p for p in preview))
        self.assertTrue(any("registry crates" in n for n in preview.notes))


class TheFiles(unittest.TestCase):
    """What a release attaches, by its names."""

    def test_each_file_is_named_and_hashed(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = pathlib.Path(directory)
            for name in ("php_lunarlight-v0.1.0_php8.4-x86_64-linux-glibc-zts.zip", "lunarlight-wasm-v0.1.0.tar.gz",
                         "CLunarlight.xcframework.zip", "lunarlight-v0.1.0.spdx.json", "lunarlight-docs-v0.1.0.tar.gz", "site.json"):
                (folder / name).write_bytes(b"x")
            problems = site_json.Problems()
            files = site_json.release_files(folder, problems)
        self.assertEqual(list(problems), [])
        self.assertEqual({(f["kind"], f["for"]) for f in files},
                         {("php-ext", "php8.4-x86_64-linux-glibc-zts"), ("wasm", "any"), ("swift", "apple"),
                          ("sbom", "any"), ("docs", "any")})
        self.assertEqual(files[0]["sha256"], "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881")

    def test_a_file_no_kind_names(self):
        with tempfile.TemporaryDirectory() as directory:
            (pathlib.Path(directory) / "notes.txt").write_text("x")
            problems = site_json.Problems()
            site_json.release_files(pathlib.Path(directory), problems)
        self.assertEqual(list(problems), ["notes.txt: a file the release attaches that no kind names"])

    def test_breaking_changes_by_their_scope(self):
        log = ("feat(webhook)!: Keys replace the key\n\n\0"
               "fix(redact): a pattern\n\nBREAKING CHANGE: patterns are compiled once\n\0"
               "feat(ci)!: a step\n\n\0"
               "docs(webhook): words\n\n\0")
        self.assertEqual(site_json.breaking(log, {"webhook", "redact"}),
                         [{"module": "webhook", "text": "Keys replace the key"},
                          {"module": "redact", "text": "patterns are compiled once"}])


class TheTests(unittest.TestCase):
    """Which examples are cut from a test."""

    def test_by_path(self):
        for path in ("crates/a/tests/b.rs", "crates/a/src/b/tests.rs", "packages/go/a/a_test.go",
                     "bindings/php/tests/AThing.php", "packages/php/x/BTest.php", "packages/ts/a/test/b.test.ts",
                     "packages/python/a/test_b.py", "packages/swift/tests/ATests.swift"):
            self.assertTrue(site_json.is_test(path, [], 1, 1), path)
        for path in ("crates/a/src/lib.rs", "crates/a/examples/b.rs", "packages/ts/a/src/b.ts"):
            self.assertFalse(site_json.is_test(path, [], 1, 1), path)

    def test_a_cfg_test_module(self):
        lines = ["pub fn a() {}", "", "#[cfg(test)]", "mod tests {", "    #[test]", "    fn b() {", "    }", "}", "fn c() {}"]
        self.assertTrue(site_json.is_test("crates/a/src/lib.rs", lines, 6, 7))
        self.assertFalse(site_json.is_test("crates/a/src/lib.rs", lines, 1, 1))
        self.assertFalse(site_json.is_test("crates/a/src/lib.rs", lines, 9, 9))


class TheSchema(unittest.TestCase):
    """The check of the shape, each rule broken."""

    def refused(self, change) -> bool:
        site = copy.deepcopy(SITE)
        change(site)
        return bool(site_json.validate(site, SCHEMA))

    def test_each_break_is_refused(self):
        cases = {
            "no description": lambda s: module(s, "webhook").pop("description"),
            "no docs": lambda s: module(s, "webhook").pop("docs"),
            "no area": lambda s: module(s, "webhook").pop("area"),
            "no layer": lambda s: module(s, "webhook").pop("layer"),
            "a host's role": lambda s: module(s, "check").__setitem__("role", "host"),
            "an adapter of nothing": lambda s: module(s, "store-d1").pop("adapterOf"),
            "a core crate that adapts": lambda s: module(s, "webhook").__setitem__("adapterOf", "http"),
            "a field it does not have": lambda s: module(s, "webhook").__setitem__("usedBy", []),
            "words as a note": lambda s: s["hosts"][0]["offers"]["data"].__setitem__("note", "not for sign-in"),
            "an offer left out": lambda s: s["hosts"][0]["offers"].pop("signIn"),
            "has in words": lambda s: s["hosts"][0]["offers"]["sql"].__setitem__("has", "yes"),
            "a preview with a tag": lambda s: s["release"].__setitem__("tag", "v0.0.0"),
            "a release with none": lambda s: s["release"].__setitem__("channel", "release"),
            "a file of no kind": lambda s: s["release"]["files"].append({"name": "a.zip", "kind": "zip", "for": "any", "sha256": "0" * 64}),
            "an example without its test flag": lambda s: module(s, "webhook")["examples"]["rust"][0].pop("test"),
            "an example without its text": lambda s: module(s, "webhook")["examples"]["rust"][0].pop("code"),
            "an install as one string": lambda s: s["languages"][0]["carriers"][0].__setitem__("install", "cargo add"),
            "an install line without {each}": lambda s: s["languages"][0]["carriers"][0]["install"].__setitem__("line", "cargo add"),
            "a registry without its probe": lambda s: s["registries"][0].pop("probe"),
            "a page of no section": lambda s: s["pages"][0].__setitem__("section", "blog"),
            "a date that is none": lambda s: s["release"].__setitem__("date", "yesterday"),
            "a rank as a word": lambda s: module(s, "webhook").__setitem__("rank", "0"),
            "a rank as a truth": lambda s: module(s, "webhook").__setitem__("rank", True),
            "another schema": lambda s: s.__setitem__("schema", 2),
        }
        for name, change in cases.items():
            with self.subTest(name):
                self.assertTrue(self.refused(change))

    def test_a_keyword_the_check_does_not_know(self):
        with self.assertRaises(ValueError):
            site_json.validate({}, {"oneOf": []})


class TheCommand(unittest.TestCase):
    """Where `write` writes: where its callers do, and nowhere else."""

    def test_the_file_is_written_inside_the_repository_or_a_temporary_directory(self):
        with tempfile.TemporaryDirectory() as directory:
            self.assertIsNotNone(site_json.written_to(f"{directory}/site.json"))
        self.assertIsNotNone(site_json.written_to(str(ROOT / "target/site.json")))
        self.assertIsNotNone(site_json.written_to(f"{tempfile.gettempdir()}/site.json"))

    def test_a_file_anywhere_else_is_refused_before_anything_is_read(self):
        for path in ("/etc/site.json", str(ROOT / "../site.json"), f"{tempfile.gettempdir()}/../site.json",
                     str(ROOT)):
            with self.subTest(path=path):
                self.assertIsNone(site_json.written_to(path))
        self.assertEqual(site_json.main(["write", "/etc/site.json"]), 2)


class TheReferences(unittest.TestCase):
    """What the schema cannot say, each broken."""

    def said(self, change) -> list[str]:
        site = copy.deepcopy(SITE)
        change(site)
        return site_json.references(site)

    def assertSaid(self, change, said: str):
        found = self.said(change)
        self.assertTrue(any(said in f for f in found), found)

    def test_each_break_is_found(self):
        cases = {
            "webhook: no module nothing": lambda s: module(s, "webhook")["needs"].append("nothing"),
            "secret needs webhook, which does not stand below it": lambda s: module(s, "secret")["needs"].append("webhook"),
            "webhook: no area nowhere": lambda s: module(s, "webhook").__setitem__("area", "nowhere"),
            "webhook: no layer nowhere": lambda s: module(s, "webhook").__setitem__("layer", "nowhere"),
            "area money holds no module": lambda s: [m.__setitem__("area", "secrets") for m in s["modules"] if m["area"] == "money"],
            "webhook: go has no carrier wheel": lambda s: module(s, "webhook")["languages"]["go"][0].__setitem__("carrier", "wheel"),
            "is published to npm, not pypi": lambda s: module(s, "webhook")["languages"]["ts"][0].__setitem__("registry", "pypi"),
            "an example in swift, which does not carry it": lambda s: module(s, "glob")["examples"].__setitem__("swift", [{"from": "a#L1-L1", "code": "a\n", "test": False}]),
            "says nothing of signIn": lambda s: s["hosts"][0]["offers"].pop("signIn"),
            "no note gone": lambda s: s["hosts"][0]["offers"]["data"].__setitem__("note", "gone"),
            "no platform moon": lambda s: s["hosts"][0]["offers"]["data"].__setitem__("platform", ["moon"]),
            "no page .docs/nowhere.md": lambda s: module(s, "webhook").__setitem__("docs", ".docs/nowhere.md"),
            "a breaking change: no module gone": lambda s: s["release"]["breaking"].append({"module": "gone", "text": "x"}),
            "modules: webhook is listed twice": lambda s: s["modules"].append(module(s, "webhook")),
            "wasm/module: no registry moon": lambda s: next(l for l in s["languages"] if l["id"] == "wasm")["carriers"][0].__setitem__("registry", "moon"),
        }
        for said, change in cases.items():
            with self.subTest(said):
                self.assertSaid(change, said)


if __name__ == "__main__":
    unittest.main()
