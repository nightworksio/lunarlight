"""Where work lands: every batch is pushed to main, so every workflow a push
or another workflow's run starts runs on main, Dependabot's updates are
made against it, and the justfile's checks of what is not pushed yet read
from origin/main: python3 -m unittest discover .github/scripts"""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORKFLOWS = sorted((ROOT / ".github/workflows").glob("*.yml"))
# The workflows every push to main runs, whatever it changes.
EVERY = ["ci", "codeql", "php", "python", "scorecard", "security", "sonar"]
# Those a push to main runs only where it changes their paths.
PATHS = ["check-wrappers", "fuzz", "kit"]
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
                self.assertEqual(found, ["main"])

    def test_a_workflow_a_tag_starts_is_started_by_its_own_tags_alone(self):
        for path in WORKFLOWS:
            found = re.search(r"(?ms)^  push:\n(.*?)(?=^  \S|\Z)", on(path))
            tags = re.search(r"(?m)^    tags: \[(.*)\]$", found.group(1)) if found else None
            with self.subTest(workflow=path.stem):
                self.assertEqual(tags and [tag.strip('"') for tag in tags.group(1).split(", ")],
                                 TAGGED.get(path.stem))

    def test_no_job_of_the_components_releases_runs_for_a_tag_of_another_workflow(self):
        """A release made by hand for a tag TAGGED names, which another
        workflow releases, starts release.yml too: each of its jobs passes
        over it."""
        text = (ROOT / ".github/workflows/release.yml").read_text()
        jobs = re.findall(r"(?m)^  ([a-z-]+):\n((?:    .*\n|\n)*)", text.split("\njobs:\n", 1)[1])
        self.assertTrue(jobs)
        for name, body in jobs:
            condition = re.search(r"(?m)^    if: \$\{\{ (.*) \}\}$", body)
            with self.subTest(job=name):
                self.assertIsNotNone(condition)
                for tags in TAGGED.values():
                    for tag in tags:
                        self.assertIn(f"!startsWith(github.event.release.tag_name, '{tag.rstrip('*')}')",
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


if __name__ == "__main__":
    unittest.main()
