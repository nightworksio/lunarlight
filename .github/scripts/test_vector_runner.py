"""The runner of the shared vectors an outside project would write, held to
vectors/README.md: python3 -m unittest discover .github/scripts

It answers every case of vectors/backoff/ with an implementation of its
own, and a copy of the directory broken in each way the contract names
fails the case it breaks, or the run, as the contract says."""
import contextlib
import io
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
VECTORS = ROOT / "vectors"
sys.path.insert(0, str(HERE))

import vector_runner  # noqa: E402  (beside this test, which is not a package)


def ran(vectors: pathlib.Path, component: str = "backoff", *parts: str) -> tuple[int, list[dict], str]:
    """The exit status, the report's lines and what was said on standard
    error, of the runner started as lunarlight-check starts one."""
    run = subprocess.run(
        [sys.executable, str(HERE / "vector_runner.py"), str(vectors), component, *parts],
        capture_output=True,
        text=True,
        check=False,
    )
    return run.returncode, [json.loads(line) for line in run.stdout.splitlines()], run.stderr


class Broken(unittest.TestCase):
    """A copy of vectors/backoff/, to break one way in each test."""

    def setUp(self):
        self.scratch = pathlib.Path(tempfile.mkdtemp(prefix="vector-runner-"))
        self.addCleanup(shutil.rmtree, self.scratch)
        shutil.copytree(VECTORS / "backoff", self.scratch / "backoff")

    def write(self, case: str, vector) -> None:
        path = self.scratch / "backoff" / f"{case}.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(vector if isinstance(vector, str) else json.dumps(vector))

    def failed(self, *parts: str) -> dict[str, str]:
        """Each failed case and why, of a run that fails."""
        status, lines, _ = ran(self.scratch, "backoff", *parts)
        self.assertEqual(status, 1)
        return {line["case"]: line.get("detail", "") for line in lines if line["outcome"] == "fail"}

    def vector(self, case: str, given, expect) -> dict:
        return {"component": "backoff", "case": case, "input": given, "expect": expect}

    def test_a_kind_the_runner_does_not_know_fails_and_is_not_skipped(self):
        self.write("delay/a", self.vector("delay/a", {"wait_ms": 1}, {"ok": {"wait_ms": 1}}))
        self.assertEqual(self.failed(), {"delay/a": "delay/ is no kind of case this runner knows"})

    def test_a_wrong_answer_fails_with_what_was_expected_and_answered(self):
        self.write("share/wrong", self.vector("share/wrong", {"whole_ms": 100, "draw": 0}, {"ok": {"wait_ms": 1}}))
        self.assertEqual(
            self.failed(),
            {"share/wrong": 'expected {"ok": {"wait_ms": 1}}, answered {"ok": {"wait_ms": 0}}'},
        )

    def test_an_error_of_another_kind_or_an_answer_where_one_is_expected_fails(self):
        self.write("jitter/kind", self.vector("jitter/kind", {"wait_ms": 1, "percent": 101, "draw": 0}, {"error": "too_much"}))
        self.write("jitter/none", self.vector("jitter/none", {"wait_ms": 1, "percent": 1, "draw": 0}, {"error": "out_of_range"}))
        self.assertEqual(set(self.failed()), {"jitter/kind", "jitter/none"})

    def test_a_case_that_expects_a_place_the_refusal_does_not_name_fails(self):
        self.write("jitter/placed", self.vector("jitter/placed", {"wait_ms": 1, "percent": 101, "draw": 0},
                                                {"error": "out_of_range", "percent": 101}))
        self.assertEqual(self.failed(), {"jitter/placed": 'expected {"error": "out_of_range", "percent": 101}, '
                                                          'answered {"error": "out_of_range"}'})

    def test_a_key_of_the_input_the_runner_does_not_read_fails(self):
        self.write("share/more", self.vector("share/more", {"whole_ms": 1, "draw": 0, "seed": 3}, {"ok": {"wait_ms": 0}}))
        self.assertIn("share/more", self.failed())

    def test_a_file_out_of_the_format_fails_under_its_path(self):
        self.write("share/misnamed", self.vector("share/other", {"whole_ms": 1, "draw": 0}, {"ok": {"wait_ms": 0}}))
        self.write("share/more-keys", {**self.vector("share/more-keys", {"whole_ms": 1, "draw": 0}, {"ok": {"wait_ms": 0}}), "note": ""})
        self.write("share/both", self.vector("share/both", {"whole_ms": 1, "draw": 0}, {"ok": None, "error": "a"}))
        self.write("share/not-json", "{")
        self.write("share/not-a-number", '{"component": "backoff", "case": "share/not-a-number", "input": {"whole_ms": NaN, "draw": 0}, "expect": {"ok": null}}')
        self.write("share/marked", "﻿" + json.dumps(self.vector("share/marked", {"whole_ms": 1, "draw": 0}, {"ok": {"wait_ms": 0}})))
        failed = self.failed()
        self.assertEqual(
            set(failed),
            {"share/misnamed", "share/more-keys", "share/both", "share/not-json", "share/not-a-number", "share/marked"},
        )
        self.assertEqual(failed["share/misnamed"], "names backoff/share/other, and is backoff/share/misnamed")

    def test_a_crash_fails_its_case_and_the_run_goes_on(self):
        self.write("jitter/crash", self.vector("jitter/crash", {"wait_ms": 1, "percent": 1, "draw": 0}, {"ok": None}))
        original = vector_runner.KINDS["backoff"]["jitter"]
        try:
            vector_runner.KINDS["backoff"]["jitter"] = lambda given: 1 // 0
            out = io.StringIO()
            status = vector_runner.run(self.scratch, "backoff", [], out)
        finally:
            vector_runner.KINDS["backoff"]["jitter"] = original
        lines = [json.loads(line) for line in out.getvalue().splitlines()]
        self.assertEqual(status, 1)
        self.assertEqual(len(lines), len(vector_runner.cases(VECTORS / "backoff")) + 1)
        crashed = [line for line in lines if line["outcome"] == "fail"]
        self.assertTrue(all(line["detail"].startswith("crashed: ZeroDivisionError") for line in crashed))
        self.assertTrue(any(line["outcome"] == "pass" for line in lines), "the other kinds still ran")

    def test_a_name_that_begins_with_a_dot_is_passed_over(self):
        self.write(".hidden", "not even JSON")
        self.write(".kept/share/a", "not even JSON")
        status, lines, _ = ran(self.scratch)
        self.assertEqual(status, 0)
        self.assertNotIn(".hidden", {line["case"] for line in lines})

    def test_no_case_is_a_failed_run(self):
        shutil.rmtree(self.scratch / "backoff")
        (self.scratch / "backoff").mkdir()
        (self.scratch / "backoff" / "README.md").write_text("Nothing to run.\n")
        self.assertEqual(ran(self.scratch)[:2], (1, []))

    def test_a_part_is_its_directory_alone(self):
        status, lines, _ = ran(self.scratch, "backoff", "share")
        self.assertEqual(status, 0)
        self.assertEqual({line["case"].split("/")[0] for line in lines}, {"share"})
        self.write("share/wrong", self.vector("share/wrong", {"whole_ms": 0, "draw": 0}, {"ok": {"wait_ms": 1}}))
        self.write("wait/wrong", self.vector("wait/wrong", {"whole_ms": 0, "draw": 0}, {"ok": {"wait_ms": 1}}))
        self.assertEqual(set(self.failed("share")), {"share/wrong"})

    def test_what_cannot_be_run_at_all_exits_two(self):
        self.assertEqual(ran(self.scratch / "nowhere")[0], 2)
        self.assertEqual(ran(self.scratch, "backoff", "delay")[0], 2)
        status, lines, said = ran(self.scratch, "lines")
        self.assertEqual((status, lines), (2, []))
        self.assertIn("implements backoff alone", said)
        with contextlib.redirect_stderr(io.StringIO()) as said:
            self.assertEqual(vector_runner.main(["vectors"]), 2)
        self.assertTrue(said.getvalue().startswith("usage: vector_runner.py "))


class Contract(unittest.TestCase):
    def test_every_case_of_backoff_is_answered_by_an_implementation_of_its_own(self):
        status, lines, said = ran(VECTORS)
        self.assertEqual((status, said), (0, ""))
        files = sorted(VECTORS.glob("backoff/**/*.json"))
        self.assertEqual(len(lines), len(files))
        self.assertEqual({line["outcome"] for line in lines}, {"pass"})
        report = "".join(json.dumps(line) + "\n" for line in lines)
        self.assertEqual(vector_runner.problems(VECTORS, "backoff", [], report), [])

    def test_every_line_holds_to_the_published_result_schema(self):
        schema = json.loads((ROOT / "schemas/vector-result.schema.json").read_text())
        self.assertEqual(set(schema["required"]), {"component", "case", "outcome"})
        self.assertEqual(set(schema["properties"]), {"component", "case", "outcome", "detail"})
        self.assertEqual(set(schema["properties"]["outcome"]["enum"]), vector_runner.OUTCOMES)
        self.assertFalse(schema["additionalProperties"])
        _, lines, _ = ran(VECTORS)
        self.assertTrue(all(vector_runner.valid_line(line) for line in lines))
        for line in [
            {"component": "backoff", "case": "a", "outcome": "skip"},
            {"component": "backoff", "case": "a"},
            {"component": "backoff", "case": "", "outcome": "pass"},
            {"component": "Backoff", "case": "a", "outcome": "pass"},
            {"component": "backoff", "case": "a", "outcome": "pass", "seconds": "1"},
            {"component": "backoff", "case": "a", "outcome": "fail", "detail": 3},
            ["backoff"],
        ]:
            self.assertFalse(vector_runner.valid_line(line), line)

    def test_a_report_is_held_to_the_files_and_not_to_the_exit_status_alone(self):
        _, lines, _ = ran(VECTORS)
        first, *rest = (json.dumps(line) for line in lines)

        def said(*report: str) -> list[str]:
            return vector_runner.problems(VECTORS, "backoff", [], "".join(line + "\n" for line in report))

        self.assertEqual(said(*rest), [f"{lines[0]['case']} is not reported"])
        self.assertEqual(said(first, first, *rest), [f"{lines[0]['case']} is reported more than once"])
        extra = json.dumps({"component": "backoff", "case": "wait/made-up", "outcome": "pass"})
        self.assertEqual(said(first, *rest, extra), ["wait/made-up is no case of the run"])
        failed = json.dumps({**lines[0], "outcome": "fail", "detail": "no"})
        self.assertEqual(said(failed, *rest), [f"{lines[0]['case']} failed"])
        other = json.dumps({**lines[0], "component": "lines"})
        self.assertEqual(said(other, *rest), [f"line 1 is of lines, and the run of backoff"])
        self.assertEqual(said("{", *rest)[0], "line 1 is not JSON")
        self.assertEqual(said('{"case": "a"}', first, *rest), ["line 1 is not a result"])
        self.assertEqual(
            said(),
            [f"{line['case']} is not reported" for line in sorted(lines, key=lambda line: line["case"])]
            + ["no case was run"],
        )

    def test_an_error_is_expected_by_its_kind_and_the_places_it_names(self):
        expected = vector_runner.expected
        self.assertTrue(expected({"ok": None}))
        self.assertTrue(expected({"error": "out_of_bounds"}))
        self.assertTrue(expected({"error": "out_of_bounds", "field": "hour", "at": 0}))
        for expect in [
            {"ok": 1, "error": "a"},
            {},
            {"error": "Out"},
            {"error": 3},
            {"error": "a", "Field": "hour"},
            {"error": "a", "field": ""},
            {"error": "a", "at": -1},
            {"error": "a", "at": True},
            {"error": "a", "at": 1.5},
            {"error": "a", "field": ["hour"]},
            "ok",
        ]:
            self.assertFalse(expected(expect), expect)
        # A refusal meets the case only where it names the same places.
        self.assertFalse(vector_runner.same({"error": "a", "field": "hour"}, {"error": "a"}))
        self.assertFalse(vector_runner.same({"error": "a"}, {"error": "a", "field": "hour"}))

    def test_a_refusal_is_answered_with_the_places_it_names(self):
        def refusing(given):
            raise vector_runner.Refused("out_of_bounds", field="hour", at=3)

        kinds = {"backoff": {**vector_runner.KINDS["backoff"], "wait": refusing}}
        with mock.patch.object(vector_runner, "KINDS", kinds):
            answered = vector_runner.answer("backoff", "wait/a", {})
        self.assertEqual(answered, {"error": "out_of_bounds", "field": "hour", "at": 3})
        self.assertTrue(vector_runner.same({"error": "out_of_bounds", "at": 3.0, "field": "hour"}, answered))

    def test_answers_compare_as_json_values_with_numbers_as_doubles(self):
        same = vector_runner.same
        self.assertTrue(same({"a": 1, "b": [1, 2]}, {"b": [1.0, 2], "a": 1.0}))
        self.assertTrue(same(0, -0.0))
        self.assertFalse(same([1, 2], [2, 1]))
        self.assertFalse(same(True, 1))
        self.assertFalse(same(0, False))
        self.assertFalse(same(None, 0))
        self.assertFalse(same("1", 1))
        self.assertFalse(same({"a": 1}, {"a": 1, "b": 2}))
        self.assertFalse(same("é", "é"), "texts compare by code points, unnormalized")

    def test_seams_are_taken_out_of_every_text_and_key(self):
        self.assertEqual(
            vector_runner.unseamed({"sk_<>live": ["wh<>sec", 1, None]}),
            {"sk_live": ["whsec", 1, None]},
        )

    def test_a_seamed_component_s_vector_is_read_without_its_seams(self):
        with tempfile.TemporaryDirectory() as scratch:
            path = pathlib.Path(scratch, "a.json")
            path.write_text(json.dumps({"component": "redact", "case": "a", "input": {"text": "x<>y"}, "expect": {"ok": "<>"}}))
            self.assertEqual(vector_runner.read(path, "redact", "a"), ({"text": "xy"}, {"ok": ""}))
            with self.assertRaises(vector_runner.Unrunnable):
                vector_runner.read(path, "webhook", "a")

    def test_the_implementation_holds_its_bounds(self):
        wait = vector_runner.wait
        given = {"first_ms": 100, "longest_ms": 1000, "jitter": False, "failures": 10**12, "draw": None}
        self.assertEqual(wait(given), {"wait_ms": 1000}, "many failures are the cap, at once")
        self.assertEqual(wait({**given, "longest_ms": 10, "failures": 3}), {"wait_ms": 100}, "the first wait is the floor of the cap")
        self.assertEqual(wait({**given, "first_ms": 0}), {"wait_ms": 0})
        with self.assertRaises(vector_runner.Unrunnable):
            wait({**given, "jitter": "yes"})
        with self.assertRaises(vector_runner.Unrunnable):
            wait({**given, "failures": -1})
        with self.assertRaises(vector_runner.Unrunnable):
            wait({**given, "failures": True})


if __name__ == "__main__":
    unittest.main()
