"""Where work lands: every batch is pushed to main, so every workflow a push
or another workflow's run starts runs on main, Dependabot's updates are
made against it, and the justfile's checks of what is not pushed yet read
from origin/main. A preflight/* branch runs the workflows a pull request
does, held as one against main: python3 -m unittest discover .github/scripts"""
import pathlib
import re
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORKFLOWS = sorted((ROOT / ".github/workflows").glob("*.yml"))
# The workflows every push to main runs, whatever it changes.
EVERY = ["ci", "codeql", "php", "python", "scorecard", "security", "sonar"]
# Those a push to a preflight/* branch runs too, as its pull request would.
PREFLIGHT = ["ci", "php", "python"]
# And one that does where the branch changes its paths.
PREFLIGHT_PATHS = ["mutants"]
# Those a push to main runs only where it changes their paths.
PATHS = ["check-release", "check-wrappers", "fuzz", "kit", "mutants", "swift"]
# Those a pushed tag of theirs starts, and no push to a branch.
TAGGED = {"check-release": ["check-v*"]}


def on(path: pathlib.Path) -> str:
    """The `on:` block of a workflow."""
    return re.search(r"(?ms)^on:\n(.*?)^\S", path.read_text()).group(1)


def branches(block: str, event: str) -> list[str] | None:
    """The branches `event` starts the workflow on, or None where it does not:
    a push of tags alone starts it on no branch."""
    found = re.search(rf"(?ms)^  {event}:\n(.*?)(?=^  \S|\Z)", block)
    if found is None or re.fullmatch(r"\s*tags: \[.*\]\s*", found.group(1)):
        return None
    listed = re.search(r"(?m)^    branches: \[(.*)\]$", found.group(1))
    return listed.group(1).split(", ") if listed else []


class Branches(unittest.TestCase):
    def test_a_push_starts_a_workflow_on_main_alone(self):
        pushed = {}
        for path in WORKFLOWS:
            found = branches(on(path), "push")
            if found is not None:
                pushed[path.stem] = found
        self.assertEqual(sorted(pushed), sorted(EVERY + PATHS))
        for workflow, found in pushed.items():
            with self.subTest(workflow=workflow):
                self.assertEqual(found, ["main", '"preflight/**"'] if workflow in PREFLIGHT + PREFLIGHT_PATHS else ["main"])

    def test_a_workflow_a_tag_starts_is_started_by_its_own_tags_alone(self):
        for path in WORKFLOWS:
            found = re.search(r"(?ms)^  push:\n(.*?)(?=^  \S|\Z)", on(path))
            tags = re.search(r"(?m)^    tags: \[(.*)\]$", found.group(1)) if found else None
            with self.subTest(workflow=path.stem):
                self.assertEqual(tags and [tag.strip('"') for tag in tags.group(1).split(", ")],
                                 TAGGED.get(path.stem))

    def test_no_job_of_the_components_releases_runs_for_a_tag_of_another_workflow(self):
        """A run of release.yml started for a tag TAGGED names, which another
        workflow releases, builds nothing: each of its jobs passes over it."""
        text = (ROOT / ".github/workflows/release.yml").read_text()
        jobs = re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", text.split("\njobs:\n", 1)[1])
        self.assertTrue(jobs)
        for name, body in jobs:
            condition = re.search(r"(?m)^    if: \$\{\{ (.*) \}\}$", body)
            with self.subTest(job=name):
                self.assertIsNotNone(condition)
                for tags in TAGGED.values():
                    for tag in tags:
                        self.assertIn(f"!startsWith(inputs.tag, '{tag.rstrip('*')}')",
                                      condition.group(1))

    def test_a_workflow_s_paths_are_those_of_the_push_to_main(self):
        for workflow in PATHS:
            block = re.search(r"(?ms)^  push:\n(.*?)(?=^  \S|\Z)", on(ROOT / f".github/workflows/{workflow}.yml"))
            with self.subTest(workflow=workflow):
                self.assertRegex(block.group(1), r"(?m)^    paths: ")
        for workflow in EVERY:
            block = re.search(r"(?ms)^  push:\n(.*?)(?=^  \S|\Z)", on(ROOT / f".github/workflows/{workflow}.yml"))
            with self.subTest(workflow=workflow):
                self.assertNotRegex(block.group(1), r"(?m)^    paths")

    def test_a_run_of_another_workflow_starts_one_on_main_alone(self):
        for path in WORKFLOWS:
            found = branches(on(path), "workflow_run")
            with self.subTest(workflow=path.stem):
                self.assertIn(found, [None, ["main"]])

    def test_every_dependabot_update_is_made_against_the_default_branch(self):
        text = (ROOT / ".github/dependabot.yml").read_text()
        entries = re.split(r"(?m)^  - package-ecosystem: ", text)[1:]
        self.assertTrue(entries)
        for entry in entries:
            with self.subTest(ecosystem=entry.split()[0]):
                self.assertNotRegex(entry, r"(?m)^\s+target-branch:")

    def test_the_justfile_s_checks_of_what_is_not_pushed_start_at_origin_main(self):
        text = (ROOT / "justfile").read_text()
        defaults = re.findall(r"(?m)^[a-z-]+ .*\bBASE='([^']*)'", text)
        self.assertGreaterEqual(len(defaults), 3)
        self.assertEqual(set(defaults), {"origin/main"})


class Preflight(unittest.TestCase):
    """A preflight branch's run is a pull request's against main, from the
    one definition: each workflow finds the merge base, holds its suites and
    the kit's tiers against it, and is grouped by its branch."""

    def text(self, workflow: str) -> str:
        return (ROOT / f".github/workflows/{workflow}.yml").read_text()

    def test_each_workflow_finds_the_merge_base_with_main_on_a_preflight_push_alone(self):
        for workflow in PREFLIGHT:
            with self.subTest(workflow=workflow):
                self.assertIn("      - id: preflight\n        if: ${{ github.event_name == 'push' && "
                              "startsWith(github.ref, 'refs/heads/preflight/') }}\n"
                              '        run: echo "base=$(git merge-base origin/main HEAD)" >> "$GITHUB_OUTPUT"\n',
                              self.text(workflow))

    def test_a_preflight_run_is_held_as_a_pull_request_and_never_as_a_landing(self):
        for workflow in PREFLIGHT:
            text = self.text(workflow)
            with self.subTest(workflow=workflow):
                landed = re.search(r"(?m)^          EVENT: (.*)\n.*\n.*\n        run: python3 "
                                   r"\.github/scripts/landed\.py", text)
                self.assertEqual(landed.group(1),
                                 "${{ steps.preflight.outputs.base && 'pull_request' || github.event_name }}")
                self.assertRegex(text, r"BASE: \$\{\{ github\.event\.pull_request\.base\.sha \|\| "
                                       r"(needs\.bases|steps)\.(outputs\.)?preflight")

    def test_every_tier_of_the_kit_a_preflight_workflow_calls_takes_the_merge_base(self):
        jobs = []
        for workflow in PREFLIGHT:
            text = self.text(workflow)
            calls = re.findall(r"(?m)^  ([a-z-]+):\n(?:    .*\n)*?    uses: \./\.github/workflows/kit-[a-z]+\.yml.*"
                               r"\n    with:\n((?:      .*\n|\n)*)", text)
            jobs += [f"{workflow}.{job}" for job, _ in calls]
            for job, inputs in calls:
                with self.subTest(workflow=workflow, job=job):
                    self.assertRegex(inputs, r"(?m)^      pull-request-base: \$\{\{ needs\.(bases|reach)\.outputs"
                                             r"\.preflight \}\}$")
        self.assertEqual(jobs, ["ci.rust", "ci.ts", "php.extension", "php.package", "python.native"])

    def test_a_script_a_tier_is_named_by_its_path_is_there_from_the_directory_it_runs_in(self):
        named = 0
        for workflow in PREFLIGHT:
            for inputs in re.findall(r"(?m)^    uses: \./\.github/workflows/kit-[a-z]+\.yml.*\n    with:\n"
                                     r"((?:      .*\n|\n)*)", self.text(workflow)):
                inside = re.search(r"(?m)^      working-directory: (.+)$", inputs)
                inside = ROOT / (inside.group(1) if inside else ".")
                for path in re.findall(r"(?<![\w./])(?:\.\./)+[\w./-]+\.sh", inputs):
                    named += 1
                    with self.subTest(workflow=workflow, path=path):
                        self.assertTrue((inside / path).is_file())
        self.assertGreaterEqual(named, 2)

    def test_the_kit_holds_its_tiers_to_the_event_its_kit_job_names(self):
        for kit in ["kit-rust", "kit-ts", "kit-php"]:
            text = self.text(kit)
            jobs = text.split("\n  bases:\n", 1)[1]
            with self.subTest(kit=kit):
                self.assertIn("      event: ${{ inputs.pull-request-base && 'pull_request' || github.event_name }}\n"
                              "      base: ${{ inputs.pull-request-base || github.event.pull_request.base.sha }}\n",
                              text)
                self.assertNotIn("github.event.pull_request.base.sha", jobs)
                # What an earlier run of a pull request proved, only a pull request's own run reads and keeps.
                self.assertEqual(re.findall(r"github\.event_name == '([a-z_]+)'", jobs),
                                 ["pull_request", "pull_request"])

    def test_the_mutants_of_a_preflight_branch_are_those_since_its_merge_base_with_main(self):
        # The jobs that ask green-base.sh, which reads the runs of pushes and
        # would take every mutant where none of them passed yet.
        for workflow in ["python", "mutants"]:
            with self.subTest(workflow=workflow):
                self.assertRegex(self.text(workflow),
                                 r'if \[\[ "\$GITHUB_REF" == refs/heads/preflight/\* \]\]; then\s+'
                                 r'base="\$\(git merge-base origin/main HEAD\)"\n\s+elif \[ "\$EVENT" = push \]')

    def test_a_preflight_branch_is_grouped_by_itself_and_keeps_going(self):
        for workflow in PREFLIGHT + PREFLIGHT_PATHS:
            with self.subTest(workflow=workflow):
                self.assertIn("(github.event_name == 'pull_request' || github.ref != 'refs/heads/main' && "
                              "github.event_name == 'push') && github.ref", self.text(workflow))
        text = self.text("ci")
        self.assertIn("  KEEP_GOING: ${{ inputs.keep-going || startsWith(github.ref, 'refs/heads/preflight/') }}\n",
                      text)
        kept = text.count("      - if: ${{ !cancelled() && (env.KEEP_GOING == 'true' || success()) }}\n")
        self.assertEqual(kept, 8)


def carried(crate: str) -> set[str]:
    """Every file outside `crate`'s directory its sources carry by
    `include_str!`, from the top of the repository."""
    directory = ROOT / "crates" / crate
    files = set()
    for source in sorted((directory / "src").rglob("*.rs")):
        for path in re.findall(r'include_str!\(\s*"([^"]+)"\s*\)', source.read_text()):
            found = (source.parent / path).resolve().relative_to(ROOT)
            if not found.is_relative_to(directory.relative_to(ROOT)):
                files.add(found.as_posix())
    return files


def depended(crate: str) -> set[str]:
    """The directory of each crate of the workspace `crate` depends on, to
    build it, however far down."""
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["dependencies"]
    local = {name: spec["path"] for name, spec in workspace.items() if isinstance(spec, dict) and "path" in spec}
    found, waiting = set(), [f"crates/{crate}"]
    while waiting:
        manifest = tomllib.loads((ROOT / waiting.pop() / "Cargo.toml").read_text())
        for table in ("dependencies", "build-dependencies"):
            for name in manifest.get(table, {}):
                if name in local and local[name] not in found:
                    found.add(local[name])
                    waiting.append(local[name])
    return found


class Filters(unittest.TestCase):
    def test_check_wrappers_runs_wherever_what_the_command_is_built_from_changes(self):
        """The command packs the kit's scripts and manifest of pins, and is
        built from the crates it depends on at the lockfile's versions: a
        change to any of them changes what the wrappers run."""
        text = (ROOT / ".github/workflows/check-wrappers.yml").read_text()
        listed = re.search(r"(?m)^    paths: &paths\n((?:      - .*\n)+)", text)
        paths = {line.removeprefix("      - ") for line in listed.group(1).splitlines()}
        scripts = carried("lunarlight-check")
        self.assertIn(".github/scripts/kit-diff.sh", scripts)
        self.assertIn(".github/tools.json", scripts)
        crates = depended("lunarlight-check")
        self.assertIn("crates/lunarlight-doctor", crates)
        wanted = scripts | {f"{crate}/**" for crate in crates} | {"Cargo.toml", "Cargo.lock"}
        self.assertEqual(sorted(wanted - paths), [])

    def test_check_release_s_dry_run_runs_wherever_the_build_a_release_makes_changes(self):
        """A pull request or a push that changes the command, its release
        script, what writes and checks its notices, the workflow or the
        lockfile builds and packs it as a release would, releasing nothing;
        a tag's push is held to no path."""
        text = (ROOT / ".github/workflows/check-release.yml").read_text()
        listed = re.search(r"(?m)^    paths: &paths\n((?:      - .*\n)+)", text)
        self.assertEqual({line.removeprefix("      - ") for line in listed.group(1).splitlines()}, {
            "crates/lunarlight-check/**", ".github/scripts/check-release.sh",
            ".github/scripts/licences.py", ".github/scripts/third_party.py",
            ".github/about.toml", ".github/third-party.hbs",
            ".github/workflows/check-release.yml", "Cargo.lock"})
        self.assertRegex(on(ROOT / ".github/workflows/check-release.yml"), r"(?m)^  pull_request:\n    paths: \*paths$")
        dry_run = re.search(r"(?ms)^  dry-run:\n(.*?)(?=^  \S)", text).group(1)
        self.assertIn("check-release.sh build x86_64-unknown-linux-musl", dry_run)
        self.assertIn("check-release.sh publish", dry_run)
        self.assertNotIn("matrix", dry_run)
        self.assertIn("DRY_RUN: ${{ github.ref_type != 'tag' && '1' || '' }}", text)


if __name__ == "__main__":
    unittest.main()
