"""The lines lunarlight-codegen's layouts are held to, as codegen_layout.py makes them:
python3 -m unittest discover .github/scripts

No formatter is run here. Each is stood in for by one that writes what the model says, but at the
widths the tool names as written another way, so the file made is the one in the repository where
the models, the cases and the choice of them are what made it. The `codegen-layout` job asks
rustfmt and Prettier themselves."""
import contextlib
import io
import json
import pathlib
import re
import sys
import tempfile
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))

import codegen_layout as layout  # noqa: E402  (beside this test, which is not a package)

ANOTHER = "another way\n"


def modelled(language: str, runs: list) -> layout.Formatter:
    """A formatter that writes each of `runs` as the model says, and the widths UNHELD names of
    `language` another way. It is handed the files of `runs` and no other."""
    asked = [each for run in runs for each in run.asked]

    def formatter(sources: list[str]) -> list[str]:
        if sources != [each.source for each in asked]:
            raise AssertionError("the formatter is handed other files than the runs'")
        return [ANOTHER if f"{each.case['call']}: {each.case['case']}" in layout.UNHELD[language] else each.expected
                for each in asked]
    return formatter


def asked(name: str, expected: str, shape: tuple = (), held: bool = True) -> layout.Asked:
    return layout.Asked({"case": name, "call": "call"}, f"source of {name}\n", expected, shape, held)


def agreeing(sources: list[str]) -> list[str]:
    """A formatter of the cases `asked` makes that writes each as its model says: `one` of
    `source of one`."""
    return [source.removeprefix("source of ") for source in sources]


def run(*argv: str) -> tuple[int, str]:
    """The tool's exit status and what it wrote to the error stream."""
    said = io.StringIO()
    with contextlib.redirect_stderr(said):
        status = layout.main(list(argv))
    return status, said.getvalue()


class Made(unittest.TestCase):
    def test_the_file_is_what_the_models_write_where_the_formatters_write_the_same(self):
        made = layout.made(modelled("rust", layout.rust_runs()), modelled("typescript", layout.ts_runs()))
        self.assertEqual(layout.differences(layout.FIXTURE.read_text(encoding="utf-8"), made), [])
        self.assertEqual(made, layout.FIXTURE.read_text(encoding="utf-8"))

    def test_the_file_holds_a_case_of_every_call_the_twins_tests_read(self):
        held = json.loads(layout.FIXTURE.read_text(encoding="utf-8"))
        self.assertEqual({case["call"] for case in held["rust"]},
                         {"assigned", "variant", "wrapped", "attribute", "derive", "version"})
        self.assertEqual({case["call"] for case in held["typescript"]}, {"statement", "either"})
        self.assertEqual({case["stated"] for case in held["typescript"] if case["call"] == "statement"},
                         {"alias", "member", "index", "computed"})

    def test_the_widths_rustfmt_writes_another_way_are_a_tuple_of_one_at_the_width(self):
        self.assertEqual(layout.UNHELD, {
            "rust": {"assigned: pub a:, a tuple of one, 86 wide", "assigned: pub a:, a tuple of one, 88 wide",
                     "assigned: pub type Name =, a tuple of one, 92 wide", "variant: Name, a tuple of one, 88 wide"},
            "typescript": set(),
        })

    def test_a_sweep_tells_a_turn_by_the_lines_and_what_follows_the_lead(self):
        field = layout.rust_swept(layout.RUST_SWEEPS[0], "a name", 20)
        self.assertEqual(field.case["lines"], ["pub a: super::AAAAAAAAAAAAA,"])
        self.assertEqual(field.shape, (1, "pub a: su"))
        alias = layout.ts_swept("a map", "alias", 0, "export type Name =", 10)
        self.assertEqual(alias.case["lines"], ["export type Name = { [key: string]: NNNNNNNNNN };"])
        self.assertEqual(alias.shape, (1, "export type Name = { ", "export"))
        # The name's own width is no part of a shape, at either end of a line.
        self.assertEqual(layout.ts_swept("a name", "alias", 0, "export type Name =", 10).shape,
                         layout.ts_swept("a name", "alias", 0, "export type Name =", 11).shape)

    def test_a_union_of_what_prettier_breaks_within_is_no_layout_the_model_holds(self):
        wide = layout.name(70)
        nested = layout.mapped(layout.mapped(layout.TEXT))
        mixed = layout.tuple_of(layout.TEXT, layout.mapped(layout.TEXT))
        self.assertFalse(nested.inline())
        self.assertFalse(mixed.inline())
        self.assertTrue(layout.tuple_of(layout.TEXT, layout.many(layout.TEXT)).inline())
        place = layout.Place("export type Name =", 0, True)
        self.assertIsNone(layout.laid(place, layout.union(wide, layout.TEXT, nested)))
        self.assertIsNone(layout.laid(place, layout.union(wide, layout.TEXT, mixed)))
        self.assertEqual(layout.laid(place, layout.union(wide, layout.TEXT, layout.OTHER)),
                         ["export type Name =", f"  | {'N' * 70}", "  | string", "  | Other;"])

    def test_a_case_is_a_line_of_the_file(self):
        made = layout.written({"rust": [{"case": "é", "lines": ["a"]}, {"case": "b"}], "typescript": []})
        self.assertEqual(made, '{\n  "rust": [\n    {"case": "é", "lines": ["a"]},\n    {"case": "b"}\n  ],\n'
                               '  "typescript": [\n\n  ]\n}\n')


class Chosen(unittest.TestCase):
    def test_a_sweep_keeps_the_widths_each_side_of_a_turn(self):
        self.assertEqual(layout.turns([]), [])
        self.assertEqual(layout.turns(["a"]), [])
        self.assertEqual(layout.turns(["a", "a", "a"]), [])
        self.assertEqual(layout.turns(["a", "a", "b", "b"]), [1, 2])
        self.assertEqual(layout.turns(["a", "b"]), [0, 1])
        # A width between two turns is kept once.
        self.assertEqual(layout.turns(["a", "b", "c", "c"]), [0, 1, 2])

    def test_no_turn_is_counted_across_a_width_the_formatter_writes_another_way(self):
        self.assertEqual(layout.turns(["a", None, "b"]), [])
        self.assertEqual(layout.turns([None, "a", "b", None, "b", "c"]), [1, 2, 4, 5])
        self.assertEqual(layout.turns(["a", None]), [])

    def test_a_sweep_passes_over_a_width_written_another_way_and_names_it(self):
        swept = layout.Run([asked("one", "one\n", ("a",)), asked("two", "two\n", ("b",)),
                            asked("three", "three\n", ("b",)), asked("four", "four\n", ("c",))], True)
        unheld: set = set()
        kept = layout.chosen(swept, ["one\n", ANOTHER, "three\n", "four\n"], unheld)
        self.assertEqual([case["case"] for case in kept], ["three", "four"])
        self.assertEqual(unheld, {"call: two"})
        kept = layout.chosen(swept, ["one\n", "two\n", "three\n", "four\n"], unheld)
        self.assertEqual([case["case"] for case in kept], ["one", "two", "three", "four"])
        self.assertEqual(unheld, {"call: two"})

    def test_any_other_run_keeps_what_is_marked(self):
        fixed = layout.Run([asked("one", "one\n"), asked("two", "two\n", held=False), asked("three", "three\n")])
        unheld: set = set()
        kept = layout.chosen(fixed, ["one\n", "two\n", "three\n"], unheld)
        self.assertEqual([case["case"] for case in kept], ["one", "three"])
        self.assertEqual(unheld, set())

    def test_a_case_of_no_sweep_written_another_way_is_refused(self):
        fixed = layout.Run([asked("one", "one\n"), asked("two", "two\n", held=False)])
        with self.assertRaises(layout.Refused) as refused:
            layout.chosen(fixed, ["one\n", ANOTHER], set())
        self.assertEqual(str(refused.exception), f"two: the model says\ntwo\nand the formatter writes\n{ANOTHER}")

    def test_each_run_is_answered_by_its_own_files(self):
        runs = [layout.Run([asked("one", "one\n"), asked("two", "two\n")]), layout.Run([asked("three", "three\n")])]
        found = layout.cases("typescript", runs, agreeing)
        self.assertEqual([case["case"] for case in found], ["one", "two", "three"])

    def test_a_width_written_another_way_that_is_not_named_is_refused(self):
        runs = [layout.Run([asked("one", "one\n", ("a",)), asked("two", "two\n", ("a",))], True)]
        with self.assertRaises(layout.Refused) as refused:
            layout.cases("typescript", runs, lambda sources: ["one\n", ANOTHER])
        self.assertIn("the typescript formatter writes its own way: ['call: two']", str(refused.exception))

    def test_a_width_named_that_the_formatter_writes_as_the_model_does_is_refused(self):
        named = sorted(layout.UNHELD["rust"])
        self.assertEqual(len(named), 4)
        with self.assertRaises(layout.Refused) as refused:
            layout.cases("rust", [], agreeing)
        self.assertIn(f"the rust formatter writes its own way: {named}", str(refused.exception))


class Compared(unittest.TestCase):
    FILE = {"rust": [{"case": "one", "call": "assigned", "lines": ["a"]},
                     {"case": "two", "call": "variant", "lines": ["b"]}],
            "typescript": [{"case": "one", "call": "either", "lines": ["c"]}]}

    def other(self, change) -> str:
        file = json.loads(json.dumps(self.FILE))
        change(file)
        return json.dumps(file)

    def test_two_files_of_the_same_cases_do_not_differ(self):
        self.assertEqual(layout.differences(json.dumps(self.FILE), json.dumps(self.FILE)), [])

    def test_a_case_that_is_missing_added_or_changed_is_named(self):
        whole = json.dumps(self.FILE)
        self.assertEqual(layout.differences(whole, self.other(lambda file: file["rust"].pop())),
                         ["rust, variant: two"])
        self.assertEqual(layout.differences(self.other(lambda file: file["typescript"].pop()), whole),
                         ["typescript, either: one"])
        self.assertEqual(layout.differences(whole, self.other(lambda file: file["rust"][0]["lines"].append("b"))),
                         ["rust, assigned: one"])

    def test_the_order_of_a_case_s_members_is_no_difference(self):
        def turned(file: dict) -> None:
            file["rust"][0] = dict(reversed(file["rust"][0].items()))
        other = self.other(turned)
        self.assertNotEqual(other, json.dumps(self.FILE))
        self.assertEqual(layout.differences(json.dumps(self.FILE), other), [])

    def test_a_case_is_told_from_one_of_the_same_name_by_its_language_and_its_call(self):
        def renamed(file: dict) -> None:
            file["rust"][0]["call"] = "variant"
        self.assertEqual(layout.differences(json.dumps(self.FILE), self.other(renamed)),
                         ["rust, assigned: one", "rust, variant: one"])


class Ordered(unittest.TestCase):
    def ordered(self, *names: str) -> list[str]:
        return sorted(names, key=layout.version)

    def test_digits_are_ordered_by_their_number(self):
        self.assertEqual(self.ordered("a10", "a9", "a2"), ["a2", "a9", "a10"])
        self.assertEqual(self.ordered("x86_64", "x86_32", "x8", "x64"), ["x8", "x64", "x86_32", "x86_64"])
        self.assertEqual(self.ordered("a21", "a12"), ["a12", "a21"])

    def test_of_two_that_differ_in_their_zeros_the_one_with_more_is_first(self):
        self.assertEqual(self.ordered("a1", "a01", "a001"), ["a001", "a01", "a1"])
        # A later part decides before the zeros of an earlier do.
        self.assertEqual(self.ordered("a01_1", "a1_0"), ["a1_0", "a01_1"])
        self.assertEqual(self.ordered("a1b01", "a01b1"), ["a01b1", "a1b01"])

    def test_an_underscore_is_before_all_else_and_a_name_before_one_it_starts(self):
        self.assertEqual(self.ordered("ab", "a_", "a1", "aB", "a"), ["a", "a_", "a1", "aB", "ab"])
        self.assertEqual(self.ordered("a_b", "a_a", "a__b"), ["a__b", "a_a", "a_b"])
        self.assertEqual(self.ordered("a1b", "a1"), ["a1", "a1b"])


class Pinned(unittest.TestCase):
    def test_a_formatter_at_the_version_named_is_taken(self):
        self.assertIsNone(layout.pinned("rustfmt", "1.10.0", "rustfmt 1.10.0-stable (58cf8f9c35 2026-10-13)\n"))
        self.assertIsNone(layout.pinned("Prettier", "3.10.3", "3.10.3\n"))

    def test_a_formatter_at_another_version_is_refused(self):
        with self.assertRaises(layout.Refused) as refused:
            layout.pinned("Prettier", "3.10.3", "3.10.30\n")
        self.assertEqual(str(refused.exception), "Prettier is 3.10.30, and the file is made with 3.10.3")

    def test_a_formatter_that_names_no_version_is_refused(self):
        with self.assertRaises(layout.Refused) as refused:
            layout.pinned("rustfmt", "1.10.0", "\n")
        self.assertEqual(str(refused.exception), "rustfmt is of no version, and the file is made with 1.10.0")

    def test_a_version_is_the_first_word_of_three_numbers_between_dots(self):
        said = f"rustfmt {layout.RUSTFMT}-stable (58cf8f9c35 2026-10-13)\n"
        self.assertEqual(layout.stated_version(said), layout.RUSTFMT)
        self.assertEqual(layout.stated_version(f"{layout.PRETTIER}\n"), layout.PRETTIER)
        self.assertEqual(layout.stated_version("a 1.2 b 1.2.3.4 c 4.5.6 d 7.8.9"), "4.5.6")
        for unsaid in ("", "\n", "rustfmt", "1.2", "1.2.3.4", "1..3", "1.2.x", "v1.2.3", "2026-10-13", "1.2.\u00b3"):
            self.assertIsNone(layout.stated_version(unsaid), unsaid)

    def test_prettier_s_is_the_one_the_packages_install(self):
        lock = (ROOT / "packages/ts/pnpm-lock.yaml").read_text(encoding="utf-8")
        self.assertEqual(set(re.findall(r"(?m)^  prettier@(\d+\.\d+\.\d+):$", lock)), {layout.PRETTIER})
        self.assertEqual(layout.PRETTIER_PROGRAM, ROOT / "packages/ts/node_modules/.bin/prettier")


class Formatted(unittest.TestCase):
    # A formatter that writes each file it is handed in upper case, and where it was run from last.
    COMMAND = [sys.executable, "-c",
               "import os, pathlib, sys\n"
               "for name in sys.argv[1:]:\n"
               "    path = pathlib.Path(name)\n"
               "    path.write_text(path.read_text(encoding='utf-8').upper() + path.suffix + os.getcwd(),"
               " encoding='utf-8')\n"]

    def test_each_file_is_rewritten_in_as_many_commands_as_hold_them(self):
        sources = ["é\n", "b\n", "c\n", "d\n", "e\n"]
        with mock.patch.object(layout, "BATCH", 2), tempfile.TemporaryDirectory() as cwd:
            made = layout.formatted(self.COMMAND, "rs", sources, pathlib.Path(cwd))
        self.assertEqual([each.split(".rs")[0] for each in made], ["É\n", "B\n", "C\n", "D\n", "E\n"])
        self.assertEqual({pathlib.Path(each.split(".rs")[1]).resolve() for each in made}, {pathlib.Path(cwd).resolve()})

    def test_with_no_directory_named_the_command_runs_beside_the_files_outside_the_repository(self):
        made = layout.formatted(self.COMMAND, "ts", ["a\n"])
        where = pathlib.Path(made[0].split(".ts")[1])
        self.assertEqual(made[0].split(".ts")[0], "A\n")
        self.assertFalse(where.exists(), "the directory is gone with the run")
        self.assertNotIn(ROOT.resolve(), where.resolve().parents)

    def test_a_command_that_fails_is_an_error(self):
        with self.assertRaises(layout.subprocess.CalledProcessError):
            layout.formatted([sys.executable, "-c", "raise SystemExit(3)"], "rs", ["a\n"])


class Versioned(unittest.TestCase):
    def test_a_program_is_asked_its_version(self):
        self.assertRegex(layout.version_of(sys.executable), r"^Python \d+\.\d+\.\d+")

    def test_a_program_that_fails_when_asked_is_an_error(self):
        with tempfile.TemporaryDirectory() as scratch:
            program = pathlib.Path(scratch, "formatter")
            program.write_text("#!/bin/sh\nexit 3\n", encoding="utf-8")
            program.chmod(0o755)
            with self.assertRaises(layout.subprocess.CalledProcessError):
                layout.version_of(str(program))

    def test_the_tool_reads_its_arguments_from_the_first(self):
        asked = layout.subprocess.run([sys.executable, str(HERE / "codegen_layout.py"), "--help"],
                                      capture_output=True, text=True, check=False)
        self.assertEqual(asked.returncode, 0)
        self.assertIn("[--check] [file]", asked.stdout)


class Tool(unittest.TestCase):
    MADE = '{\n  "rust": [\n    {"case": "one", "call": "derive"}\n  ],\n  "typescript": [\n\n  ]\n}\n'

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.file = pathlib.Path(scratch.name, "layout.json")
        self.asked: list[str] = []
        self.ran: list[tuple] = []

    @staticmethod
    def pinned(program: str) -> str:
        return f"rustfmt {layout.RUSTFMT}-stable (58cf8f9c35 2026-10-13)\n" if program == "rustfmt" \
            else f"{layout.PRETTIER}\n"

    def tool(self, *argv: str, version=None) -> tuple[int, str]:
        """The tool's answer where each formatter says `version` of itself, the pinned one where
        none is given, and the file its formatters would make is MADE."""
        def version_of(program: str) -> str:
            self.asked.append(program)
            return (version or self.pinned)(program)

        def formatted(command: list[str], ending: str, sources: list[str], cwd=None) -> list[str]:
            self.ran.append((command, ending, sources, cwd))
            return sources

        def made(rustfmt: layout.Formatter, prettier: layout.Formatter) -> str:
            rustfmt(["a"])
            prettier(["b"])
            return self.MADE

        with mock.patch.object(layout, "version_of", version_of), mock.patch.object(layout, "made", made), \
                mock.patch.object(layout, "formatted", formatted):
            return run(*argv)

    def test_the_file_is_written(self):
        self.assertEqual(self.tool(str(self.file)), (0, ""))
        self.assertEqual(self.file.read_text(encoding="utf-8"), self.MADE)

    def test_each_formatter_is_asked_its_version_and_run_with_its_defaults(self):
        prettier = str(layout.PRETTIER_PROGRAM)
        self.assertEqual(self.tool(str(self.file)), (0, ""))
        self.assertEqual(self.asked, ["rustfmt", prettier])
        self.assertEqual(self.ran, [(["rustfmt", "--edition", "2024"], "rs", ["a"], ROOT),
                                    ([prettier, "--no-config", "--write", "--log-level", "silent"], "ts", ["b"], None)])

    def test_the_tool_takes_no_formatter_from_its_arguments(self):
        with self.assertRaises(SystemExit) as left:
            self.tool("--prettier", "some/prettier", str(self.file))
        self.assertEqual(left.exception.code, 2)
        self.assertEqual((self.asked, self.ran), ([], []))

    def test_a_check_writes_nothing_and_passes_the_file_that_would_be_written(self):
        self.file.write_text(self.MADE, encoding="utf-8")
        self.assertEqual(self.tool("--check", str(self.file)), (0, ""))

    def test_a_check_fails_and_names_each_case_that_differs(self):
        held = self.MADE.replace('"one"', '"two"')
        self.file.write_text(held, encoding="utf-8")
        status, said = self.tool("--check", str(self.file))
        self.assertEqual(status, 1)
        self.assertEqual(said, f"{self.file} is not what rustfmt {layout.RUSTFMT} and Prettier {layout.PRETTIER} "
                               "write:\n  rust, derive: one\n  rust, derive: two\n")
        self.assertEqual(self.file.read_text(encoding="utf-8"), held)

    def test_a_check_fails_a_file_of_the_same_cases_written_another_way(self):
        self.file.write_text(self.MADE.replace("\n\n", "\n"), encoding="utf-8")
        status, said = self.tool("--check", str(self.file))
        self.assertEqual((status, said.count("\n")), (1, 1))

    def test_rustfmt_at_another_version_makes_nothing(self):
        status, said = self.tool(str(self.file), version=lambda program: "0.0.1\n")
        self.assertEqual((status, said), (2, f"codegen_layout.py: rustfmt is 0.0.1, and the file is made with "
                                             f"{layout.RUSTFMT}\n"))
        self.assertFalse(self.file.exists())
        self.assertEqual(self.ran, [])

    def test_prettier_at_another_version_makes_nothing(self):
        status, said = self.tool(str(self.file), version=lambda program: self.pinned("rustfmt"))
        self.assertEqual(status, 2)
        self.assertIn(f"Prettier is rustfmt {layout.RUSTFMT}-stable (58cf8f9c35 2026-10-13), and the file is made "
                      f"with {layout.PRETTIER}\n", said)
        self.assertFalse(self.file.exists())

    def test_a_formatter_that_cannot_be_run_makes_nothing(self):
        def missing(program: str) -> str:
            raise FileNotFoundError(2, "No such file or directory", program)
        status, said = self.tool(str(self.file), version=missing)
        self.assertEqual((status, said), (2, "codegen_layout.py: [Errno 2] No such file or directory: 'rustfmt'\n"))


class Wired(unittest.TestCase):
    def test_the_job_and_the_recipe_ask_the_formatters_the_same(self):
        asks = "python3 .github/scripts/codegen_layout.py"
        workflow = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        job = re.search(r"(?m)^  codegen-layout:\n((?:    .*\n)+)", workflow).group(1)
        self.assertIn("      - uses: ./.github/actions/pnpm #", job)
        self.assertTrue(job.endswith(f"      - run: {asks} --check\n"))
        self.assertIn(f"\ncodegen-layout ARGS='--check':\n    {asks} {{{{ARGS}}}}\n",
                      (ROOT / "justfile").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
