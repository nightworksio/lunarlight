"""sonar-open.sh's reading of SonarCloud for a pull request and for main,
with a `curl` that answers as SonarCloud would and asks nothing of it:
python3 -m unittest discover .github/scripts"""
import json
import os
import pathlib
import stat
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "sonar-open.sh"
COMMIT = "c5e1170919467faac4cfbca8c8cda6f5c2555caa"
OTHER = "0a516c1ac0000000000000000000000000000000"

# What stands in for curl: it answers a URL by the first pattern of ANSWERS
# found in it, with that pattern's next answer and its last one from then
# on, writes each URL asked to ASKED, and takes the options sonar-open.sh
# passes as curl does: `--output`, `--write-out` and `--fail`.
CURL = r'''#!/usr/bin/env python3
import json, os, pathlib, sys
args = sys.argv[1:]
url = next(arg for arg in args if arg.startswith("https://"))
with open(os.environ["ASKED"], "a") as asked:
    asked.write(url + "\n")
status, body = 404, "{}"
for at, (pattern, answers) in enumerate(json.loads(pathlib.Path(os.environ["ANSWERS"]).read_text())):
    if pattern in url:
        count = pathlib.Path(os.environ["ASKED"] + f".{at}")
        turn = int(count.read_text()) if count.exists() else 0
        count.write_text(str(turn + 1))
        status, body = answers[min(turn, len(answers) - 1)]
        break
failed = "--fail" in args and status >= 400
if not failed:
    if "--output" in args:
        pathlib.Path(args[args.index("--output") + 1]).write_text(body)
    else:
        sys.stdout.write(body)
if "--write-out" in args:
    sys.stdout.write(args[args.index("--write-out") + 1].replace("%{http_code}", str(status)))
sys.exit(22 if failed else 0)
'''

PASSED = {"projectStatus": {"status": "OK", "conditions": []}}
FAILED = {"projectStatus": {"status": "ERROR", "conditions": [
    {"status": "ERROR", "metricKey": "new_violations", "comparator": "GT", "errorThreshold": "0",
     "actualValue": "2"}]}}
ISSUE = {"rule": "php:S1808", "component": "nightworksio_lunarlight:packages/php/a.stub.php", "line": 4,
         "message": "Move this open curly brace to the beginning of the next line.",
         "creationDate": "2020-01-01T00:00:00+0000"}
FOUND = "::error file=packages/php/a.stub.php,line=4::php:S1808: Move this open curly brace"


def page(issues: list[dict], total: int | None = None) -> dict:
    return {"paging": {"pageIndex": 1, "pageSize": 500, "total": len(issues) if total is None else total},
            "issues": issues}


def answers(issues: object = None, gate: object = None, analysed: object = COMMIT, project: int = 200,
            more: list | None = None) -> list:
    """What SonarCloud answers: the project, the commit its latest analysis
    of the pull request 7 and of main is of, the gate, and the open issues."""
    return [
        *(more or []),
        ["api/components/show", [[project, "{}"]]],
        ["api/project_pull_requests/list", [[200, json.dumps({"pullRequests": [
            {"key": "70", "commit": {"sha": OTHER}}, {"key": "7", "commit": {"sha": analysed}}]})]]],
        ["api/project_branches/list", [[200, json.dumps({"branches": [
            {"name": "next", "isMain": False, "commit": {"sha": OTHER}},
            {"name": "main", "isMain": True, "commit": {"sha": analysed}}]})]]],
        ["api/qualitygates/project_status", [[200, json.dumps(PASSED if gate is None else gate)]]],
        ["api/issues/search", [[200, json.dumps(page([]) if issues is None else issues)]]],
    ]


class Open(unittest.TestCase):
    def run_script(self, given: list, pull_request: str, tries: str = "1") -> tuple[int, str, list[str]]:
        with tempfile.TemporaryDirectory() as made:
            root = pathlib.Path(made)
            curl = root / "bin" / "curl"
            curl.parent.mkdir()
            curl.write_text(CURL)
            curl.chmod(curl.stat().st_mode | stat.S_IXUSR)
            (root / "answers.json").write_text(json.dumps(given))
            asked = root / "asked"
            asked.write_text("")
            # No token is among them: the answers are public, and GitHub is asked nothing.
            env = {"PATH": f"{curl.parent}{os.pathsep}{os.environ['PATH']}", "PROJECT": "nightworksio_lunarlight",
                   "COMMIT": COMMIT, "PULL_REQUEST": pull_request, "SONAR_TRIES": tries, "SONAR_PAUSE": "0",
                   "ANSWERS": str(root / "answers.json"), "ASKED": str(asked)}
            ran = subprocess.run(["bash", str(SCRIPT)], env=env, capture_output=True, text=True, check=False)
            return ran.returncode, ran.stdout, asked.read_text().split()

    def test_a_pull_request_with_no_open_issue_passes(self):
        code, printed, asked = self.run_script(answers(), "7")
        self.assertEqual((code, printed), (0, "sonar: SonarCloud holds no open issue, and the quality gate passed.\n"))
        self.assertEqual(asked, [
            "https://sonarcloud.io/api/components/show?component=nightworksio_lunarlight",
            "https://sonarcloud.io/api/project_pull_requests/list?project=nightworksio_lunarlight",
            "https://sonarcloud.io/api/qualitygates/project_status?projectKey=nightworksio_lunarlight&pullRequest=7",
            "https://sonarcloud.io/api/issues/search?componentKeys=nightworksio_lunarlight&pullRequest=7"
            "&resolved=false&ps=500&p=1",
        ])

    def test_main_with_no_open_issue_passes(self):
        code, printed, asked = self.run_script(answers(), "")
        self.assertEqual((code, printed), (0, "sonar: SonarCloud holds no open issue, and the quality gate passed.\n"))
        self.assertEqual(asked, [
            "https://sonarcloud.io/api/components/show?component=nightworksio_lunarlight",
            "https://sonarcloud.io/api/project_branches/list?project=nightworksio_lunarlight",
            "https://sonarcloud.io/api/qualitygates/project_status?projectKey=nightworksio_lunarlight&branch=main",
            "https://sonarcloud.io/api/issues/search?componentKeys=nightworksio_lunarlight&branch=main"
            "&resolved=false&ps=500&p=1",
        ])

    def test_one_open_issue_fails_a_pull_request_and_main_however_old_it_is(self):
        for pull_request in ["7", ""]:
            with self.subTest(pull_request=pull_request):
                code, printed, _ = self.run_script(answers(page([ISSUE])), pull_request)
                self.assertEqual(code, 1)
                self.assertIn(FOUND, printed)
                self.assertIn("::error::SonarCloud holds 1 findings this run answers for.", printed)

    def test_a_gate_that_is_not_ok_fails_with_no_open_issue(self):
        for pull_request in ["7", ""]:
            for gate in [FAILED, {"projectStatus": {"status": "NONE"}}]:
                with self.subTest(pull_request=pull_request, gate=gate):
                    code, printed, _ = self.run_script(answers(gate=gate), pull_request)
                    self.assertEqual(code, 1)
                    self.assertIn("::error::SonarCloud's quality gate", printed)

    def test_an_analysis_that_never_reports_the_commit_fails_and_nothing_is_read(self):
        missing = [["api/project_pull_requests/list", [[200, '{"pullRequests": []}']]],
                   ["api/project_branches/list", [[200, '{"branches": []}']]]]
        unanswered = [["api/project_pull_requests/list", [[500, "{}"]]], ["api/project_branches/list", [[500, "{}"]]]]
        for pull_request, scope in [["7", "pullRequest=7"], ["", "branch=main"]]:
            for given, of in [[answers(page([]), analysed=OTHER), OTHER], [answers(more=missing), "nothing"],
                              [answers(more=unanswered), "nothing"]]:
                with self.subTest(pull_request=pull_request, of=of):
                    code, printed, asked = self.run_script(given, pull_request, tries="2")
                    self.assertEqual((code, printed), (1, (
                        f"::error::SonarCloud did not finish analysing {COMMIT}; its latest analysis "
                        f"({scope}) is of {of}.\n")))
                    self.assertEqual(len(asked), 3, "the project, and the analysis twice")
                    self.assertEqual([url for url in asked if "issues" in url or "qualitygates" in url], [])

    def test_the_analysis_is_waited_for_as_often_as_tries_says(self):
        def late(key: str, name: str) -> list:
            return [f"api/{name}/list", [
                [200, json.dumps({key: [{"key": "7", "isMain": True, "commit": {"sha": OTHER}}]})],
                [200, json.dumps({key: [{"key": "7", "isMain": True, "commit": {"sha": COMMIT}}]})]]]

        more = [late("pullRequests", "project_pull_requests"), late("branches", "project_branches")]
        for pull_request in ["7", ""]:
            with self.subTest(pull_request=pull_request):
                self.assertEqual(self.run_script(answers(more=more), pull_request, tries="2")[0], 0)
                self.assertEqual(self.run_script(answers(more=more), pull_request, tries="1")[0], 1)

    def test_every_page_of_open_issues_is_read_and_no_page_past_the_last(self):
        two = [["ps=500&p=1", [[200, json.dumps(page([ISSUE] * 500, 501))]]],
               ["ps=500&p=2", [[200, json.dumps(page([ISSUE], 501))]]]]
        code, printed, asked = self.run_script(answers(more=two), "")
        self.assertEqual(code, 1)
        self.assertIn("::error::SonarCloud holds 501 findings this run answers for.", printed)
        self.assertEqual([url[-4:] for url in asked if "issues/search" in url], ["&p=1", "&p=2"])
        code, printed, asked = self.run_script(answers(page([ISSUE] * 500)), "7")
        self.assertIn("::error::SonarCloud holds 500 findings this run answers for.", printed)
        self.assertEqual([url[-4:] for url in asked if "issues/search" in url], ["&p=1"])

    def test_an_answer_that_is_no_page_of_issues_or_no_gate_fails(self):
        for issues in [{"errors": [{"msg": "no"}]}, {"issues": [], "paging": {}}, {"paging": {"total": 0}},
                       {"issues": {}, "paging": {"total": 0}}]:
            with self.subTest(issues=issues):
                code, printed, _ = self.run_script(answers(issues), "7")
                self.assertEqual((code, printed), (1, (
                    "::error::SonarCloud's answer to the search for open issues (pullRequest=7, page 1) is no "
                    "page of issues.\n")))
        refused = [["api/issues/search", [[503, "{}"]]]]
        self.assertNotEqual(self.run_script(answers(more=refused), "")[0], 0)
        refused = [["api/qualitygates/project_status", [[503, "{}"]]]]
        self.assertNotEqual(self.run_script(answers(more=refused), "")[0], 0)
        code, printed, _ = self.run_script(answers(gate={}), "")
        self.assertEqual(code, 1)
        self.assertIn("SonarCloud's quality gate is not given, not OK", printed)

    def test_a_project_sonarcloud_does_not_have_or_will_not_answer_for_fails_and_nothing_is_read(self):
        for pull_request in ["7", ""]:
            with self.subTest(pull_request=pull_request):
                code, printed, asked = self.run_script(answers(project=404), pull_request)
                self.assertEqual((code, printed), (1, (
                    "::error::SonarCloud has no project nightworksio_lunarlight, so nothing was analysed and "
                    "nothing was read. The project is the owner's to create, with automatic analysis on.\n")))
                self.assertEqual(asked, ["https://sonarcloud.io/api/components/show?component=nightworksio_lunarlight"])
                code, printed, asked = self.run_script(answers(project=500), pull_request)
                self.assertEqual((code, printed), (1, (
                    "::error::SonarCloud answered 500 when asked for the project nightworksio_lunarlight.\n")))
                self.assertEqual(len(asked), 1)


if __name__ == "__main__":
    unittest.main()
