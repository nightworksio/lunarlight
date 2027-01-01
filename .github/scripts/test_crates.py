"""crates.py, which publishes the workspace's crates to crates.io in order and
goes on where a run stopped, over a cargo, an index and a registry made here:
python3 -m unittest discover .github/scripts"""
import hashlib
import http.server
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import threading
import tomllib
import unittest
from unittest import mock
from datetime import UTC, datetime, timedelta

import crates

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
# A cargo that says how it was called, and in which workspace where it is
# not ROOT, answers `metadata` with METADATA in ROOT and with the
# metadata.json of any other workspace, and refuses a crate's first publish
# as crates.io refuses one over its rate where REFUSE names it, once. A
# packed crate is LICENSED's text, a .crate that holds the licences, or one
# that lacks them, in the workspace's target/package.
CARGO = """#!/usr/bin/env python3
import json, os, pathlib, sys
arguments = sys.argv[1:]
root, here = pathlib.Path(os.environ["ROOT"]), pathlib.Path.cwd()
with open(os.environ["CALLS"], "a") as calls:
    calls.write(" ".join(arguments) + " token=" + os.environ.get("CARGO_REGISTRY_TOKEN", "")
                + "".join(" " + name for name in os.environ if name.startswith("ACTIONS_ID_TOKEN"))
                + ("" if here == root else f" in={here.relative_to(root)}") + "\\n")
if arguments[0] == "metadata":
    print(open(os.environ["METADATA"] if here == root else "metadata.json").read())
    sys.exit(0)
names = [arguments[at + 1] for at, each in enumerate(arguments) if each == "-p"]
name = names[0]
if arguments[0] == "package":
    target = pathlib.Path(os.environ["LICENSED"])
    out = here / "target/package"
    out.mkdir(parents=True, exist_ok=True)
    for each in names:
        (out / f"{each}-0.1.0.crate").write_bytes(target.read_bytes())
    sys.exit(int(os.environ.get("FAIL_PACKAGE", "0")))
refused = pathlib.Path(os.environ["CALLS"] + "." + name)
if os.environ.get("REFUSE") == name and not refused.exists():
    refused.write_text("")
    print("error: failed to publish: the remote server responded with an error (status 429 Too Many Requests): "
          "You have published too many new crates in a short period of time. Please try again after "
          + os.environ["AFTER"] + " and see https://crates.io/docs/rate-limits for more details.", file=sys.stderr)
    sys.exit(101)
sys.exit(int(os.environ.get("FAIL_" + name.replace("-", "_"), "0")))
"""


def package(name: str, needs=(), tested_with=(), publish=None) -> dict:
    dependencies = [{"name": need, "kind": None} for need in needs]
    dependencies += [{"name": test, "kind": "dev"} for test in tested_with]
    return {"id": f"path+file:///{name}#0.1.0", "name": name, "version": "0.1.0", "publish": publish,
            "manifest_path": f"crates/{name}/Cargo.toml", "dependencies": dependencies}


def workspace(packages: list[dict], root: str = "/r", members=None) -> dict:
    return {"workspace_members": [p["id"] for p in packages] if members is None else members,
            "packages": packages, "workspace_root": root, "target_directory": f"{root}/target"}


WORKSPACE = [
    package("lunarlight-secret", tested_with=["lunarlight-testkit"]),
    package("lunarlight-crypto", needs=["lunarlight-secret", "serde"], tested_with=["lunarlight-crypto-rustcrypto"]),
    package("lunarlight-crypto-rustcrypto", needs=["lunarlight-crypto"]),
    package("lunarlight-redact", needs=["lunarlight-secret"], tested_with=["lunarlight-crypto-rustcrypto"]),
    package("lunarlight-testkit", needs=["lunarlight-secret"], publish=[]),
]


class Order(unittest.TestCase):
    def test_a_crate_comes_after_what_it_needs_and_what_it_is_tested_with_where_it_can(self):
        found = crates.ordered(crates.published(workspace(WORKSPACE)))
        self.assertEqual([(crate.name, left) for crate, left in found], [
            ("lunarlight-secret", []),
            ("lunarlight-crypto", ["lunarlight-crypto-rustcrypto"]),
            ("lunarlight-crypto-rustcrypto", []),
            ("lunarlight-redact", []),
        ])

    def test_a_circle_of_crates_that_need_each_other_is_refused(self):
        circle = crates.published(workspace([package("a", needs=["b"]), package("b", needs=["a"])]))
        with self.assertRaisesRegex(crates.Stop, "a, b depend on each other"):
            crates.ordered(circle)

    def test_a_package_of_another_workspace_is_not_published(self):
        found = crates.published(workspace(WORKSPACE, members=[]))
        self.assertEqual(found, {})

    def test_a_workspace_of_its_own_is_packed_after_the_workspaces_whose_crates_it_takes(self):
        apart = [package("lunarlight-secret-fastly", needs=["lunarlight-secret"], tested_with=["lunarlight-redact"])]
        later = [package("lunarlight-a-fastly", needs=["lunarlight-secret-fastly"])]
        found = crates.ordered(crates.published(workspace(later, "/r/standalone/a"), workspace(WORKSPACE),
                                                workspace(apart, "/r/standalone/b")))
        names = [crate.name for crate, _ in found]
        self.assertLess(names.index("lunarlight-redact"), names.index("lunarlight-secret-fastly"))
        self.assertLess(names.index("lunarlight-secret-fastly"), names.index("lunarlight-a-fastly"))
        crates.ROOT = pathlib.Path("/r")
        self.addCleanup(setattr, crates, "ROOT", ROOT)
        self.assertEqual([(str(at), [crate.name for crate in group]) for at, group in crates.packs(found)], [
            ("/r", ["lunarlight-secret", "lunarlight-crypto", "lunarlight-crypto-rustcrypto", "lunarlight-redact"]),
            ("/r/standalone/b", ["lunarlight-secret-fastly"]),
            ("/r/standalone/a", ["lunarlight-a-fastly"]),
        ])
        secret = next(crate for crate, _ in found if crate.name == "lunarlight-secret")
        self.assertEqual(secret.archive(), pathlib.Path("/r/target/package/lunarlight-secret-0.1.0.crate"))
        self.assertEqual(crates.patched([secret]), [
            "--config", 'patch.crates-io.lunarlight-secret.path="/r/target/package/lunarlight-secret-0.1.0"'])

    def test_a_crate_two_workspaces_publish_or_workspaces_that_take_each_other_are_refused(self):
        twice = (workspace(WORKSPACE), workspace(WORKSPACE[:1], "/r/standalone/a"))
        with self.assertRaisesRegex(crates.Stop, "two workspaces publish a crate lunarlight-secret"):
            crates.published(*twice)
        a = workspace([package("a"), package("c", needs=["b"])], "/r/standalone/a")
        b = workspace([package("b", needs=["a"])], "/r/standalone/b")
        order = crates.ordered(crates.published(a, b))
        with self.assertRaisesRegex(crates.Stop, "/r/standalone/a, /r/standalone/b take each other's crates"):
            crates.packs(order)

    def test_a_dev_dependency_by_its_path_alone_is_no_crate_to_wait_for(self):
        a, b = package("lunarlight-a", tested_with=["lunarlight-b"]), package("lunarlight-b", needs=["lunarlight-a"])
        a["dependencies"][0] |= {"path": "/r/crates/lunarlight-b", "req": "*"}
        order = crates.ordered(crates.published(workspace([a, b])))
        self.assertEqual([(crate.name, left) for crate, left in order], [("lunarlight-a", []), ("lunarlight-b", [])])
        a["dependencies"][0]["req"] = "^0.1.0"
        order = crates.ordered(crates.published(workspace([a, b])))
        self.assertEqual(order[0][1], ["lunarlight-b"])

    def test_the_index_keeps_a_crate_where_cargo_looks(self):
        self.assertEqual([crates.index_path(name) for name in ("a", "ab", "abc", "Lunarlight-x")],
                         ["1/a", "2/ab", "3/a/abc", "lu/na/lunarlight-x"])

    def test_a_refusal_for_the_rate_says_when_to_try_again(self):
        said = "Please try again after Thu, 31 Dec 2026 10:20:00 GMT and see"
        self.assertEqual(crates.again(said), datetime(2026, 12, 31, 10, 20, tzinfo=UTC))
        self.assertIsNone(crates.again("no known crate named `lunarlight-x`"))

    def test_a_dev_dependency_is_left_out_of_the_tables_it_is_in_alone(self):
        manifest = ('[dependencies]\nlunarlight-a.workspace = true\n\n[dev-dependencies]\n'
                    'lunarlight-a.workspace = true\nlunarlight-b = { workspace = true, features = ["x"] }\n'
                    '[target.\'cfg(unix)\'.dev-dependencies]\nlunarlight-a.workspace = true\n')
        self.assertEqual(crates.without(manifest, ["lunarlight-a"]),
                         '[dependencies]\nlunarlight-a.workspace = true\n\n[dev-dependencies]\n'
                         'lunarlight-b = { workspace = true, features = ["x"] }\n'
                         '[target.\'cfg(unix)\'.dev-dependencies]\n')
        with self.assertRaisesRegex(crates.Stop, "no dev-dependency lunarlight-c"):
            crates.without(manifest, ["lunarlight-c"])


class Workspace(unittest.TestCase):
    def test_every_crate_published_says_what_crates_io_asks_and_needs_only_crates_published(self):
        root = tomllib.loads((ROOT / "Cargo.toml").read_text())
        inherited = root["workspace"]["package"]
        declared = root["workspace"]["dependencies"]
        manifests = {}
        for member in root["workspace"]["members"]:
            for path in sorted(ROOT.glob(f"{member}/Cargo.toml")):
                manifest = tomllib.loads(path.read_text())
                manifests[manifest["package"]["name"]] = (path, manifest)

        def says(manifest: dict, key: str):
            value = manifest["package"].get(key)
            return inherited.get(key) if isinstance(value, dict) and value.get("workspace") else value

        out = {name for name, (_, manifest) in manifests.items() if says(manifest, "publish") is False}
        self.assertEqual(sorted(out), ["lunarlight-arch", "lunarlight-bridge", "lunarlight-c", "lunarlight-check",
                                       "lunarlight-wasm", "lunarlight-wit",
                                       "lunarlight-wit-component"])
        for name, (path, manifest) in manifests.items():
            if name in out:
                continue
            with self.subTest(crate=name):
                for key in ("description", "license", "repository"):
                    self.assertTrue(says(manifest, key), key)
                self.assertTrue((path.parent / (manifest["package"].get("readme") or "README.md")).is_file())
                for table in (manifest.get("dependencies", {}), manifest.get("build-dependencies", {}),
                              *[t.get(k, {}) for t in manifest.get("target", {}).values()
                                for k in ("dependencies", "build-dependencies")]):
                    for key in table:
                        self.assertNotIn(key, out, f"{name} needs {key}, which is never published")
        asked = [(f"declared {key}", key, value) for key, value in declared.items()]
        standalone = sorted((ROOT / crates.STANDALONE).glob("*/Cargo.toml"))
        self.assertEqual(len(standalone), 3)
        for path in standalone:
            manifest = tomllib.loads(path.read_text())
            self.assertEqual(manifest["workspace"]["package"], inherited)
            for table in (manifest.get("dependencies", {}), manifest.get("dev-dependencies", {}),
                          *[t.get(k, {}) for t in manifest.get("target", {}).values()
                            for k in ("dependencies", "dev-dependencies")]):
                asked += [(f"{path.parent.name} {key}", key, value) for key, value in table.items()]
        for where, key, value in asked:
            if isinstance(value, dict) and "path" in value:
                with self.subTest(asked=where):
                    if key in out or key == "lunarlight-testkit":
                        self.assertNotIn("version", value, "a dev-dependency cargo drops from what it publishes")
                    else:
                        self.assertEqual(value.get("version"), inherited["version"])


class Testkit(unittest.TestCase):
    TESTKIT = ROOT / "crates/lunarlight-testkit"

    def test_every_file_it_is_built_of_is_in_its_directory(self):
        for path in sorted(self.TESTKIT.rglob("*.rs")):
            for named in re.findall(r'include_(?:str|bytes)!\(\s*"([^"]+)"', path.read_text()):
                with self.subTest(path=path.name, named=named):
                    file = (path.parent / named).resolve()
                    self.assertTrue(file.is_relative_to(self.TESTKIT), "a package holds nothing from outside it")
                    self.assertTrue(file.is_file())

    def test_each_key_it_carries_is_crypto_s(self):
        carried = sorted((self.TESTKIT / "fixtures").iterdir())
        self.assertEqual(len(carried), 4)
        for path in carried:
            with self.subTest(path=path.name):
                self.assertEqual(path.read_bytes(),
                                 (ROOT / "crates/lunarlight-crypto/fixtures" / path.name).read_bytes())


class Publish(unittest.TestCase):
    def setUp(self):
        self.top = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.index = self.top / "index"
        self.calls = self.top / "calls"
        (self.top / "bin").mkdir()
        (self.top / "bin/cargo").write_text(CARGO)
        (self.top / "bin/cargo").chmod(0o755)
        self.root = self.top / "repository"
        (self.root / ".github/scripts").mkdir(parents=True)
        for script in ("crates.py", "licences.py", "third_party.py"):
            (self.root / ".github/scripts" / script).write_text((HERE / script).read_text())
        for name in ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md"):
            (self.root / name).write_text(f"{name}\n")
        packages = [package("lunarlight-a"),
                    package("lunarlight-b", needs=["lunarlight-a"], tested_with=["lunarlight-c"]),
                    package("lunarlight-c", needs=["lunarlight-b"])]
        for each in packages:
            each["manifest_path"] = str(self.root / each["manifest_path"])
            pathlib.Path(each["manifest_path"]).parent.mkdir(parents=True)
            pathlib.Path(each["manifest_path"]).write_text(
                f'[package]\nname = "{each["name"]}"\n\n[dev-dependencies]\nlunarlight-c.workspace = true\n')
        (self.top / "metadata.json").write_text(json.dumps(workspace(packages, str(self.root))))
        import tarfile
        self.licensed = self.top / "licensed.crate"
        with tarfile.open(self.licensed, "w:gz") as archive:
            for name in ("LICENSE-APACHE", "LICENSE-MIT", "NOTICE.md"):
                archive.add(self.root / name, arcname=f"a/{name}")

    def held(self, name: str, *versions: str, sha256: str = ""):
        sha256 = sha256 or hashlib.sha256(self.licensed.read_bytes()).hexdigest()
        path = self.index / crates.index_path(name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("".join(json.dumps({"name": name, "vers": v, "cksum": sha256}) + "\n" for v in versions))

    def published(self, **variables) -> subprocess.CompletedProcess:
        return self.published_by("publish", **variables)

    def published_by(self, command: str, **variables) -> subprocess.CompletedProcess:
        environment = {**os.environ, "CARGO": str(self.top / "bin/cargo"), "CALLS": str(self.calls),
                       "METADATA": str(self.top / "metadata.json"), "ROOT": str(self.root),
                       "LICENSED": str(self.licensed), "CRATES_INDEX": self.index.as_uri(),
                       "CARGO_REGISTRY_TOKEN": "a-token-of-its-own", **variables}
        return subprocess.run([sys.executable, str(self.root / ".github/scripts/crates.py"), command],
                              env=environment, capture_output=True, text=True, check=False)

    def called(self) -> list[str]:
        return [line for line in self.calls.read_text().splitlines() if not line.startswith("metadata")]

    def test_each_crate_the_index_lacks_is_published_in_order_and_the_rest_left(self):
        self.held("lunarlight-a", "0.0.9", "0.1.0")
        ran = self.published()
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertIn("crates.io holds lunarlight-a 0.1.0 already", ran.stdout)
        self.assertEqual(self.called(), [
            "package -p lunarlight-a --allow-dirty --no-verify token=",
            "package -p lunarlight-b --allow-dirty --no-verify token=",
            "publish -p lunarlight-b --allow-dirty --no-verify token=a-token-of-its-own",
            "package -p lunarlight-c --allow-dirty --no-verify token=",
            "publish -p lunarlight-c --allow-dirty --no-verify token=a-token-of-its-own",
        ])
        self.assertIn("lunarlight-b is published without its dev-dependencies lunarlight-c", ran.stdout)
        self.assertNotIn("a-token-of-its-own", ran.stdout + ran.stderr)
        for name in ("lunarlight-b", "lunarlight-c"):
            manifest = self.root / f"crates/{name}/Cargo.toml"
            self.assertIn("lunarlight-c.workspace = true", manifest.read_text())
            self.assertEqual((manifest.parent / "LICENSE-MIT").read_text(), "LICENSE-MIT\n")

    def test_a_crate_of_other_bytes_at_the_version_is_not_taken_for_this_one(self):
        for sha256 in ("0" * 64, "none"):
            with self.subTest(sha256=sha256):
                self.held("lunarlight-a", "0.1.0", sha256=sha256)
                ran = self.published()
                self.assertEqual(ran.returncode, 1)
                self.assertIn("crates.io holds another lunarlight-a 0.1.0 than the one packed here", ran.stdout)
                self.assertFalse(any(line.startswith("publish") for line in self.called()))

    def test_a_crate_published_without_its_dev_dependencies_is_known_by_that_package(self):
        cargo = self.top / "bin/cargo"
        cargo.write_text(CARGO.replace("target.read_bytes())",
                                       'target.read_bytes() + (b"with" if "lunarlight-c.workspace" in '
                                       '(root / f"crates/{each}/Cargo.toml").read_text() else b""))'))
        self.held("lunarlight-a", "0.1.0", sha256=hashlib.sha256(self.licensed.read_bytes() + b"with").hexdigest())
        # Published before lunarlight-c was there, and seen again after.
        self.held("lunarlight-b", "0.1.0")
        self.held("lunarlight-c", "0.1.0", sha256=hashlib.sha256(self.licensed.read_bytes() + b"with").hexdigest())
        ran = self.published()
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertIn("lunarlight-c.workspace = true", (self.root / "crates/lunarlight-b/Cargo.toml").read_text())

    def test_a_dev_dependency_crates_io_holds_is_kept(self):
        self.held("lunarlight-c", "0.0.9")
        manifests = []
        cargo = self.top / "bin/cargo"
        cargo.write_text(CARGO.replace('if arguments[0] == "package":',
                                       'if arguments[0] == "package":\n    print(open(pathlib.Path(os.environ["ROOT"]) / f"crates/{name}/Cargo.toml").read(), file=open(os.environ["CALLS"] + ".m", "a"))'))
        ran = self.published()
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        manifests = pathlib.Path(str(self.calls) + ".m").read_text()
        self.assertEqual(manifests.count("lunarlight-c.workspace = true"), 3)

    def test_a_crate_refused_for_the_rate_is_published_once_it_may_be(self):
        after = (datetime.now(UTC) + timedelta(seconds=1)).strftime("%a, %d %b %Y %H:%M:%S GMT")
        ran = self.published(REFUSE="lunarlight-b", AFTER=after)
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertIn("waiting", ran.stdout)
        self.assertEqual(sum(line.startswith("publish -p lunarlight-b") for line in self.called()), 2)

    def test_a_run_whose_time_is_up_stops_and_the_next_goes_on(self):
        after = (datetime.now(UTC) + timedelta(hours=2)).strftime("%a, %d %b %Y %H:%M:%S GMT")
        output = self.top / "output"
        ran = self.published(REFUSE="lunarlight-b", AFTER=after, DEADLINE="1", GITHUB_OUTPUT=str(output))
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertIn("the next job goes on from here", ran.stdout)
        self.assertEqual(output.read_text(), "left=yes\n")
        self.assertFalse(any(line.startswith("publish -p lunarlight-c") for line in self.called()))
        self.assertIn("lunarlight-c.workspace = true", (self.root / "crates/lunarlight-b/Cargo.toml").read_text())
        output.unlink()
        self.held("lunarlight-a", "0.1.0")
        ran = self.published(GITHUB_OUTPUT=str(output))
        self.assertEqual((ran.returncode, output.read_text()), (0, "left=\n"), ran.stdout + ran.stderr)

    def test_a_token_crates_io_hands_out_is_renewed_before_it_runs_out_and_each_is_given_back(self):
        given, back = iter(["one", "two"]), []
        with mock.patch.dict(os.environ, {"CARGO_REGISTRY_TOKEN": ""}), \
                mock.patch.object(crates, "trusted", lambda: next(given)), \
                mock.patch.object(crates, "taken_back", back.append), \
                mock.patch.object(crates.time, "monotonic") as clock:
            token = crates.Token()
            clock.return_value = 0
            self.assertEqual(token(), "one")
            clock.return_value = crates.RENEWED
            self.assertEqual((token(), back), ("one", []))
            clock.return_value = crates.RENEWED + 1
            self.assertEqual((token(), back), ("two", ["one"]))
            token.close()
            token.close()
        self.assertEqual(back, ["one", "two"])
        # crates.io's token holds for thirty minutes.
        self.assertLess(crates.RENEWED, 30 * 60)

    def test_a_crate_crates_io_refuses_or_packed_without_its_licences_stops_the_run(self):
        ran = self.published(FAIL_lunarlight_a="101")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("crates.io did not take lunarlight-a 0.1.0", ran.stdout)
        self.calls.unlink()
        self.licensed.write_bytes(b"")
        import tarfile
        with tarfile.open(self.licensed, "w:gz") as archive:
            archive.add(self.root / "LICENSE-MIT", arcname="a/LICENSE-MIT")
        ran = self.published()
        self.assertEqual(ran.returncode, 1)
        self.assertIn("is packed without LICENSE-APACHE, NOTICE.md", ran.stderr)
        self.assertFalse(any(line.startswith("publish") for line in self.called()))

    def test_without_a_token_the_run_proves_itself_and_gives_the_token_back(self):
        asked: list[tuple[str, str, str]] = []

        class Registry(http.server.BaseHTTPRequestHandler):
            def answer(self, body: dict):
                text = json.dumps(body).encode()
                self.send_response(200)
                self.send_header("Content-Length", str(len(text)))
                self.end_headers()
                self.wfile.write(text)

            def do_GET(self):
                asked.append(("GET", self.path, self.headers.get("Authorization", "")))
                self.answer({"value": "a-proof"})

            def do_POST(self):
                body = self.rfile.read(int(self.headers["Content-Length"])).decode()
                asked.append(("POST", self.path, body))
                self.answer({"token": "a-handed-token"})

            def do_DELETE(self):
                asked.append(("DELETE", self.path, self.headers.get("Authorization", "")))
                self.send_response(204)
                self.end_headers()

            def log_message(self, *_):
                pass

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Registry)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        here = f"http://127.0.0.1:{server.server_port}"
        ran = self.published(CARGO_REGISTRY_TOKEN="", CRATES_IO=here,
                             ACTIONS_ID_TOKEN_REQUEST_URL=f"{here}/oidc?v=1", ACTIONS_ID_TOKEN_REQUEST_TOKEN="a-bearer")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertEqual(asked, [
            ("GET", "/oidc?v=1&audience=127.0.0.1:%d" % server.server_port, "Bearer a-bearer"),
            ("POST", "/api/v1/trusted_publishing/tokens", '{"jwt": "a-proof"}'),
            ("DELETE", "/api/v1/trusted_publishing/tokens", "Bearer a-handed-token"),
        ])
        self.assertIn("::add-mask::a-handed-token", ran.stdout)
        self.assertEqual(ran.stdout.count("a-handed-token"), 1)
        # cargo is never handed the means to ask for an OIDC token, and the
        # token goes to the upload alone, which builds nothing.
        self.assertEqual([line for line in self.called() if line.startswith("publish")],
                         ["publish -p lunarlight-a --allow-dirty --no-verify token=a-handed-token",
                          "publish -p lunarlight-b --allow-dirty --no-verify token=a-handed-token",
                          "publish -p lunarlight-c --allow-dirty --no-verify token=a-handed-token"])
        self.assertTrue(all(line.endswith(" token=") for line in self.called() if not line.startswith("publish")))

    def apart(self) -> pathlib.Path:
        """A workspace of its own under standalone/, whose crate needs
        lunarlight-b of the root's and is tested with lunarlight-a."""
        directory = self.root / "standalone/lunarlight-d"
        directory.mkdir(parents=True)
        (directory / "Cargo.toml").write_text('[package]\nname = "lunarlight-d"\n')
        crate = package("lunarlight-d", needs=["lunarlight-b"], tested_with=["lunarlight-a"])
        crate["manifest_path"] = str(directory / "Cargo.toml")
        (directory / "metadata.json").write_text(json.dumps(workspace([crate], str(directory))))
        return directory

    def test_a_crate_of_a_workspace_of_its_own_is_published_from_it_after_what_it_takes(self):
        directory = self.apart()
        self.held("lunarlight-a", "0.1.0")
        ran = self.published()
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertEqual(self.called()[-2:], [
            "package -p lunarlight-d --allow-dirty --no-verify token= in=standalone/lunarlight-d",
            "publish -p lunarlight-d --allow-dirty --no-verify token=a-token-of-its-own in=standalone/lunarlight-d",
        ])
        self.assertIn("crates.io holds all 4 crates", ran.stdout)
        self.assertEqual((directory / "LICENSE-MIT").read_text(), "LICENSE-MIT\n")
        plan = self.published_by("plan")
        self.assertEqual(plan.stdout.splitlines(), ["lunarlight-a 0.1.0", "lunarlight-b 0.1.0 without lunarlight-c",
                                                    "lunarlight-c 0.1.0", "lunarlight-d 0.1.0"])

    def test_a_workspace_of_its_own_is_built_from_its_package_with_the_root_s_read_from_theirs(self):
        directory = self.apart()
        ran = self.published_by("verify")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        packages = self.root / "target/package"
        self.assertEqual(self.called(), [
            "package -p lunarlight-a -p lunarlight-b -p lunarlight-c --allow-dirty token=",
            "package -p lunarlight-d --allow-dirty " + " ".join(
                f'--config patch.crates-io.{name}.path="{packages / f"{name}-0.1.0"}"'
                for name in ("lunarlight-a", "lunarlight-b", "lunarlight-c")) + " token= in=standalone/lunarlight-d",
        ])
        self.assertTrue((directory / "target/package/lunarlight-d-0.1.0.crate").is_file())
        self.assertIn("all 4 crates are built from their packages", ran.stdout)

    def test_every_crate_is_built_from_its_package_at_once_with_no_token(self):
        ran = self.published_by("verify", ACTIONS_ID_TOKEN_REQUEST_URL="http://nowhere",
                                ACTIONS_ID_TOKEN_REQUEST_TOKEN="a")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        self.assertEqual(self.called(),
                         ["package -p lunarlight-a -p lunarlight-b -p lunarlight-c --allow-dirty token="])
        self.assertEqual((self.root / "crates/lunarlight-c/LICENSE-MIT").read_text(), "LICENSE-MIT\n")
        self.assertEqual(self.published_by("verify", FAIL_PACKAGE="101").returncode, 1)

    def test_without_a_token_or_a_way_to_prove_itself_nothing_is_published(self):
        ran = self.published(CARGO_REGISTRY_TOKEN="", ACTIONS_ID_TOKEN_REQUEST_URL="")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("CARGO_REGISTRY_TOKEN is not set", ran.stdout)
        self.assertEqual(self.called(), [])

    def test_a_command_it_does_not_know_is_refused(self):
        ran = subprocess.run([sys.executable, str(HERE / "crates.py"), "yank"], capture_output=True, text=True,
                             check=False)
        self.assertEqual(ran.returncode, 2)


if __name__ == "__main__":
    unittest.main()
