"""settings.py over answers of GitHub's as it gives them, and over every
workflow of this repository: python3 -m unittest discover .github/scripts"""
import contextlib
import io
import pathlib
import re
import unittest
from unittest import mock

import approved
import settings

ROOT = pathlib.Path(__file__).resolve().parents[2]
REVIEWED = {"type": "required_reviewers", "reviewers": [{"type": "User", "reviewer": {"login": "owner"}}]}
TAG = {"type": "tag", "name": "v*"}


def environment(name: str, **more) -> dict:
    return {"name": name, "protection_rules": [{"type": "branch_policy"}, REVIEWED], "can_admins_bypass": False,
            "deployment_branch_policy": {"protected_branches": False, "custom_branch_policies": True}, **more}


def ruleset(*tags: str, **more) -> dict:
    return {"id": 1, "target": "tag", "enforcement": "active", "rules": [{"type": rule} for rule in settings.KEPT],
            "conditions": {"ref_name": {"include": [f"refs/tags/{tag}" for tag in tags], "exclude": []}}, **more}


class Named(unittest.TestCase):
    def test_every_environment_of_the_workflows_is_read(self):
        named, written = set(), 0
        for path in sorted((ROOT / ".github/workflows").glob("*.yml")):
            text = path.read_text()
            written += len(re.findall(r"(?m)^\s+environment:", re.sub(r"(?m)^      environment:\n", "", text)))
            named |= settings.environments(text)
        self.assertTrue(written)
        self.assertLessEqual({"crates", "crates-more", "npm", "packagist", "go", "swift", "maven", "publish",
                              "pypi-native", "pypi-cassette"}, named)
        self.assertFalse([name for name in named if "$" in name])
        self.assertLessEqual({*settings.UNASKED, *settings.BRANCHES, *settings.HELD}, named)

    def test_a_matrix_is_read_from_its_own_job(self):
        text = ("jobs:\n  a:\n    environment: a-${{ matrix.package }}\n    strategy:\n      matrix:\n"
                "        package: [x, y-z]\n  b:\n    environment: b\n    strategy:\n      matrix:\n"
                "        package: [w]\n")
        self.assertEqual(settings.environments(text), {"a-x", "a-y-z", "b"})
        with self.assertRaisesRegex(ValueError, "are not read"):
            settings.environments("  a:\n    environment: a-${{ matrix.package }}\n")

    def test_every_tag_a_workflow_starts_at_is_kept(self):
        for path in (ROOT / ".github/workflows").glob("*.yml"):
            for tags in re.findall(r"(?m)^    tags: \[(.*)\]$", path.read_text()):
                self.assertLessEqual(set(re.findall(r'"([^"]+)"', tags)), set(settings.TAGS), path.name)


class Environments(unittest.TestCase):
    def test_one_that_waits_for_its_reviewer_at_a_version_tag_is_guarded(self):
        self.assertEqual(settings.unguarded("npm", environment("npm"), [TAG]), [])
        self.assertEqual(settings.unguarded("publish", environment("publish"), [{"type": "branch", "name": "main"}]), [])

    def test_one_that_is_not_there_is_named(self):
        self.assertIn("`npm` is not there", settings.unguarded("npm", None, [])[0])

    def test_one_that_waits_for_nobody_is_named_unless_something_else_is_asked(self):
        for rules in ([], [{"type": "required_reviewers", "reviewers": []}], [{"type": "wait_timer"}]):
            with self.subTest(rules=rules):
                held = environment("npm", protection_rules=rules)
                self.assertEqual(settings.unguarded("npm", held, [TAG]),
                                 ["the environment `npm` waits for nobody's approval"])
                self.assertEqual(settings.unguarded("crates-more", held, [TAG]), [])

    def test_one_that_takes_anything_else_is_named(self):
        for takes, said in (([], "no list of its own"), ([TAG, {"type": "tag", "name": "*"}], "the tag `*`"),
                            ([{"type": "branch", "name": "v*"}], "the branch `v*`")):
            with self.subTest(takes=takes):
                wrong = settings.unguarded("npm", environment("npm"), takes)
                self.assertEqual(len(wrong), 1)
                self.assertIn(said, wrong[0])
        self.assertEqual(len(settings.unguarded("publish", environment("publish"), [TAG])), 1)

    def test_one_an_administrator_may_pass_over_is_named_where_it_is_held(self):
        for more in ({"can_admins_bypass": True}, {"can_admins_bypass": None}):
            self.assertEqual(len(settings.unguarded("crates", environment("crates", **more), [TAG])), 1)
            self.assertEqual(settings.unguarded("npm", environment("npm", **more), [TAG]), [])


class Tags(unittest.TestCase):
    def test_every_kind_is_kept_by_one_ruleset_or_several(self):
        self.assertEqual(settings.loose([ruleset(*settings.TAGS)]), [])
        self.assertEqual(settings.loose([ruleset("v*"), ruleset("check-v*", "auth-v*", "web-v*")]), [])
        every = {"conditions": {"ref_name": {"include": ["~ALL"], "exclude": []}}}
        self.assertEqual(settings.loose([ruleset(**every)]), [])

    def test_a_kind_none_keeps_is_named_with_what_it_may_be(self):
        others = ruleset("v*", "auth-v*", "web-v*")
        self.assertEqual(settings.loose([others]),
                         ["no ruleset keeps the tags `check-v*` from creation, deletion, update"])
        self.assertEqual(settings.loose([others, ruleset("check-v*", rules=[{"type": "creation"}])]),
                         ["no ruleset keeps the tags `check-v*` from deletion, update"])

    def test_a_ruleset_that_is_off_or_of_branches_or_leaves_some_out_keeps_none(self):
        left = {"conditions": {"ref_name": {"include": ["~ALL"], "exclude": ["refs/tags/v9*"]}}}
        for more in ({"enforcement": "disabled"}, {"enforcement": "evaluate"}, {"target": "branch"}, left):
            with self.subTest(more=more):
                self.assertEqual(len(settings.loose([ruleset(*settings.TAGS, **more)])), len(settings.TAGS))


class Asked(unittest.TestCase):
    """`faults` over an API that answers from a table, by its path."""

    def faults(self, held: list[dict], rules: set[str] = frozenset(settings.MAIN), sets=None) -> list[str]:
        sets = [ruleset(*settings.TAGS)] if sets is None else sets

        def asked(path: str) -> object:
            path, _, query = path.partition("?")
            if path == "environments":
                page = int(re.search(r"&page=(\d+)", query).group(1))
                return {"environments": held[(page - 1) * settings.PAGE:page * settings.PAGE]}
            if path.endswith("/deployment-branch-policies"):
                return {"branch_policies": [TAG]}
            if path == "rulesets":
                return [{"id": 7, "target": "branch"}, *({"id": at, "target": "tag"} for at, _ in enumerate(sets))]
            if path == "rules/branches/main":
                return [{"type": rule} for rule in rules]
            return sets[int(path.removeprefix("rulesets/"))]

        with mock.patch.object(approved, "asked", asked):
            return settings.faults({"npm"})

    def test_what_is_guarded_is_held_and_every_page_is_read(self):
        self.assertEqual(self.faults([environment("npm")]), [])
        many = [environment(f"e{at}") for at in range(settings.PAGE)]
        self.assertEqual(self.faults([*many, environment("npm")]), [])

    def test_an_environment_that_takes_everything_is_named(self):
        self.assertEqual(len(self.faults([environment("npm", deployment_branch_policy=None)])), 1)

    def test_main_is_held_to_signed_commits_and_its_history(self):
        self.assertEqual(self.faults([environment("npm")], rules={"deletion", "non_fast_forward"}),
                         ["`main` is not held to required_signatures"])

    def test_the_answer_is_the_exit_status(self):
        for wrong, status in (([], 0), (["a"], 1)):
            with self.subTest(status=status), mock.patch.object(settings, "faults", return_value=wrong), \
                    contextlib.redirect_stdout(io.StringIO()) as said:
                self.assertEqual(settings.main(), status)
                self.assertEqual("::error::settings: a\n" in said.getvalue(), bool(wrong))
        with mock.patch.object(settings, "faults", side_effect=approved.Refused("no")), \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(settings.main(), 2)

    def test_the_weekly_run_asks_it_with_a_token_that_reads_alone(self):
        job = (ROOT / ".github/workflows/pins.yml").read_text().split("\n  settings:\n", 1)[1]
        self.assertIn("    permissions:\n      contents: read\n      actions: read\n", job)
        self.assertIn("run: python3 .github/scripts/settings.py\n", job)


if __name__ == "__main__":
    unittest.main()
