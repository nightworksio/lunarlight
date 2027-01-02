"""The docs' links resolve and their examples are run code (docs.py):
python3 -m unittest discover .github/scripts"""
import contextlib
import importlib.util
import json
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("docs", HERE / "docs.py")
docs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(docs)

DOCTEST = """//! What it does.
//!
//! ```
//! use acme::Thing;
//!
//! let thing = Thing::new();
//! # let hidden = 1;
//! assert_eq!(thing.answer(), 42);
//! # Ok::<(), acme::Error>(())
//! ```
pub fn answer() {}
"""

# The project `moth new field-notes` writes, as the tokio host's tests
# build it, and the program that writes it: where each block of the
# tutorial is taken from.
PROJECT = "crates/lunarlight-moth-tokio/tests/starter/field-notes/"
PROGRAM = "crates/lunarlight-moth-cli/examples/moth.rs"


class Repository:
    """A repository of a few files, in a directory of its own."""

    def __init__(self, files: dict[str, str]):
        self.directory = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.directory.name)
        for path, text in files.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)

    def __enter__(self) -> pathlib.Path:
        return self.root

    def __exit__(self, *_):
        self.directory.cleanup()


def found(files: dict[str, str]) -> list[str]:
    with Repository(files) as root:
        return docs.findings(root)


class Links(unittest.TestCase):
    def test_a_link_to_a_file_or_a_directory_that_is_there_holds(self):
        self.assertEqual(found({
            "README.md": "[a](.docs/a.md) ![b](.docs/b.svg) [c](.docs) [d][d]\n\n[d]: .docs/a.md\n",
            ".docs/a.md": "# A\n\n[up](../README.md) <img src=\"b.svg\"> [web](https://example.com)\n",
            ".docs/b.svg": "<svg/>",
        }), [])

    def test_a_link_to_nothing_is_found(self):
        self.assertEqual(found({"README.md": "# R\n\nSee [the guide](.docs/guide.md).\n"}),
                         ["README.md:3: .docs/guide.md names no file or directory"])

    def test_html_and_a_srcset_are_read(self):
        self.assertEqual(found({"README.md": '<a href="gone.md">x</a>\n<source srcset="a.svg">\n'}), [
            "README.md:1: gone.md names no file or directory",
            "README.md:2: a.svg names no file or directory",
        ])

    def test_a_link_that_leaves_the_repository_is_found(self):
        self.assertEqual(found({"README.md": "[out](../elsewhere.md)\n"}),
                         ["README.md:1: ../elsewhere.md leaves the repository"])

    def test_code_holds_no_links(self):
        self.assertEqual(found({"README.md": "```md\n[a](gone.md)\n```\n\nA `[b](gone.md)` and ``[c](\ngone.md)``.\n"}),
                         [])

    def test_a_code_span_closes_at_a_run_as_long_within_its_paragraph(self):
        cases = [("a `b` c", "a  c"), ("a ``b ` c`` d", "a  d"), ("a ``b` c", "a ``b` c"),
                 ("`a\nb` c", "\n c"), ("`a\n \nb` c", "`a\n \nb` c"), ("```` ` x", "```` ` x")]
        for text, kept in cases:
            with self.subTest(text=text):
                self.assertEqual(docs.without_code_spans(text), kept)

    def test_a_link_s_target_is_read_with_or_without_angles_and_a_title(self):
        line = '[a](b) ![c]( <d e> "t") [f](g \'u\') [h](<i)> [j](k "[l](m)") [no] (n) [x](y z)'
        self.assertEqual(docs.link_targets(line), ["b", "<d e>", "g", "<i", "k"])

    def test_a_heading_s_text_is_read_without_its_closing_marks(self):
        for line, text in [("# A", "A"), ("  ## B ##  ", "B"), ("###### C #", "C"), ("# ", ""),
                           ("####### D", None), ("    # E", None), ("#F", None)]:
            with self.subTest(line=line):
                self.assertEqual(docs.heading_text(line), text)

    def test_a_marker_says_why_its_block_is_not_run(self):
        for line, why in [("<!-- not run: it is a sketch -->", "it is a sketch"), ("  <!--not run:-->  ", ""),
                          ("<!-- from: a.rs -->", None), ("<!-- not run: open", None)]:
            with self.subTest(line=line):
                self.assertEqual(docs.not_run(line), why)

    def test_an_anchor_is_a_heading_of_the_page_it_names(self):
        page = "# Top\n\n## The `x` crate\n\n## Again\n\n## Again\n\n<a id=\"here\"></a>\n"
        links = "[a](.docs/p.md#the-x-crate) [b](.docs/p.md#again-1) [c](.docs/p.md#here) [d](#local)\n\n# Local\n"
        self.assertEqual(found({"README.md": links, ".docs/p.md": page}), [])

    def test_an_anchor_that_is_no_heading_is_found(self):
        self.assertEqual(found({"README.md": "[a](.docs/p.md#gone)\n", ".docs/p.md": "# There\n"}),
                         ["README.md:1: .docs/p.md#gone names no heading of .docs/p.md"])

    def test_a_single_quoted_attribute_is_read(self):
        self.assertEqual(found({"README.md": "<a href='gone.md'>x</a> <img src='a.svg' srcset='b.svg 2x'>\n"}), [
            "README.md:1: gone.md names no file or directory",
            "README.md:1: a.svg names no file or directory",
            "README.md:1: b.svg names no file or directory",
        ])

    def test_a_single_quoted_anchor_is_an_anchor(self):
        self.assertEqual(found({"README.md": "[a](#here)\n\n<a id='here'></a>\n"}), [])

    def test_the_readmes_of_crates_and_packages_are_read(self):
        self.assertEqual(found({
            "crates/acme/README.md": "[a](gone.md)\n",
            "packages/ts/acme/README.md": "[b](gone.md)\n",
            "packages/ts/acme/node_modules/x/README.md": "[c](gone.md)\n",
            "bindings/c/README.md": "[d](gone.md)\n",
        }), [
            "bindings/c/README.md:1: gone.md names no file or directory",
            "crates/acme/README.md:1: gone.md names no file or directory",
            "packages/ts/acme/README.md:1: gone.md names no file or directory",
        ])

    def test_a_heading_is_its_text_as_github_writes_an_anchor(self):
        self.assertEqual(docs.slug("Install: PHP (PIE)"), "install-php-pie")
        self.assertEqual(docs.slug('<img alt="" src="a.svg"> Why it'), "why-it")
        self.assertEqual(docs.slug("[Moth](moth.md) and `App::new`"), "moth-and-appnew")


class Examples(unittest.TestCase):
    def test_an_example_quoted_from_a_doctest_holds(self):
        page = ("<!-- from: crates/acme/src/lib.rs -->\n\n```rust\nuse acme::Thing;\n\n"
                "let thing = Thing::new();\nassert_eq!(thing.answer(), 42);\n```\n")
        self.assertEqual(found({".docs/components/acme.md": page, "crates/acme/src/lib.rs": DOCTEST}), [])

    def test_a_comment_in_rust_code_is_quoted_as_it_is_written(self):
        source = "/// A helper.\nfn helper() {}\n"
        page = "<!-- from: a.rs -->\n```rust\n/// A helper.\nfn helper() {}\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page, "a.rs": source}), [])

    def test_indentation_is_not_compared(self):
        source = "class T {\n    public function test(): void {\n        $a = new A();\n        $a->go();\n    }\n}\n"
        page = "<!-- from: tests/T.php -->\n```php\n$a = new A();\n$a->go();\n```\n"
        self.assertEqual(found({".docs/start/php.md": page, "tests/T.php": source}), [])

    def test_an_example_that_drifted_is_found(self):
        page = "<!-- from: crates/acme/src/lib.rs -->\n```rust\nlet thing = Thing::old();\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page, "crates/acme/src/lib.rs": DOCTEST}),
                         [".docs/moth/a.md:2: the example is not a run of the lines of crates/acme/src/lib.rs"])

    def test_lines_that_are_not_a_run_are_found(self):
        page = "<!-- from: crates/acme/src/lib.rs -->\n```rust\nuse acme::Thing;\nassert_eq!(thing.answer(), 42);\n```\n"
        self.assertEqual(len(found({".docs/moth/a.md": page, "crates/acme/src/lib.rs": DOCTEST})), 1)

    def test_a_marker_that_names_no_file_is_found(self):
        page = "<!-- from: crates/gone.rs -->\n```rust\nlet a = 1;\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page}), [".docs/moth/a.md:2: crates/gone.rs is no file"])

    def test_an_example_without_a_marker_is_found_where_usage_is_taught(self):
        page = "# A\n\n```ts\nconst a = 1;\n```\n\n```bash\ncargo add acme\n```\n"
        self.assertEqual(found({"README.md": page, ".docs/components/a.md": page, ".docs/spec/a.md": page}), [
            "README.md:3: a ts example names no file it is taken from",
            ".docs/components/a.md:3: a ts example names no file it is taken from",
        ])

    def test_a_marker_holds_only_the_block_after_it(self):
        page = "<!-- from: a.rs -->\n\nSome prose.\n\n```rust\nlet a = 1;\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page, "a.rs": "let a = 1;\n"}),
                         [".docs/moth/a.md:5: a rust example names no file it is taken from"])


    def test_an_info_string_is_read_by_its_first_word(self):
        page = "```rust,ignore\nlet a = 1;\n```\n\n```rs\nlet b = 2;\n```\n\n```ts title=a.ts\nconst c = 3;\n```\n"
        self.assertEqual(found({".docs/moth/a.md": page}), [
            ".docs/moth/a.md:1: a rust example names no file it is taken from",
            ".docs/moth/a.md:5: a rust example names no file it is taken from",
            ".docs/moth/a.md:9: a ts example names no file it is taken from",
        ])

    def test_an_example_of_each_language_a_test_runs_is_held(self):
        for info, name in [("python", "python"), ("py", "python"), ("go", "go"), ("golang", "go"),
                           ("swift", "swift"), ("java", "java")]:
            with self.subTest(info=info):
                block = f"```{info}\nprint(1)\n```\n"
                self.assertEqual(found({".docs/start/a.md": block}),
                                 [f".docs/start/a.md:1: a {name} example names no file it is taken from"])
                marked = f"<!-- from: a.txt -->\n{block}"
                self.assertEqual(found({".docs/start/a.md": marked, "a.txt": "print(1)\n"}), [])
                self.assertEqual(found({".docs/start/a.md": marked, "a.txt": "print(2)\n"}),
                                 [".docs/start/a.md:2: the example is not a run of the lines of a.txt"])

    def test_a_fence_in_a_list_item_is_an_example(self):
        page = "- one:\n\n      ```php\n      $a = 1;\n      ```\n"
        self.assertEqual(found({".docs/start/php.md": page}),
                         [".docs/start/php.md:3: a php example names no file it is taken from"])

    def test_an_example_not_run_says_why(self):
        page = ("<!-- not run: it names your own types -->\n```rust\nlet a = Yours::new();\n```\n\n"
                "<!-- not run: -->\n```rust\nlet b = 1;\n```\n")
        self.assertEqual(found({".docs/moth/a.md": page}),
                         [".docs/moth/a.md:7: an example not run says no reason why"])

    def test_a_crates_readme_is_its_crate_doc(self):
        held = "# acme\n\n```rust\nuse acme::Thing;\n\nlet thing = Thing::new();\n```\n"
        drifted = "# acme\n\n```rust\nlet thing = Thing::old();\n```\n"
        self.assertEqual(found({"crates/acme/README.md": held, "crates/acme/src/lib.rs": DOCTEST}), [])
        self.assertEqual(found({"crates/acme/README.md": drifted, "crates/acme/src/lib.rs": DOCTEST}),
                         ["crates/acme/README.md:3: the example is not a run of the lines of crates/acme/src/lib.rs"])

    def test_a_packages_readme_imports_what_its_packages_export(self):
        files = {
            "packages/ts/acme/package.json": '{"name": "@nightworksio/lunarlight-acme"}',
            "packages/ts/acme/src/index.ts": ("export { Thing, type Kind as Sort } from './thing.ts';\n"
                                              "export * from './more.ts';\nexport * as vendors from './v.ts';\n"),
            "packages/ts/acme/src/more.ts": "export class More {}\nexport function made(): void {}\n",
            "packages/ts/acme/src/extra.ts": "export const EXTRA = 1;\n",
        }
        good = ("```ts\nimport { Thing, type Sort, More, made, vendors } from '@nightworksio/lunarlight-acme';\n"
                "import { EXTRA } from '@nightworksio/lunarlight-acme/extra';\n```\n")
        self.assertEqual(found({**files, "packages/ts/acme/README.md": good}), [])
        bad = ("```ts\nimport {\n    Thing,\n    Gone,\n} from '@nightworksio/lunarlight-acme';\n"
               "import { X } from '@nightworksio/lunarlight-other';\n```\n\n```ts\nthing.go();\n```\n")
        self.assertEqual(found({**files, "packages/ts/acme/README.md": bad}), [
            "packages/ts/acme/README.md:1: @nightworksio/lunarlight-acme exports no Gone",
            "packages/ts/acme/README.md:1: @nightworksio/lunarlight-other is no package of the repository",
            "packages/ts/acme/README.md:9: an example that imports nothing of a package names no file it is taken from",
        ])


# A tsc of a test's own: it keeps what it was handed beside itself, and says
# what the test tells it to, as tsc does, of the first example module.
FAKE_TSC = """#!/usr/bin/env python3
import pathlib, shutil, sys
place = pathlib.Path(sys.argv[sys.argv.index("-p") + 1])
here = pathlib.Path(__file__).parent
shutil.copytree(place, here / "handed")
said = (here / "says").read_text()
first = sorted(p.name for p in place.glob("*.mts"))[0]
print(said.replace("MODULE", first), end="")
sys.exit(2 if said else 0)
"""

PACKAGE = """# acme

```ts
import { Thing } from '@nightworksio/lunarlight-acme';

new Thing().gone();
```

<!-- from: packages/ts/acme/test/thing.test.ts -->

```ts
new Thing();
```

```rust
let not = "checked here";
```
"""


@contextlib.contextmanager
def typed(files: dict[str, str], says: str):
    """What docs.py finds of the examples' types, with a fake tsc saying
    `says`, and the directory it handed tsc, as tsc saw it."""
    with Repository(files) as root:
        tsc = root / "tsc" / "tsc"
        tsc.parent.mkdir()
        tsc.write_text(FAKE_TSC)
        tsc.chmod(0o755)
        (tsc.parent / "says").write_text(says)
        yield docs.type_findings(root, tsc), tsc.parent / "handed"


ACME = {
    "packages/ts/acme/package.json": json.dumps({
        "name": "@nightworksio/lunarlight-acme",
        "exports": {".": "./dist/index.js", "./extra": "./dist/extra.js", "./package.json": "./package.json"},
    }),
    "packages/ts/acme/src/index.ts": "export class Thing {}\n",
    "packages/ts/acme/src/extra.ts": "export const extra = 1;\n",
    "packages/ts/acme/test/thing.test.ts": "new Thing();\n",
    "packages/ts/acme/README.md": PACKAGE,
}


class Types(unittest.TestCase):
    def test_each_unmarked_example_is_handed_to_tsc_as_a_module_of_its_own(self):
        with typed(ACME, "") as (found, handed):
            self.assertEqual(found, [])
            modules = sorted(p.name for p in handed.glob("*.mts"))
            self.assertEqual(modules, ["packages-ts-acme-README-md-3.mts"])
            module = (handed / modules[0]).read_text()
            self.assertIn("new Thing().gone();", module)
            self.assertTrue(module.endswith("export {};\n"), "a module, so its names are its own")

    def test_tsc_reads_the_packages_by_their_names_from_their_source(self):
        with typed(ACME, "") as (_, handed):
            config = json.loads((handed / "tsconfig.json").read_text())
            self.assertTrue(config["extends"].endswith("packages/ts/tsconfig.json"))
            paths = config["compilerOptions"]["paths"]
            self.assertTrue(paths["@nightworksio/lunarlight-acme/extra"][0].endswith("packages/ts/acme/src/extra.ts"))
            self.assertTrue(paths["@nightworksio/lunarlight-*"][0].endswith("packages/ts/*/src/index.ts"))
            self.assertNotIn("@nightworksio/lunarlight-acme/package.json", paths)
            self.assertIn("built.d.ts", config["files"])
            self.assertEqual(config["include"], [], "the workspace's own files are its own tsc's")

    def test_a_method_that_is_gone_fails_at_the_line_of_the_page(self):
        says = ("MODULE(3,13): error TS2339: Property 'gone' does not exist on type 'Thing'.\n"
                "  It was never there.\n")
        with typed(ACME, says) as (found, _):
            self.assertEqual(found, ["packages/ts/acme/README.md:6: TS2339 Property 'gone' does not exist "
                                     "on type 'Thing'. It was never there."])

    def test_a_name_left_to_the_reader_is_not_asked_for(self):
        says = ("MODULE(1,1): error TS2304: Cannot find name 'env'.\n"
                "  Did you mean 'event'?\n"
                "MODULE(1,9): error TS2584: Cannot find name 'document'. Do you need to change your target "
                "library?\n"
                "MODULE(2,3): error TS18004: No value exists in scope for the shorthand property 'body'.\n")
        with typed(ACME, says) as (found, _):
            self.assertEqual(found, [])

    def test_tsc_failing_with_nothing_of_an_example_is_found(self):
        with typed(ACME, "error TS5058: The specified path does not exist.\n") as (found, _):
            self.assertEqual(found, ["tsc: error TS5058: The specified path does not exist."])

    def test_no_tsc_is_found(self):
        with Repository(ACME) as root:
            self.assertEqual(docs.type_findings(root),
                             ["packages/ts/node_modules/.bin/tsc is no tsc: install packages/ts first"])

    def test_no_example_asks_for_no_tsc(self):
        with Repository({"README.md": "# acme\n"}) as root:
            self.assertEqual(docs.type_findings(root), [])


class TheRepository(unittest.TestCase):
    def test_every_link_resolves_and_every_example_is_run_code(self):
        self.assertEqual(docs.findings(), [])

    def test_every_block_of_the_tutorial_is_taken_from_the_project_new_writes(self):
        # A block of shell, TOML or SQL needs no marker on a page, so one
        # typed into the tutorial would be held to nothing: each is held
        # to a marker here, into the project the tokio host's tests build
        # or the program that writes it, and docs.findings holds it to a
        # run of that file's lines.
        page = docs.ROOT / ".docs/moth/tutorial.md"
        taken = [marker for _, _, _, marker in docs.blocks(page.read_text())]
        self.assertGreater(len(taken), 0)
        for marker in taken:
            self.assertIsNotNone(marker)
            self.assertTrue(marker == PROGRAM or marker.startswith(PROJECT), marker)


if __name__ == "__main__":
    unittest.main()
