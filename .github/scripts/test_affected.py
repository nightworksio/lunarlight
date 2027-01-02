"""What affected.py says a change reaches, and that the workflows' jobs ask it:
python3 -m unittest discover .github/scripts"""
import contextlib
import importlib.util
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
spec = importlib.util.spec_from_file_location("affected", HERE / "affected.py")
affected = importlib.util.module_from_spec(spec)
spec.loader.exec_module(affected)

GATED = ("ci", "adapters", "php", "python")
# The jobs of ci.yml that run whatever a change reaches: they read the whole
# tree in a minute, or say what the others follow.
ALWAYS = {"bases", "reach", "commits", "compile", "rust", "bench", "unused", "markdown", "lines", "signed-off",
          "package-age", "scripts", "report", "adapters"}
CORE = {"lunarlight-glob"}
# A crate as a command of cargo names it.
PACKAGE = r"-p (lunarlight-[\w-]+)"
HOSTS = {"lunarlight-moth-tokio", "lunarlight-moth-fastly"}


def jobs(workflow: str) -> dict[str, str]:
    text = (ROOT / f".github/workflows/{workflow}.yml").read_text().split("\njobs:\n", 1)[1]
    return dict(re.findall(r"(?m)^  ([\w-]+):\n((?:    .*\n|\n)*)", text))


def reach(paths: list[str], answer: str = "", lock=frozenset(), manifest=frozenset(), asked: list | None = None):
    def ask(known: list[str]) -> str:
        if asked is not None:
            asked.extend(known)
        return answer
    return affected.reached(paths, set(lock), None if manifest is None else set(manifest), ask, ROOT)


def suites(paths: list[str], answer: str = "", **more) -> set[str]:
    """The suites the change reaches, but `links`, which every change does."""
    found = set(affected.suites(reach(paths, answer, **more), ROOT, HOSTS, CORE))
    assert ("links" in found) == bool(paths)
    return found - {"links"}


class Workflows(unittest.TestCase):
    def test_every_job_but_those_listed_names_a_suite(self):
        named = set()
        for workflow in GATED:
            for name, body in jobs(workflow).items():
                with self.subTest(workflow=workflow, job=name):
                    asked = re.search(r"^    if: \$\{\{ contains\(fromJSON\((inputs|needs\.reach\.outputs)\.suites\), "
                                      r"'([\w-]+)'\) \}\}$", body, re.M)
                    if name in ALWAYS:
                        self.assertIsNone(asked)
                    elif name.startswith("standalone"):
                        self.assertIn("    if: ${{ needs.reach.outputs.standalone != '[]' }}\n", body)
                    else:
                        self.assertIsNotNone(asked)
                        self.assertEqual(asked.group(1) == "inputs", workflow == "adapters")
                    if asked is not None and workflow != "adapters":
                        self.assertRegex(body, r"(?m)^    needs: (reach|\[.*\breach\b.*\])$")
        for workflow in GATED:
            text = (ROOT / f".github/workflows/{workflow}.yml").read_text()
            named |= set(re.findall(r"\.suites\), '([\w-]+)'", text))
        self.assertEqual(named, set(affected.SUITES))

    def test_a_suite_s_crates_are_those_its_job_runs(self):
        self.assertIn("      suites: ${{ needs.reach.outputs.suites }}\n", jobs("ci")["adapters"])
        self.assertEqual(affected.WORKFLOWS["adapters"], set(jobs("adapters")))
        adapters = jobs("adapters")
        for suite in ("postgres", "dynamodb", "contract-clients"):
            with self.subTest(suite=suite):
                self.assertEqual(set(re.findall(PACKAGE, adapters[suite])), affected.CRATES[suite])
        named = set(re.findall(PACKAGE, adapters["deno-kv"]))
        self.assertEqual(named | affected.hosted("deno"), affected.CRATES["deno-kv"])
        # The suite of TUF clients is run over an example of the adapter's, which
        # is the one that names the client.
        self.assertIn("      - run: .github/scripts/tuf-suite.sh\n", adapters["tuf"])
        built = set(re.findall(PACKAGE, (HERE / "tuf-suite.sh").read_text()))
        self.assertEqual(built | {"lunarlight-tuf"}, affected.CRATES["tuf"])
        self.assertIn("    runs-on: macos-latest\n", adapters["disks"])
        self.assertIn("      - run: .github/scripts/disks.sh\n", adapters["disks"])
        self.assertEqual(set(re.findall(PACKAGE, (HERE / "disks.sh").read_text())), affected.CRATES["disks"])
        # The layout job builds no crate: it makes the fixture of the one its suite names.
        self.assertEqual(affected.CRATES["codegen-layout"], {"lunarlight-codegen"})
        self.assertIn("      - run: python3 .github/scripts/codegen_layout.py --check\n", jobs("ci")["codegen-layout"])
        self.assertIn("      - run: .github/scripts/page.sh --install\n", jobs("ci")["wasm"])
        self.assertIn("      - run: .github/scripts/built.sh\n", jobs("ci")["wasm"])
        page = (HERE / "page.sh").read_text() + (HERE / "built.sh").read_text()
        self.assertEqual(set(re.findall(PACKAGE, page)) | affected.hosted("node"),
                         affected.CRATES["wasm"])
        windows = jobs("ci")["windows"]
        self.assertIn("    runs-on: windows-latest\n", windows)
        self.assertEqual(re.findall(r"windows\.sh (\w+)\n", windows), ["test", "clippy"])
        script = (HERE / "windows.sh").read_text()
        listed = re.search(r"(?ms)^crates=\((.*?)^\)", script).group(1)
        self.assertEqual(set(listed.split()), affected.CRATES["windows"])
        commands = re.findall(r"(?m)^  \w+\) (cargo .*) ;;$", script)
        self.assertEqual([command.split()[1] for command in commands], ["test", "clippy"])
        for command in commands:
            with self.subTest(command=command):
                self.assertIn(' --locked "${named[@]}" --all-features', command)
        self.assertTrue(commands[1].endswith(" --all-targets -- -D warnings"))

    def test_a_pull_request_is_held_against_its_base_and_a_landed_push_against_itself(self):
        landed = {"ci": "needs.bases.outputs.preflight || needs.bases.outputs.landed",
                  "php": "steps.preflight.outputs.base || steps.landed.outputs.commit || "
                         "github.ref != 'refs/heads/main' && inputs.suites && github.sha || ''",
                  "python": "steps.preflight.outputs.base || steps.landed.outputs.commit", "codeql": None}
        for workflow, commit in landed.items():
            base = "github.event.pull_request.base.sha" + (f" || {commit}" if commit else "")
            with self.subTest(workflow=workflow):
                self.assertIn(f"          BASE: ${{{{ {base} }}}}\n"
                              '        run: .github/scripts/affected.py run ${BASE:+"$BASE"}\n',
                              jobs(workflow)["reach"])

    def test_a_run_by_hand_asks_the_suites_it_names_and_on_main_every_one(self):
        text = (ROOT / ".github/workflows/php.yml").read_text()
        given = re.search(r"(?ms)^  workflow_dispatch:\n    inputs:\n      suites:\n(.*?)^\S", text).group(1)
        self.assertEqual(set(re.findall(r"php(?:-\w+)?", given)), affected.WORKFLOWS["php"])
        self.assertIn('        type: string\n        default: ""\n', given)
        # Main's runs are read as an answer for every suite, so none there
        # may ask a part.
        self.assertIn("          AGAIN: ${{ steps.landed.outputs.again || "
                      "github.ref != 'refs/heads/main' && inputs.suites || '' }}\n", jobs("php")["reach"])
        self.assertEqual(text.count("inputs.suites"), 2)

    def test_the_kit_s_tiers_of_the_workspace_are_named_by_a_suite_each(self):
        body = jobs("ci")["rust"]
        for tier, suite in {"test": "rust", "coverage": "coverage", "vectors": "vectors", "mutants": "rust"}.items():
            with self.subTest(tier=tier):
                self.assertRegex(body, rf"suites\), '{suite}'\) && '{tier}' \|\| ''")
        self.assertIn("        smoke supply-chain\n", body)


class Again(unittest.TestCase):
    def outputs(self, paths: list[str], again: set[str], answer: str = "") -> dict:
        found = affected.outputs("run", reach(paths, answer), ROOT, HOSTS, CORE, frozenset(again))
        return {**found, "suites": json.loads(found["suites"]), "standalone": json.loads(found["standalone"])}

    def test_a_landed_push_reaches_the_suites_left_red_alone_over_the_whole_workspace(self):
        found = self.outputs([], {"rust", "wasm"})
        self.assertEqual((found["suites"], found["packages"], found["standalone"]), (["rust", "wasm"], "", []))
        self.assertEqual(self.outputs([], set())["suites"], [])
        found = self.outputs(["crates/lunarlight-codegen/src/lib.rs"], {"go"}, "crate lunarlight-codegen\n")
        self.assertIn("go", found["suites"])
        self.assertIn("clippy", found["suites"])
        self.assertEqual(found["packages"], "")

    def test_the_workspaces_under_standalone_are_asked_again_by_their_name(self):
        found = self.outputs([], {"standalone"})
        self.assertEqual(found["suites"], [])
        self.assertIn("lunarlight-moth-fastly", found["standalone"])

    def test_a_name_that_is_no_suite_s_is_refused(self):
        with self.assertRaisesRegex(ValueError, "no suite is named clipy"):
            self.outputs([], {"clipy", "rust"})


class Suites(unittest.TestCase):
    def test_a_file_every_check_reads_reaches_every_suite(self):
        self.assertEqual(suites([".cargo/config.toml"], "everything\n"), set(affected.SUITES) - {"links"})
        self.assertEqual(suites(["Cargo.toml"], manifest=None), set(affected.SUITES) - {"links"})

    def test_prose_reaches_none(self):
        self.assertEqual(suites(["README.md"]), set())
        self.assertEqual(suites([".github/dependabot.yml", ".github/scripts/test_affected.py"]), set())

    def test_a_crate_reaches_the_suites_that_build_from_it(self):
        found = suites(["crates/lunarlight-glob/src/lib.rs"], "crate lunarlight-glob\nts glob\nvectors glob\n")
        self.assertEqual(found, {"clippy", "rust", "coverage", "wasm", "vectors", "ts", "php", "php-platforms"})

    def test_the_generator_reaches_the_job_that_makes_its_layouts_again(self):
        found = suites(["crates/lunarlight-codegen/src/lib.rs"], "crate lunarlight-codegen\n")
        # The extension is built from the crate, so its suites are reached too.
        self.assertEqual(found, {"clippy", "rust", "coverage", "php", "php-platforms", "codegen-layout"})
        self.assertNotIn("codegen-layout", suites(["crates/lunarlight-glob/src/lib.rs"], "crate lunarlight-glob\n"))

    def test_a_host_s_adapter_reaches_its_backend_and_the_hosts(self):
        found = suites(["crates/lunarlight-moth-tokio/src/lib.rs"], "crate lunarlight-moth-tokio\n")
        self.assertEqual(found, {"clippy", "rust", "coverage", "postgres", "moth-hosts", "wasm"})

    def test_the_files_adapter_and_what_it_builds_from_reach_its_tests_on_windows(self):
        found = suites(["crates/lunarlight-files-std/src/looked.rs"], "crate lunarlight-files-std\n")
        self.assertEqual(found, {"clippy", "rust", "coverage", "windows", "disks"})
        below = "crate lunarlight-glob\ncrate lunarlight-files\ncrate lunarlight-files-std\n"
        self.assertIn("windows", suites(["crates/lunarlight-glob/src/lib.rs"], below))
        self.assertNotIn("windows", suites(["crates/lunarlight-url/src/lib.rs"], "crate lunarlight-url\n"))
        self.assertIn("windows", suites(["crates/lunarlight-open/src/opener.rs"], "crate lunarlight-open\n"))
        self.assertIn("windows", suites([".cargo/config.toml"], "everything\n"))

    def test_the_page_and_what_tries_it_reach_the_job_that_builds_it(self):
        for path in ("lunarlight-dom/examples/page.html", "lunarlight-dom/src/page.rs", "lunarlight-shots/src/tab.rs"):
            with self.subTest(path=path):
                found = suites([f"crates/{path}"], f"crate {path.split('/')[0]}\n")
                self.assertEqual(found, {"clippy", "rust", "coverage", "wasm"})

    def test_a_crate_of_the_list_reaches_the_job_that_runs_its_tests_in_its_host(self):
        suite = {"node": "wasm", "workerd": "workerd", "deno": "deno-kv", "wasmtime": "wasmtime", "spin": "spin"}
        for crate in affected.GLUE.crates():
            if crate["tests"] == "vectors":
                # The engines' module, whose vectors every engine reaches.
                continue
            for package in crate.get("test-packages", [crate["package"]]):
                with self.subTest(package=package):
                    self.assertIn(suite[crate["tests"]], suites([], f"crate {package}\n"))

    def test_a_crate_tested_by_others_is_one_they_build_from(self):
        """So a change of it alone reaches them, and the job of their host,
        as `lunarlight-arch affected` names every crate that builds from a
        changed one."""
        manifests = {path.parent.name: affected.needs(affected.read(path)) for path in ROOT.glob("crates/*/Cargo.toml")}

        def builds(name: str) -> set[str]:
            found, waiting = set(), [name]
            while waiting:
                more = manifests.get(waiting.pop(), set()) & manifests.keys() - found
                found |= more
                waiting += more
            return found

        held = [crate for crate in affected.GLUE.crates() if crate["package"] in manifests and "test-packages" in crate]
        self.assertTrue(held)
        for crate in held:
            for package in crate["test-packages"]:
                with self.subTest(crate=crate["package"], package=package):
                    self.assertIn(crate["package"], builds(package))

    def test_what_a_package_asks_of_the_module_reaches_the_module_s_own_tests(self):
        asks = sorted(ROOT.glob("packages/ts/*/src/wasm.ts"))
        self.assertTrue(asks)
        for path in asks:
            name = path.parts[-3]
            with self.subTest(package=name):
                changed = [str(path.relative_to(ROOT))]
                self.assertIn("lunarlight-wasm", reach(changed, f"crate lunarlight-arch\nts {name}\n").crates)
                self.assertLessEqual({"rust", "ts"}, suites(changed, f"crate lunarlight-arch\nts {name}\n"))
        other = reach(["packages/ts/redact/src/index.ts"], "crate lunarlight-arch\nts redact\n")
        self.assertNotIn("lunarlight-wasm", other.crates)

    def test_a_crate_run_under_wasmtime_reaches_that_suite(self):
        script = next(iter(sorted(ROOT.glob("crates/*/tests/wasmtime.mjs"))))
        self.assertIn("wasmtime", suites([], f"crate {script.parts[-3]}\n"))
        self.assertIn("wasmtime", suites([], "crate lunarlight-wit\n"))
        self.assertIn("wasmtime", suites(["vectors/locale/a.json"], "vectors locale\n"))

    def test_a_binding_and_a_component_behind_it_reach_the_binding_s_every_suite(self):
        self.assertLessEqual({"miri", "c", "go", "vectors", "ts"}, suites(["bindings/c/src/lib.rs"]))
        behind = ["crates/lunarlight-glob/src/lib.rs"]
        self.assertLessEqual({"miri", "c"}, suites(behind, "crate lunarlight-glob\ncrate lunarlight-c\n"))
        self.assertLessEqual({"miri", "php", "php-platforms", "python", "wheels"},
                             suites(behind, "crate lunarlight-glob\ncrate lunarlight-bridge\n"))

    def test_the_bridge_reaches_every_binding_on_every_platform(self):
        self.assertLessEqual({"auth", "c", "go", "jvm", "miri", "php", "php-platforms", "python", "wheels", "ts", "vectors"},
                             suites(["bindings/bridge/src/lib.rs"]))

    def test_a_workspace_of_its_own_reaches_its_own_suites_and_the_rules(self):
        rules = {"clippy", "rust"}
        self.assertEqual(suites(["bindings/php/src/lib.rs"]), rules | {"php", "php-platforms", "php-sanitized"})
        self.assertEqual(suites(["bindings/php/tests/CsvClassesTest.php"]), rules | {"php", "php-platforms"})
        self.assertEqual(suites(["packages/python/uv.lock"]), rules | {"python", "wheels"})
        self.assertEqual(suites(["packages/go/doc.go"]), rules | {"go"})
        self.assertEqual(suites(["packages/swift/hls/Playlist.swift"]), rules | {"c"})
        self.assertEqual(suites(["packages/jvm/build.gradle"]), rules | {"jvm"})
        self.assertEqual(suites(["standalone/lunarlight-moth-fastly/src/lib.rs"]), rules | {"moth-hosts"})
        self.assertEqual(suites(["fuzz/Cargo.lock"]), rules)

    def test_a_vector_reaches_every_language_that_answers_it(self):
        found = suites(["vectors/locale/a.json"], "crate lunarlight-locale\nts locale\nvectors locale\n")
        self.assertLessEqual({"vectors", "ts", "php", "python", "go", "c"}, found)
        found = suites(["vectors/codegen/a.json"], "crate lunarlight-codegen\nvectors codegen\n")
        self.assertIn("php", found)
        self.assertFalse({"go", "python", "c", "jvm"} & found, "none has a package of it")
        found = suites(["vectors/hls/read/a.json"], "crate lunarlight-hls\nvectors hls\n")
        self.assertLessEqual({"c", "jvm", "go"}, found)

    def test_every_component_a_package_reads_vectors_of_reaches_it(self):
        for packages, reading in (("packages/go", r'\bvectors\.(?:Read|Files)\(t, "([a-z]+)"'),
                                  ("packages/python", r'\b(?:files|read|shared)\("([a-z]+)"'),
                                  ("packages/swift", r'\bVectors\.(?:read|files)\("([a-z]+)"'),
                                  ("packages/jvm", r'\bvectors\.answer\(\s*"([a-z]+)"')):
            suffixes = (".go", ".java", ".py", ".swift")
            files = [path for path in (ROOT / packages).rglob("*") if path.suffix in suffixes and
                     not {".venv", "node_modules", ".build"} & set(path.parts)]
            read = {f"vectors/{name}/" for path in files for name in re.findall(reading, path.read_text())
                    if (ROOT / "vectors" / name).is_dir()}
            with self.subTest(packages=packages):
                self.assertTrue(read)
                self.assertLessEqual(read, set(affected.answered(ROOT, packages)))

    def test_a_package_s_budget_reaches_the_ts_job_and_no_package(self):
        found = reach(["packages/ts/tools/sizes.ts"])
        self.assertFalse(found.all("ts"))
        self.assertEqual(suites(["packages/ts/tools/sizes.ts"]), {"clippy", "rust", "ts"})

    def test_the_packages_tools_and_configs_reach_every_package(self):
        for path in ("packages/ts/tools/vectors.ts", "packages/ts/pnpm-lock.yaml"):
            with self.subTest(path=path):
                found = reach([path])
                self.assertTrue(found.all("ts") and found.all("vectors"))
                self.assertFalse(found.all())

    def test_a_workflow_reaches_its_own_suites_and_the_gate_every_one(self):
        self.assertEqual(suites([".github/workflows/php.yml"]), {"clippy", "rust", "php", "php-platforms", "php-sanitized"})
        for path in (".github/workflows/ci.yml", ".github/workflows/kit-rust.yml", ".github/scripts/wasm.sh"):
            asked: list[str] = []
            reach([path], asked=asked)
            self.assertEqual(asked, [path], "lunarlight-arch answers it, with everything")


class Changes(unittest.TestCase):
    LOCK = {"package": [
        {"name": "lunarlight-a", "version": "0.0.0", "dependencies": ["outer 1.0.0"]},
        {"name": "lunarlight-b", "version": "0.0.0", "dependencies": ["lunarlight-a"]},
        {"name": "lunarlight-c", "version": "0.0.0"},
        {"name": "outer", "version": "1.0.0", "source": "registry", "dependencies": ["inner"]},
        {"name": "inner", "version": "1.0.0", "source": "registry"},
    ]}

    def lock(self, name: str, **change) -> dict:
        return {"package": [{**each, **change} if each["name"] == name else each for each in self.LOCK["package"]]}

    def test_a_package_from_outside_changes_the_crates_that_build_from_it(self):
        self.assertEqual(affected.lock_changed(self.LOCK, self.lock("inner", version="1.0.1")), {"lunarlight-a"})
        self.assertEqual(affected.lock_changed(self.LOCK, self.LOCK), set())

    def test_a_crate_s_own_entry_changes_it_alone(self):
        self.assertEqual(affected.lock_changed(self.LOCK, self.lock("lunarlight-c", dependencies=["inner"])),
                         {"lunarlight-c"})

    def test_a_dependency_of_the_workspace_changes_the_crates_that_take_it(self):
        crates = {
            "lunarlight-a": {"dependencies": {"outer": {"workspace": True}}},
            "lunarlight-b": {"target": {"cfg(unix)": {"dev-dependencies": {"outer": {"workspace": True}}}}},
            "lunarlight-c": {"dependencies": {"outer": "1"}},
        }
        old = {"workspace": {"members": ["crates/*"], "dependencies": {"outer": "1", "inner": "1"}}}
        new = {"workspace": {"members": ["crates/*"], "dependencies": {"outer": "2", "inner": "1"}}}
        self.assertEqual(affected.manifest_changed(old, new, crates), {"lunarlight-a", "lunarlight-b"})
        for other in ({**new, "profile": {"dev": {}}}, {"workspace": {**new["workspace"], "members": []}}):
            self.assertIsNone(affected.manifest_changed(old, other, crates))

    def test_the_lockfile_and_the_manifest_are_asked_as_the_crates_they_change(self):
        asked: list[str] = []
        found = reach(["Cargo.lock", "Cargo.toml"], lock={"lunarlight-glob"}, manifest={"lunarlight-url"},
                      asked=asked)
        self.assertEqual(asked, ["crates/lunarlight-glob/Cargo.toml", "crates/lunarlight-url/Cargo.toml"])
        self.assertEqual(found.changed, {"lunarlight-glob", "lunarlight-url"})
        self.assertTrue(reach(["Cargo.lock"], lock={"lunarlight-wasm"}).all("ts"))

    def test_the_crate_of_a_changed_vector_is_changed_where_it_exists(self):
        self.assertEqual(reach(["vectors/glob/a.json", "crates/lunarlight-gone/src/lib.rs"]).changed,
                         {"lunarlight-glob"})


class Outputs(unittest.TestCase):
    def test_everything_names_no_part(self):
        found = affected.outputs("ts", affected.Reach(everything={"all"}), ROOT, set(), set())
        self.assertEqual((found["everything"], found["packages"]), ("true", ""))
        self.assertEqual(json.loads(found["suites"]), affected.SUITES)
        self.assertEqual(json.loads(found["languages"]), sorted(affected.LANGUAGES))
        self.assertEqual(json.loads(found["standalone"]),
                         sorted(path.parent.name for path in ROOT.glob("standalone/*/Cargo.toml")))

    def test_a_part_is_named_and_each_kind_says_whether_it_is_whole(self):
        found = reach(["bindings/c/a.rs"], "crate lunarlight-glob\nts glob\nvectors glob\n")
        self.assertEqual(affected.outputs("ts", found, ROOT, set(), set())["everything"], "true")
        said = affected.outputs("run", found, ROOT, set(), set())
        self.assertEqual((said["everything"], said["ts"], said["vectors"]), ("false", "glob", "glob"))
        self.assertEqual(said["packages"], "lunarlight-arch lunarlight-c lunarlight-glob")

    def test_a_workspace_is_reached_by_its_files_and_by_what_it_takes(self):
        found = affected.standalone(reach(["standalone/lunarlight-egress-fastly/src/lib.rs"]), ROOT)
        self.assertEqual(found, ["lunarlight-egress-fastly", "lunarlight-moth-fastly"])
        self.assertEqual(affected.standalone(reach(["standalone/lunarlight-moth-fastly/a"]), ROOT),
                         ["lunarlight-moth-fastly"])
        self.assertIn("lunarlight-store-fastly-kv", affected.standalone(reach([], "crate lunarlight-store\n"), ROOT))
        self.assertEqual(len(affected.standalone(reach(["standalone/rules.rs"]), ROOT)), 3)
        self.assertEqual(affected.standalone(reach(["README.md"]), ROOT), [])

    def test_codeql_reads_the_languages_of_the_changed_files(self):
        self.assertEqual(affected.languages(reach(["crates/lunarlight-glob/src/lib.rs"])), ["rust"])
        self.assertEqual(affected.languages(reach(["packages/ts/glob/src/index.ts", "packages/a.yml"])),
                         ["javascript-typescript"])
        self.assertEqual(affected.languages(reach([".github/actions/php/action.yml"])), ["actions"])
        self.assertEqual(affected.languages(reach([".github/codeql/codeql-config.yml"])), sorted(affected.LANGUAGES))
        self.assertEqual(affected.languages(reach(["README.md"])), [])

    def test_with_no_base_everything_is_written_and_nothing_is_built(self):
        with tempfile.NamedTemporaryFile("r") as file:
            subprocess.run([sys.executable, str(HERE / "affected.py"), "v"], capture_output=True, check=True,
                           env={"PATH": "/usr/bin:/bin", "GITHUB_OUTPUT": file.name})
            self.assertIn("v-everything=true\n", file.read())


class Run(unittest.TestCase):
    def test_a_command_that_fails_is_heard_before_it_ends_the_script(self):
        said = io.StringIO()
        with contextlib.redirect_stderr(said), self.assertRaises(SystemExit) as ended:
            affected.run(sys.executable, "-c", "import sys; print('asked'); sys.exit('error[E0428]: defined twice')")
        self.assertEqual(said.getvalue(), "asked\nerror[E0428]: defined twice\n")
        self.assertRegex(str(ended.exception.code), r"^affected: `.+` exited with 1$")

    def test_one_that_passes_answers_and_says_nothing(self):
        said = io.StringIO()
        with contextlib.redirect_stderr(said):
            answer = affected.run(sys.executable, "-c", "import sys; print(input()); print('warning', file=sys.stderr)",
                                  given="a path")
        self.assertEqual((answer, said.getvalue()), ("a path\n", ""))


class Mutants(unittest.TestCase):
    """What --mutants says is tested again of what an earlier run proved."""

    def starts(self, tier: str, paths: list[str], answer: str = "") -> list[str]:
        return affected.mutants(tier, reach(paths, answer), ROOT)

    def test_a_change_no_test_reads_reaches_none(self):
        for tier in ("rust", "php", "ts"):
            self.assertEqual(self.starts(tier, [".docs/a.md", "README.md"]), [])

    def test_a_crate_reaches_its_own_mutants_and_those_of_what_is_built_from_it(self):
        found = self.starts("rust", ["crates/lunarlight-glob/src/lib.rs"],
                            "crate lunarlight-c\ncrate lunarlight-glob\n")
        self.assertIn("crates/lunarlight-glob/", found)
        self.assertIn("bindings/c/", found)
        self.assertNotIn("crates/lunarlight-json/", found)
        # The glue is tested by what no crate it is built from names.
        for crate in affected.GLUE.crates():
            self.assertIn(f"{affected.directory(crate['package'])}/", found)

    def test_a_file_every_check_reads_reaches_every_one(self):
        for tier in ("rust", "php", "ts"):
            self.assertEqual(self.starts(tier, ["Cargo.toml"], "everything\n"), ["."])

    def test_the_extension_and_the_packages_are_taken_whole_or_not_at_all(self):
        self.assertEqual(self.starts("php", ["bindings/php/tests/CsvClassesTest.php"]), ["."])
        self.assertEqual(self.starts("php", ["crates/lunarlight-csv/src/lib.rs"], "crate lunarlight-csv\n"), ["."])
        self.assertEqual(self.starts("php", ["packages/ts/glob/src/index.ts"], "ts glob\n"), [])
        self.assertEqual(self.starts("ts", ["packages/ts/glob/src/index.ts"], "ts glob\n"), ["."])
        self.assertEqual(self.starts("ts", ["bindings/php/src/lib.rs"]), [])

    def test_a_tier_that_is_none_is_refused(self):
        with self.assertRaisesRegex(ValueError, "no tier of mutants is named swift"):
            self.starts("swift", [])

    def test_a_file_that_only_adds_tests_is_passed_over_and_an_edited_one_is_not(self):
        adds = ["bindings/php/tests/NewTest.php", "crates/lunarlight-glob/tests/new.rs", "vectors/glob/a/new.json",
                "packages/ts/glob/test/new.test.ts"]
        self.assertEqual(affected.alters("".join(f"A\t{path}\n" for path in adds), ROOT), [])
        for status in "MDT":
            with self.subTest(status=status):
                found = affected.alters("".join(f"{status}\t{path}\n" for path in adds), ROOT)
                self.assertEqual(found, [*adds, "crates/lunarlight-glob/Cargo.toml"])
        others = ["crates/lunarlight-glob/build.rs", "crates/lunarlight-glob/src/new.rs", ".cargo/config.toml",
                  "bindings/php/tests/Support/New.php", "crates/lunarlight-glob/tests/new/mod.rs"]
        self.assertEqual(affected.alters("".join(f"A\t{path}\n" for path in others), ROOT), others)

    def test_a_vector_stands_for_its_crate_where_there_is_one(self):
        self.assertEqual(affected.alters("M\tvectors/gone/a.json\n", ROOT), ["vectors/gone/a.json"])


class Over(unittest.TestCase):
    def over(self, packages: str | None, *arguments: str) -> subprocess.CompletedProcess:
        env = {"PATH": os.environ["PATH"], **({} if packages is None else {"PACKAGES": packages})}
        return subprocess.run([str(HERE / "over.sh"), *arguments], capture_output=True, text=True, env=env, check=False)

    def test_the_crates_stand_in_place_of_the_workspace(self):
        self.assertEqual(self.over("a b", "echo", "x", "--workspace", "-- y").stdout, "x -p a -p b -- y\n")

    def test_with_no_crates_the_command_is_run_as_written(self):
        for packages in (None, ""):
            self.assertEqual(self.over(packages, "echo", "--workspace").stdout, "--workspace\n")
            self.assertEqual(self.over(packages, "--if", "a", "echo", "ran").stdout, "ran\n")

    def test_a_command_of_one_crate_is_run_where_it_is_reached(self):
        self.assertEqual(self.over("a b", "--if", "b", "echo", "ran").stdout, "ran\n")
        self.assertEqual(self.over("a bc", "--if", "b", "echo", "ran").stdout, "over: the change does not reach b\n")

    def test_the_command_s_failure_is_its_own_and_no_command_is_refused(self):
        self.assertEqual(self.over("a", "false").returncode, 1)
        self.assertEqual(self.over("a").returncode, 2)


if __name__ == "__main__":
    unittest.main()
