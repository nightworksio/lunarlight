"""codeql.py's reading of what CodeQL leaves out, and of the alerts in what
is left: python3 -m unittest discover .github/scripts"""
import unittest

import codeql

GLOBS = codeql.ignored(codeql.CONFIG.read_text())


def alert(path: str) -> dict:
    return {"rule": {"id": "js/polynomial-redos"}, "html_url": f"https://x/{path}",
            "most_recent_instance": {"location": {"path": path, "start_line": 4},
                                     "message": {"text": "may run slow\nagain"}}}


class Ignored(unittest.TestCase):
    def test_test_code_and_fixtures_are_left_out(self):
        for path in ["crates/lunarlight-aws/tests/vectors.rs",
                     "crates/lunarlight-redact/src/gate/tests.rs",
                     "crates/lunarlight-redact/src/fields/tests/fields.rs",
                     "crates/lunarlight-egress/tests/hosted/service.mjs",
                     "crates/lunarlight-crypto/fixtures/rsa.pem",
                     "packages/ts/webhook/test/sign.test.ts",
                     "packages/ts/tools/wasm.ts",
                     "packages/php/redact/tests/RedactTest.php",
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
