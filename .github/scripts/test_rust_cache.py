"""The caches of the Rust builds: rust-cache.sh's halves, and each kind of
build restored by its jobs and saved by one of them, with the same paths:
python3 -m unittest discover .github/scripts"""
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".github/scripts/rust-cache.sh"
DEFAULTS = {"target": "target", "lock": "Cargo.lock", "also": "rust-toolchain.toml", "bin": '"false"'}


def run(step: str, directory: pathlib.Path, **env: str) -> dict[str, str]:
    files = {"GITHUB_OUTPUT": directory / "output", "GITHUB_ENV": directory / "env"}
    for file in files.values():
        file.write_text("")
    subprocess.run(["bash", str(SCRIPT), step], cwd=directory, check=True, capture_output=True,
                   env={**os.environ, **{k: str(v) for k, v in files.items()}, "HOME": "/home/runner", **env})
    return {name: file.read_text() for name, file in files.items()}


class Script(unittest.TestCase):
    def setUp(self):
        self.directory = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))

    def test_a_plan_names_the_paths_and_the_key_of_its_kind(self):
        written = run("plan", self.directory, KIND="test", TARGET="target", BIN="true", HASH="abc")
        self.assertIn("paths<<PATHS\n/home/runner/.cargo/registry/index\n", written["GITHUB_OUTPUT"])
        self.assertIn("target\n/home/runner/.cargo/bin/wasm-bindgen*\nPATHS\nkey=test-abc\n",
                      written["GITHUB_OUTPUT"])
        self.assertIn("RUST_CACHE_KEY=test-abc\n", written["GITHUB_ENV"])
        self.assertIn("RUST_CACHE_TARGET=target\n", written["GITHUB_ENV"])

    def test_a_plan_without_a_target_keeps_the_registry_alone(self):
        written = run("plan", self.directory, KIND="mutants", TARGET="", BIN="false", HASH="abc")
        self.assertIn("/home/runner/.cargo/git/db\nPATHS\n", written["GITHUB_OUTPUT"])
        self.assertNotIn("target", written["GITHUB_OUTPUT"])

    def test_a_hit_is_true_only_when_the_restore_says_so(self):
        self.assertEqual(run("hit", self.directory, HIT="true")["GITHUB_ENV"], "RUST_CACHE_HIT=true\n")
        for said in ["", "false", "true\nRUST_CACHE_KEY=x"]:
            self.assertEqual(run("hit", self.directory, HIT=said)["GITHUB_ENV"], "RUST_CACHE_HIT=false\n")

    def test_a_prune_takes_the_workspace_s_crates_and_keeps_their_dependencies(self):
        made = ["target/debug/deps/liblunarlight_redact-1.rlib", "target/debug/deps/libserde-2.rlib",
                "target/debug/.fingerprint/lunarlight-redact-1/x", "target/debug/build/lunarlight-arch-3/x",
                "target/debug/incremental/a", "target/wasm32-wasip2/debug/deps/liblunarlight_clock-4.rlib",
                "target/wasm32-wasip2/debug/deps/libjs_sys-5.rlib",
                # What cargo lays beside the dependencies from the workspace's crates.
                "target/debug/liblunarlight_redact.rlib", "target/debug/lunarlight-arch",
                "target/debug/examples/tour-6", "target/wasm32-wasip2/debug/lunarlight_c.wasm",
                "target/release/liblunarlight_c.a", "target/llvm-cov-target/debug/lunarlight-check",
                # What a script wrote from them at the top.
                "target/lunarlight-auth/index.js",
                # What is neither: a dependency's output, and a file of another name.
                "target/debug/build/ring-7/out/libring.a", "target/debug/serde.d",
                "target/release/deps/libserde-8.rlib"]
        for name in made:
            (self.directory / name).parent.mkdir(parents=True, exist_ok=True)
            (self.directory / name).write_text("x")
        run("prune", self.directory, RUST_CACHE_TARGET="target")
        kept = sorted(str(path.relative_to(self.directory)) for path in self.directory.rglob("*") if path.is_file()
                      and "target" in path.parts)
        self.assertEqual(kept, ["target/debug/build/ring-7/out/libring.a", "target/debug/deps/libserde-2.rlib",
                                "target/debug/serde.d", "target/release/deps/libserde-8.rlib",
                                "target/wasm32-wasip2/debug/deps/libjs_sys-5.rlib"])
        self.assertFalse((self.directory / "target/debug/examples").exists())
        self.assertFalse((self.directory / "target/lunarlight-auth").exists())


def caches() -> list[tuple[str, str, dict[str, str], bool]]:
    """Each job that restores a Rust cache: its workflow and name, the
    inputs it gives, and whether it saves."""
    found = []
    for path in sorted((ROOT / ".github/workflows").glob("*.yml")):
        text = path.read_text()
        jobs = list(re.finditer(r"(?m)^  ([a-z-]+):\n", text))
        for index, job in enumerate(jobs):
            body = text[job.end():jobs[index + 1].start() if index + 1 < len(jobs) else len(text)]
            # A job of the kit restores it from the kit's checkout.
            step = re.search(r"uses: \./(?:\.lunarlight-kit/)?\.github/actions/rust-cache\b(?!-save).*\n"
                             r"((?:        with:\n)(?:          .*\n)*)?", body)
            if step is None:
                continue
            given = dict(re.findall(r"^          ([a-z]+): (.*)$", step.group(1) or "", re.M))
            inputs = {**DEFAULTS, "kind": job.group(1), **given}
            saves = bool(re.search(r"rust-cache-save|^      - \*save$", body, re.M))
            found.append((path.name, job.group(1), inputs, saves))
    return found


class Kinds(unittest.TestCase):
    def test_each_kind_is_saved_by_one_job_with_the_paths_its_jobs_restore(self):
        found = caches()
        self.assertTrue(found)
        kinds: dict[str, list] = {}
        for workflow, job, inputs, saves in found:
            kinds.setdefault(inputs["kind"], []).append((workflow, job, inputs, saves))
        for kind, users in kinds.items():
            with self.subTest(kind=kind):
                self.assertEqual(len([user for user in users if user[3]]), 1, users)
                shapes = {(i["target"], i["lock"], i["also"], i["bin"]) for _, _, i, _ in users}
                self.assertEqual(len(shapes), 1, users)

    def kinds(self) -> dict[tuple[str, str], str]:
        return {(workflow, job): inputs["kind"] for workflow, job, inputs, _ in caches()}

    def test_the_jobs_that_check_as_clippy_does_restore_its_cache(self):
        """cargo check and rustdoc read of a dependency what clippy builds
        of it, on the same toolchain and for the same target."""
        kinds = self.kinds()
        for job in ["clippy", "commits", "docs"]:
            with self.subTest(job=job):
                self.assertEqual(kinds[("ci.yml", job)], "clippy")
        self.assertEqual([job for _, job, inputs, saves in caches() if inputs["kind"] == "clippy" and saves],
                         ["clippy"])

    def test_a_job_whose_build_no_other_shares_keeps_the_registry_alone(self):
        """A target directory one job reads is kept where it saves more
        minutes than its room costs the other caches. Where it does not,
        the job restores the registry the mutants' shards save."""
        found = {(workflow, job): inputs for workflow, job, inputs, _ in caches()}
        alone = ["bench", "standalone-mutants", "scripts"]
        alone.append("msrv")
        for job in alone:
            with self.subTest(job=job):
                self.assertEqual((found[("ci.yml", job)]["kind"], found[("ci.yml", job)]["target"]), ("mutants", '""'))
        self.assertEqual([(workflow, job) for workflow, job, inputs, saves in caches()
                          if inputs["kind"] == "mutants" and saves], [("kit-rust.yml", "mutants-shard")])

    def test_the_kit_s_coverage_tier_keeps_its_target_directory_or_the_registry_alone(self):
        kit = (ROOT / ".github/workflows/kit-rust.yml").read_text()
        job = kit[kit.index("\n  coverage:\n"):kit.index("\n  supply-chain:\n")]
        cache = "        uses: ./.lunarlight-kit/.github/actions/rust-cache #"
        self.assertIn("      - if: ${{ inputs.cache && inputs.coverage-target }}\n" + cache, job)
        self.assertRegex(job, r"      - if: \$\{\{ inputs\.cache && !inputs\.coverage-target \}\}\n" + re.escape(cache)
                         + r'.*\n        with:\n          kind: mutants\n          target: ""\n')
        self.assertIn("      - if: ${{ inputs.cache && inputs.coverage-target }}\n"
                      "        uses: ./.lunarlight-kit/.github/actions/rust-cache-save #", job)
        self.assertEqual(job.count("rust-cache-save"), 1)
        self.assertNotIn("*save", job)
        self.assertRegex(kit, r"(?m)^      coverage-target:\n        description: .*\n        type: boolean\n"
                              r"        default: true$")

    def test_the_workspace_s_coverage_keeps_the_registry_alone(self):
        ci = (ROOT / ".github/workflows/ci.yml").read_text()
        rust = ci[ci.index("\n  rust:\n"):ci.index("\n  adapters:\n")]
        self.assertIn("      coverage-target: false\n", rust)

    def test_a_cache_is_saved_from_main_alone(self):
        text = (ROOT / ".github/actions/rust-cache-save/action.yml").read_text()
        conditions = re.findall(r"(?m)^    - if: (.*)$", text)
        self.assertEqual(len(conditions), 2)
        for condition in conditions:
            self.assertTrue(condition.startswith("github.ref == 'refs/heads/main' && "), condition)

    def test_no_workflow_caches_cargo_by_hand(self):
        for path in sorted((ROOT / ".github/workflows").glob("*.yml")):
            with self.subTest(workflow=path.name):
                self.assertNotIn(".cargo/registry", path.read_text())


if __name__ == "__main__":
    unittest.main()
