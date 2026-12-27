"""codeql.py's reading of what CodeQL leaves out, and of the alerts in what
is left: python3 -m unittest discover .github/scripts"""
import contextlib
import io
import json
import os
import pathlib
import tempfile
import unittest
import unittest.mock
import urllib.error
import urllib.request

import codeql

GLOBS = codeql.ignored(codeql.CONFIG.read_text())


def alert(path: str) -> dict:
    return {"rule": {"id": "js/polynomial-redos"}, "html_url": f"https://x/{path}",
            "most_recent_instance": {"location": {"path": path, "start_line": 4},
                                     "message": {"text": "may run slow\nagain"}}}


class Answer(unittest.TestCase):
    def ask(self, *given: object) -> tuple[object, int]:
        request = urllib.request.Request("https://api.github.com/x")
        with unittest.mock.patch.object(urllib.request, "urlopen", side_effect=given) as opened:
            try:
                return codeql.answer(request, pause=0), opened.call_count
            except (urllib.error.URLError, ValueError) as failed:
                return type(failed), opened.call_count

    def test_an_answer_not_given_is_asked_for_three_times_at_most(self):
        down = urllib.error.URLError("down")
        self.assertEqual(self.ask(io.BytesIO(b"[1]")), ([1], 1))
        self.assertEqual(self.ask(down, io.BytesIO(b"<html>"), io.BytesIO(b"[2]")), ([2], 3))
        self.assertEqual(self.ask(down, down, down, io.BytesIO(b"[3]")), (urllib.error.URLError, 3))


class Ignored(unittest.TestCase):
    def test_test_code_and_fixtures_are_left_out(self):
        for path in ["crates/lunarlight-aws/tests/vectors.rs",
                     "crates/lunarlight-redact/src/gate/tests.rs",
                     "crates/lunarlight-redact/src/fields/tests/fields.rs",
                     "crates/lunarlight-egress/tests/hosted/service.mjs",
                     "crates/lunarlight-crypto/fixtures/rsa.pem",
                     "packages/ts/webhook/test/sign.test.ts",
                     "packages/ts/tools/wasm.ts",
                     "bindings/php/tests/RedactVectorsTest.php",
                     "crates/lunarlight-testkit/src/crypto.rs",
                     "fuzz/fuzz_targets/json_parse.rs",
                     "vectors/http/link/next.json"]:
            with self.subTest(path=path):
                self.assertEqual(codeql.shipped([alert(path)], GLOBS), [])

    def test_shipped_code_is_kept(self):
        for path in ["packages/ts/http/src/link.ts", "crates/lunarlight-webhook/src/sign.rs",
                     "crates/lunarlight-tests-helper/src/lib.rs", "packages/ts/http/src/latest.ts",
                     "bindings/php/src/webhook/mod.rs", "packages/ts/testing/src/a.ts"]:
            with self.subTest(path=path):
                self.assertEqual(len(codeql.shipped([alert(path)], GLOBS)), 1)

    def test_a_configuration_without_the_list_is_refused(self):
        with self.assertRaises(ValueError):
            codeql.ignored("name: x\n")


REF = "refs/heads/main"
BASE, HEAD = "a" * 40, "b" * 40
ALONE = "actions/cache-poisoning/poisonable-step"


class Run(unittest.TestCase):
    """What a run fails for, over a code scanning API answered from here."""

    def ends(self, alerts: list[dict], *, event: str = "push", base: str = BASE,
             analyses: tuple[dict, ...] = ({"id": 1, "commit_sha": BASE, "error": ""},),
             held: tuple[int, ...] = ()) -> tuple[int, str, str]:
        """The exit code, the log and the summary, where the analysis of the
        base holds the alerts `held`."""
        self.asked = []

        def ask(_token: str, _repository: str, path: str, accept: str = codeql.JSON) -> object:
            self.asked.append(path)
            if path.startswith("alerts?"):
                return alerts
            if path.startswith("analyses?"):
                return list(analyses)
            self.assertEqual((path, accept), ("analyses/1", codeql.SARIF))
            return {"runs": [{"results": [{"properties": {"github/alertNumber": number}} for number in held] + [{}]}]}
        with tempfile.TemporaryDirectory() as directory:
            summary = pathlib.Path(directory) / "summary"
            summary.touch()
            env = {"GH_TOKEN": "t", "GITHUB_REPOSITORY": "acme/app", "REF": REF, "EVENT": event, "BASE": base,
                   "GITHUB_STEP_SUMMARY": str(summary)}
            said = io.StringIO()
            with unittest.mock.patch.object(codeql, "ask", ask), unittest.mock.patch.dict(os.environ, env), \
                    contextlib.redirect_stdout(said):
                return codeql.main(), said.getvalue(), summary.read_text()

    @staticmethod
    def alert(number: int, rule: str = "js/polynomial-redos") -> dict:
        return {**alert("packages/ts/http/src/link.ts"), "number": number, "rule": {"id": rule}}

    def test_a_push_fails_for_an_alert_it_opened(self):
        status, said, _ = self.ends([self.alert(7), self.alert(8)], held=(7,))
        self.assertEqual(status, 1)
        self.assertEqual(said.count("::error "), 1)
        self.assertIn("2 open alerts in shipped code on refs/heads/main, of 2 open, and this run fails for 1", said)

    def test_a_push_names_an_alert_that_was_open_before_it_and_the_weekly_run_fails_for_it(self):
        status, said, summary = self.ends([self.alert(7)], held=(7,))
        self.assertEqual(status, 0)
        self.assertNotIn("::error ", said)
        self.assertIn("The weekly run fails for them", summary)
        self.assertIn("js/polynomial-redos in `packages/ts/http/src/link.ts`", summary)
        for event in ("schedule", "workflow_dispatch", "pull_request"):
            with self.subTest(event=event):
                self.assertEqual(self.ends([self.alert(7)], held=(7,), event=event)[0], 1)

    def test_an_alert_the_default_branch_alone_can_raise_fails_the_weekly_run_and_no_push(self):
        """Runs 51196090837 and 51375989101."""
        for rule in codeql.DEFAULT_BRANCH_ALONE:
            with self.subTest(rule=rule):
                status, _, summary = self.ends([self.alert(119, rule)])
                self.assertEqual((status, len(self.asked)), (0, 1))
                self.assertIn(rule, summary)
                status, said, summary = self.ends([self.alert(119, rule)], event="schedule")
                self.assertEqual((status, summary), (1, ""))
                self.assertIn(f"::{rule}: ", said)
        # One beside it that the push opened fails it all the same, and so does another query of its kind.
        self.assertEqual(self.ends([self.alert(119, ALONE), self.alert(8)])[0], 1)
        self.assertEqual(self.ends([self.alert(9, "actions/cache-poisoning/new")])[0], 1)

    def test_an_alert_no_analysis_can_place_counts_as_opened(self):
        for given in [{"base": ""}, {"analyses": ()}, {"analyses": ({"id": 1, "commit_sha": HEAD, "error": ""},)},
                      {"analyses": ({"id": 1, "commit_sha": BASE, "error": "it broke"},)}]:
            with self.subTest(given=given):
                self.assertEqual(self.ends([self.alert(7)], held=(7,), **given)[0], 1)

    def test_no_open_alert_passes_every_run(self):
        for event in ("push", "schedule"):
            with self.subTest(event=event):
                status, said, summary = self.ends([], event=event)
                self.assertEqual((status, summary), (0, ""))
                self.assertIn("this run fails for 0", said)


class Analyses(unittest.TestCase):
    def test_a_commit_s_analyses_are_looked_for_past_the_first_page_and_not_for_ever(self):
        def pages(*given: list[dict]) -> tuple[list[dict], int]:
            with unittest.mock.patch.object(codeql, "ask", side_effect=[*given]) as asked:
                return codeql.analyses("t", "acme/app", REF, BASE), asked.call_count
        other = [{"id": 2, "commit_sha": HEAD}] * 100
        mine = {"id": 1, "commit_sha": BASE}
        self.assertEqual(pages(other, [mine]), ([mine], 2))
        self.assertEqual(pages(other[:3]), ([], 1))
        self.assertEqual(pages(*[other] * 9), ([], codeql.PAGES))

    def test_an_alert_s_number_is_read_from_the_sarif(self):
        sarif = json.loads('{"runs": [{"results": [{"properties": {"github/alertNumber": 97}}, {"ruleId": "x"}]}, {}]}')
        self.assertEqual(codeql.numbers(sarif), {97})
        self.assertEqual(codeql.numbers({}), set())


class Report(unittest.TestCase):
    def test_an_alert_is_named_with_its_place_rule_and_link(self):
        self.assertEqual(codeql.report([alert("packages/ts/http/src/link.ts")]), [
            "::error file=packages/ts/http/src/link.ts,line=4::js/polynomial-redos: may run slow "
            "(https://x/packages/ts/http/src/link.ts)"])


class Workflow(unittest.TestCase):
    def test_codeql_yml_reads_the_configuration(self):
        text = (codeql.ROOT / ".github/workflows/codeql.yml").read_text()
        self.assertIn("config-file: ./.github/codeql/codeql-config.yml", text)
        self.assertIn("run: python3 .github/scripts/codeql.py", text)

    def test_a_push_is_held_against_the_last_that_passed_and_the_weekly_run_against_nothing(self):
        text = (codeql.ROOT / ".github/workflows/codeql.yml").read_text()
        job = text[text.index("\n  alerts:\n"):]
        self.assertIn("      - id: base\n        if: ${{ github.event_name == 'push' }}\n", job)
        # No commit to fall back on: where no push passed, a push fails for every alert.
        self.assertIn('base="$(.github/scripts/green-base.sh alerts "")"', job)
        self.assertIn("          WORKFLOW: codeql.yml\n", job)
        self.assertIn("          EVENT: ${{ github.event_name }}\n          BASE: ${{ steps.base.outputs.base }}\n", job)
        self.assertRegex(text, r'(?m)^  schedule:\n    - cron: "0 6 \* \* 2"$')
        self.assertRegex(text, r"(?m)^  workflow_dispatch:$")


if __name__ == "__main__":
    unittest.main()
