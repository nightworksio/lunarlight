"""codeql.py's reading of what CodeQL leaves out, and of the alerts in what
is left: python3 -m unittest discover .github/scripts"""
import io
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


if __name__ == "__main__":
    unittest.main()
