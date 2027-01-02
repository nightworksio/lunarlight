"""No runner keeps a list of the vectors it passes over (vector_lists.py):
python3 -m unittest discover .github/scripts"""
import importlib.util
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("vector_lists", HERE / "vector_lists.py")
vector_lists = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vector_lists)

SPEC = """# Spec

### 2.3 Bindings

| Component | TypeScript | PHP (`ext-lunarlight`) | wasm module | C ABI | Python | Go | Swift | JVM | Why |
|-----------|------------|-------------------------|-------------|-------|--------|----|-------|-----|-----|
| `problem` | package | yes | no | yes | yes | package | package | package | Values. |
| `clock` | package | no | no | no | no | no | no | no | Values. |

### 2.4 Next
"""

# A runner of `problem` and `clock` in every language the table above says
# carries them, each reading the whole of it as its language's tools do.
RUNNERS = {
    "packages/ts/problem/test/cases.ts": "export const all = () => vectorsOf('problem');\n",
    "packages/ts/clock/test/cases.ts": "export const all = () => vectorsOf('clock');\n",
    "bindings/php/tests/ProblemVectorsTest.php": "<?php\nfinal class P { protected const string COMPONENT = 'problem'; }\n",
    "bindings/bridge/tests/vectors/problem.rs": 'const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/problem");\n',
    "bindings/c/tests/vectors/main.rs": '#[path = "../../../bridge/tests/vectors/problem.rs"]\nmod problem;\n',
    "packages/python/problem/tests/test_vectors.py": 'texts = dict(shared("problem"))\n',
    "packages/go/problem/vectors_test.go": 'func T(t *testing.T) { vectors.Shared(t, "problem") }\n',
    "packages/swift/tests/ProblemTests.swift": 'let vectors = try Vectors.read("problem")\n',
    "packages/jvm/vectors/src/main/java/P.java": 'class P { int all() { return vectors.answer("problem", "", one -> one); } }\n',
}


class Tree:
    """A repository of a SPEC.md, a vector of `problem` and a runner of it
    in every language that carries it, in a directory of its own."""

    def __init__(self):
        self.held = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.held.name)
        self.write("SPEC.md", SPEC)
        self.write("vectors/problem/document/a.json", "{}")
        self.write("vectors/clock/now/a.json", "{}")
        for path, text in RUNNERS.items():
            self.write(path, text)

    def write(self, path: str, text: str) -> None:
        at = self.root / path
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_text(text, "utf-8")

    def remove(self, path: str) -> None:
        (self.root / path).unlink()

    def check(self) -> list[str]:
        return vector_lists.check(self.root)


class Lists(unittest.TestCase):
    def setUp(self):
        self.tree = Tree()
        self.addCleanup(self.tree.held.cleanup)

    def kept(self, path: str, text: str) -> list[str]:
        self.tree.write(path, text)
        return self.tree.check()

    def test_a_runner_in_every_language_that_reads_all_is_none(self):
        self.assertEqual(self.tree.check(), [])

    def test_a_list_of_what_is_passed_over_is_named(self):
        found = self.kept(
            "bindings/php/tests/ProblemVectorsTest.php",
            "<?php\nfinal class P { protected const string COMPONENT = 'problem';\n"
            "protected const array PASSED_OVER = ['told/']; }\n",
        )
        self.assertEqual(
            found,
            ["bindings/php/tests/ProblemVectorsTest.php keeps a list of what it passes over; "
             "mark the directory it does not answer instead (vectors/README.md)"],
        )
        found = self.kept("bindings/bridge/tests/vectors/webauthn.rs", 'const PASSED_OVER: [&str; 1] = ["models/"];\n')
        self.assertEqual(len([one for one in found if one.startswith("bindings/bridge/tests/vectors/webauthn.rs ")]), 1, found)

    def test_a_marker_named_in_a_constant_is_no_list(self):
        self.assertEqual(self.kept("bindings/php/tests/Support/Vector.php", "<?php\nconst string PASSED_OVER = 'PASSED-OVER-BY-PHP.md';\n"), [])

    def test_a_list_of_what_is_answered_is_named(self):
        found = self.kept("packages/ts/version/test/cases.ts", "export const CARRIED: readonly string[] = ['bump/'];\n")
        self.assertIn("keeps a list of what it answers", found[0])

    def test_a_case_answered_with_what_it_expects_is_named(self):
        for path, text in [
            ("packages/go/problem/vectors_test.go", 'vectors.Shared(t, "problem")\nreturn expected, expected, nil\n'),
            ("bindings/bridge/tests/vectors/problem.rs", "return (vector.expect.clone(), vector.expect);\n"),
        ]:
            with self.subTest(path):
                tree = Tree()
                self.addCleanup(tree.held.cleanup)
                tree.write(path, text)
                found = [one for one in tree.check() if one.startswith(path)]
                self.assertEqual(len(found), 1, found)
                self.assertIn("a case answered with what it expects", found[0])

    def test_a_read_filtered_by_what_it_is_not_or_by_kinds_is_named(self):
        for path, text in [
            ("packages/swift/tests/ProblemTests.swift", 'Vectors.read("problem").filter { $0.kind != "told" }\n'),
            ("packages/python/problem/tests/test_vectors.py", 'texts = {c: t for c, t in shared("problem") if not case.startswith("told/")}\n'),
            ("packages/ts/problem/test/cases.ts", "vectorsOf('problem').filter(({ path }) => !path.startsWith('told/'));\n"),
            ("packages/python/egress/tests/test_vectors.py", 'texts = {c: t for c, t in shared("egress") if case.split("/")[0] in KINDS}\n'),
            ("packages/go/egress/vectors_test.go", 'if slices.Contains([]string{"dial"}, kind) {\n'),
            ("packages/swift/tests/EgressTests.swift", "Vectors.read(\"egress\").filter { EgressTests.kinds.contains($0.kind) }\n"),
            ("bindings/bridge/tests/vectors/egress.rs", "answered.iter().any(|kind| case.starts_with(kind))\n"),
            ("packages/jvm/vectors/src/main/java/Q.java", 'for (String kind : new String[] {"declared/"}) {}\n'),
        ]:
            with self.subTest(path):
                tree = Tree()
                self.addCleanup(tree.held.cleanup)
                tree.write(path, text)
                found = [one for one in tree.check() if one.startswith(path)]
                self.assertEqual(len(found), 1, found)
                self.assertRegex(found[0], "a read filtered by (what it is not|a list of kinds)")

    def test_a_dispatch_by_kind_is_no_list(self):
        self.assertEqual(
            self.kept("bindings/bridge/tests/vectors/schedule.rs",
                      'if case.starts_with("cron/") { return cron(input); }\n'),
            [],
        )
        self.assertEqual(
            self.kept("packages/go/messageformat/vectors_test.go",
                      'if !slices.Contains([]string{"", "never"}, fails) {}\n'),
            [],
        )

    def test_the_jvm_asking_for_one_component_by_parts_is_a_list(self):
        found = self.kept(
            "packages/jvm/vectors/src/main/java/E.java",
            'return vectors.answer("egress", "dial/", a) + vectors.answer("egress", "handshake/", a);\n',
        )
        self.assertEqual(len(found), 1, found)
        self.assertIn("a list of the parts it answers", found[0])
        self.assertEqual(self.kept("packages/jvm/vectors/src/main/java/E.java", 'vectors.answer("http", "range/", a);\n'), [])

    def test_a_provider_that_leaves_cases_out_needs_one_of_the_rest(self):
        left = ("<?php\nfinal class R { protected const string COMPONENT = 'problem';\n"
                "public static function vectors(): array { return array_filter(parent::vectors(), $f); }\n")
        found = self.kept("bindings/php/tests/ProblemVectorsTest.php", left + "}\n")
        self.assertEqual(len(found), 1, found)
        self.assertIn("with no provider of the rest", found[0])
        rest = "public static function slow(): array { return array_diff_key(parent::vectors(), self::vectors()); }\n}\n"
        self.assertEqual(self.kept("bindings/php/tests/ProblemVectorsTest.php", left + rest), [])


class Runners(unittest.TestCase):
    def setUp(self):
        self.tree = Tree()
        self.addCleanup(self.tree.held.cleanup)

    def test_a_language_that_carries_a_component_and_reads_none_of_it_is_named(self):
        self.tree.remove("packages/swift/tests/ProblemTests.swift")
        self.assertEqual(
            self.tree.check(),
            ["vectors/problem is read by no runner of Swift, which SPEC.md 2.3 says carries it; "
             "answer its vectors there, marking what it does not carry"],
        )

    def test_the_c_abi_reads_only_the_bridge_runners_its_test_names(self):
        self.tree.write("bindings/c/tests/vectors/main.rs", "\n")
        found = self.tree.check()
        self.assertEqual(len(found), 1, found)
        self.assertIn("no runner of C ABI", found[0])

    def test_a_component_without_vectors_or_a_language_that_carries_none_asks_for_nothing(self):
        self.tree.remove("vectors/problem/document/a.json")
        self.assertEqual(self.tree.check(), [])

    def test_the_wasm_module_needs_a_test_of_its_own(self):
        self.tree.write("SPEC.md", SPEC.replace("| yes | no | yes | yes |", "| yes | yes | yes | yes |"))
        found = self.tree.check()
        self.assertEqual(found, ["vectors/problem is read by no runner of wasm module, which SPEC.md 2.3 says carries it; "
                                 "answer its vectors there, marking what it does not carry"])
        self.tree.write("packages/ts/problem/test/vectors.wasm.ts", "\n")
        self.assertEqual(self.tree.check(), [])

    def test_the_table_is_read_by_its_heads(self):
        carried = vector_lists.carried_by_spec(SPEC)
        self.assertEqual(carried["clock"], ["TypeScript"])
        self.assertEqual(
            carried["problem"],
            ["TypeScript", "PHP (`ext-lunarlight`)", "C ABI", "Python", "Go", "Swift", "JVM"],
        )


if __name__ == "__main__":
    unittest.main()
