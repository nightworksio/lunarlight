"""trust.py, which sets the trusted publisher of each crate and package a
release publishes, over a crates.io and an npm made here: python3 -m
unittest discover .github/scripts"""
import http.server
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import unittest

HERE = pathlib.Path(__file__).resolve().parent
OURS = {"repository_owner": "nightworksio", "repository_name": "lunarlight", "workflow_filename": "release.yml",
        "environment": "crates"}
METADATA = {"workspace_members": ["a", "b"], "workspace_root": ".", "target_directory": "target", "packages": [
    {"id": name, "name": name, "version": "0.1.0", "publish": None, "manifest_path": f"crates/{name}/Cargo.toml",
     "dependencies": []} for name in ("a", "b")]}
# A cargo that answers `metadata` with METADATA in the repository's root,
# and with a workspace that publishes nothing in each of its own.
CARGO = """#!/usr/bin/env python3
import json, os, pathlib
if pathlib.Path.cwd() == pathlib.Path(os.environ["ROOT"]):
    print(open(os.environ["METADATA"]).read())
else:
    print(json.dumps({"workspace_members": [], "packages": [], "workspace_root": ".", "target_directory": "t"}))
"""
# An npm whose `trust list` answers by TRUSTED, and that says how it was called.
NPM = """#!/usr/bin/env python3
import json, os, sys
arguments = sys.argv[1:]
with open(os.environ["CALLS"], "a") as calls:
    calls.write(" ".join(arguments) + "\\n")
if arguments[:2] == ["trust", "list"]:
    # A JSON document for each, one after another, as npm writes them.
    for each in json.loads(os.environ["TRUSTED"]).get(arguments[2], []):
        print(each if isinstance(each, str) else json.dumps(each, indent=2) + "\\n")
    sys.exit(int(os.environ.get("UNSAID", "0")))
"""


class Trust(unittest.TestCase):
    def setUp(self):
        self.top = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        (self.top / "bin").mkdir()
        for tool, text in (("cargo", CARGO), ("npm", NPM)):
            (self.top / "bin" / tool).write_text(text)
            (self.top / "bin" / tool).chmod(0o755)
        (self.top / "metadata.json").write_text(json.dumps(METADATA))
        self.calls = self.top / "calls"

    def trusted(self, *command: str, **variables: str) -> subprocess.CompletedProcess:
        environment = {**os.environ, "PATH": f"{self.top / 'bin'}{os.pathsep}{os.environ['PATH']}",
                       "CARGO": str(self.top / "bin/cargo"), "METADATA": str(self.top / "metadata.json"),
                       "ROOT": str(HERE.parents[1]),
                       "CALLS": str(self.calls), **variables}
        return subprocess.run([sys.executable, str(HERE / "trust.py"), *command], env=environment,
                              capture_output=True, text=True, check=False)

    def test_each_crate_without_this_publisher_is_given_it(self):
        asked = []

        class Registry(http.server.BaseHTTPRequestHandler):
            def answer(self, body: dict):
                text = json.dumps(body).encode()
                self.send_response(200)
                self.send_header("Content-Length", str(len(text)))
                self.end_headers()
                self.wfile.write(text)

            def do_GET(self):
                asked.append(("GET", self.path, self.headers["Authorization"]))
                held = [OURS | {"crate": "a"}] if self.path.endswith("crate=a") else [OURS | {"environment": None}]
                self.answer({"github_configs": held})

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                asked.append(("POST", self.path, body))
                self.answer({"github_config": body["github_config"]})

            def log_message(self, *_):
                pass

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Registry)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        ran = self.trusted("crates", CRATES_IO=f"http://127.0.0.1:{server.server_port}", CRATES_IO_TOKEN="a-token")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertIn("a is published by release.yml already", ran.stdout)
        endpoint = "/api/v1/trusted_publishing/github_configs"
        self.assertEqual(asked, [
            ("GET", f"{endpoint}?crate=a", "a-token"),
            ("GET", f"{endpoint}?crate=b", "a-token"),
            ("POST", endpoint, {"github_config": OURS | {"crate": "b"}}),
        ])
        self.assertNotIn("a-token", ran.stdout + ran.stderr)
        self.assertEqual(self.trusted("crates").returncode, 1)

    def test_each_package_without_a_publisher_is_given_this_one_and_one_with_another_is_named(self):
        root = HERE.parents[1]
        names = [json.loads(path.read_text())["name"] for path in sorted(root.glob("packages/ts/*/package.json"))]
        names.append("@nightworksio/lunarlight-wasm")
        trusted = {names[0]: [self.STAGES],
                   names[1]: [{"file": "publish.yml", "environment": None}]}
        ran = self.trusted("npm", TRUSTED=json.dumps(trusted))
        self.assertEqual(ran.returncode, 1)
        self.assertIn(f"{names[1]} has another trusted publisher", ran.stderr)
        made = [line for line in self.calls.read_text().splitlines() if line.startswith("trust github")]
        self.assertEqual(len(made), len(names) - 2)
        self.assertEqual(made[0], f"trust github {names[2]} --repo nightworksio/lunarlight --file release.yml "
                                  "--env npm --allow-stage-publish --yes")
        self.assertIn("@nightworksio/lunarlight-wasm", made[-1])

    STAGES = {"id": "7", "type": "github", "repository": "nightworksio/lunarlight", "file": "release.yml", "environment": "npm", "permissions": ["createStagedPackage"]}

    def test_a_publisher_of_another_repository_or_of_none_named_is_not_ours(self):
        root = HERE.parents[1]
        name = json.loads(min(root.glob("packages/ts/*/package.json")).read_text())["name"]
        unnamed = {key: value for key, value in self.STAGES.items() if key != "repository"}
        for why, held in [("another's", [self.STAGES | {"repository": "someone/lunarlight"}]),
                          ("another of the owner's", [self.STAGES | {"repository": "nightworksio/other"}]),
                          ("no repository", [unnamed]),
                          ("another beside ours", [self.STAGES, self.STAGES | {"repository": "someone/else"}]),
                          ("what cannot be read", ["npm warn"])]:
            for again in ([], ["again"]):
                with self.subTest(why, again=again):
                    self.calls.unlink(missing_ok=True)
                    ran = self.trusted("npm", *again, TRUSTED=json.dumps({name: held}))
                    self.assertEqual(ran.returncode, 1)
                    self.assertIn(f"no trusted publisher was set for {name}\n", ran.stderr)
                    made = [line for line in self.calls.read_text().splitlines() if line.startswith(f"trust github {name} ")]
                    self.assertEqual(made, [])
        self.assertEqual(self.trusted("npm", TRUSTED="{}", UNSAID="1").returncode, 1)

    def test_a_publisher_that_may_do_more_than_stage_is_named_and_one_set_again_is_taken_off_first(self):
        root = HERE.parents[1]
        name = json.loads(min(root.glob("packages/ts/*/package.json")).read_text())["name"]
        both = self.STAGES | {"permissions": ["createPackage", "createStagedPackage"]}
        ran = self.trusted("npm", TRUSTED=json.dumps({name: [both]}))
        self.assertEqual(ran.returncode, 1)
        self.assertIn(f"{name} has another trusted publisher", ran.stderr)
        self.calls.unlink()
        ran = self.trusted("npm", "again", TRUSTED=json.dumps({name: [both]}))
        self.assertEqual(ran.returncode, 0, ran.stderr)
        own = [line for line in self.calls.read_text().splitlines() if name in line.split()]
        self.assertEqual([line.split()[1] for line in own], ["list", "revoke", "github"])
        self.assertEqual(own[1], f"trust revoke {name} --id=7")
        # One of another workflow is never taken off.
        self.calls.unlink()
        other = self.STAGES | {"file": "publish.yml"}
        self.assertEqual(self.trusted("npm", "again", TRUSTED=json.dumps({name: [other]})).returncode, 1)
        self.assertNotIn("revoke", self.calls.read_text())

    def test_a_command_it_does_not_know_is_refused(self):
        for command in (["pypi"], ["crates", "again"], ["npm", "anew"], []):
            self.assertEqual(self.trusted(*command).returncode, 2)


if __name__ == "__main__":
    unittest.main()
