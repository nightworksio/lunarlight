"""kit-train.py's steps that release, propose and tag, over a plan and a
pull request made for the test and an API answered from JSON
(kit_train_case.py): python3 -m unittest discover .github/scripts"""
import base64
import json
import subprocess
import unittest

from kit_train_case import api_calls, nights, outputs, pushes, REPOSITORY, sha, swept, Train


class Propose(Train):
    GATED = sha(7)

    def setUp(self):
        super().setUp()
        self.plan = self.root / "plan"
        (self.plan / "files/crates/one").mkdir(parents=True)
        (self.plan / "files/crates/one/CHANGELOG.md").write_text("## [0.2.0]\n")
        (self.plan / "plan.json").write_text(json.dumps({"tag": "v0.2.0", "sha": self.GATED,
                                                         "written": ["crates/one/CHANGELOG.md"],
                                                         "deleted": ["old.txt"]}))
        (self.plan / "message").write_text(f"chore(release): v0.2.0\n\nEvery package.\n\nTrain-Gated: {self.GATED}\n")
        (self.plan / "notes.md").write_text("### Added\n\n- **one:** More\n")

    def answers(self, branch: bool = False, pull: bool = False, **more) -> dict:
        return {f"GET repos/{REPOSITORY}/git/matching-refs/heads/release":
                [{"ref": "refs/heads/release"}] if branch else [{"ref": "refs/heads/release-notes"}],
                f"POST repos/{REPOSITORY}/git/refs": {}, f"PATCH repos/{REPOSITORY}/git/refs/heads/release": {},
                "POST graphql": {"data": {"createCommitOnBranch": {"commit": {"oid": sha(8)}}}},
                f"GET repos/{REPOSITORY}/pulls?head=acme:release&state=open": [{"number": 5}] if pull else [],
                f"POST repos/{REPOSITORY}/pulls": {"number": 6}, f"PATCH repos/{REPOSITORY}/pulls/5": {}, **more}

    def test_the_branch_is_made_at_the_gated_commit_and_the_release_commit_and_pull_request_on_it(self):
        run = self.train("propose", self.answers(), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = api_calls(self.log)
        self.assertEqual([(call["method"], call["path"]) for call in calls], [
            ("GET", f"repos/{REPOSITORY}/git/matching-refs/heads/release"),
            ("POST", f"repos/{REPOSITORY}/git/refs"), ("POST", "graphql"),
            ("GET", f"repos/{REPOSITORY}/pulls?head=acme:release&state=open"), ("POST", f"repos/{REPOSITORY}/pulls")])
        self.assertEqual(calls[1]["body"], {"ref": "refs/heads/release", "sha": self.GATED})
        given = calls[2]["body"]["variables"]["input"]
        self.assertEqual(given["expectedHeadOid"], self.GATED)
        self.assertEqual(given["branch"], {"repositoryNameWithOwner": REPOSITORY, "branchName": "release"})
        self.assertEqual(given["message"]["headline"], "chore(release): v0.2.0")
        self.assertTrue(given["message"]["body"].endswith(
            f"Train-Gated: {self.GATED}\nSigned-off-by: github-actions[bot] "
            "<41898282+github-actions[bot]@users.noreply.github.com>\n"))
        self.assertEqual(given["fileChanges"], {
            "additions": [{"path": "crates/one/CHANGELOG.md", "contents": base64.b64encode(b"## [0.2.0]\n").decode()}],
            "deletions": [{"path": "old.txt"}]})
        pull = calls[4]["body"]
        self.assertEqual((pull["title"], pull["head"], pull["base"]), ("chore(release): v0.2.0", "release", "main"))
        self.assertIn("<!-- notes -->\n### Added\n\n- **one:** More\n<!-- /notes -->", pull["body"])
        self.assertIn("close and reopen it to start its checks", pull["body"])
        self.assertEqual(outputs(self.root), {"commit": sha(8), "pull": "6"})

    def test_a_branch_and_a_pull_request_there_already_are_brought_up_to_date(self):
        run = self.train("propose", self.answers(branch=True, pull=True), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = api_calls(self.log)
        self.assertEqual((calls[1]["method"], calls[1]["body"]), ("PATCH", {"sha": self.GATED, "force": True}))
        self.assertEqual((calls[-1]["method"], calls[-1]["path"]), ("PATCH", f"repos/{REPOSITORY}/pulls/5"))
        self.assertEqual(outputs(self.root)["pull"], "5")

    def test_an_app_signs_off_as_its_bot_and_its_pull_request_needs_no_reopening(self):
        answers = self.answers(**{"GET users/train-app[bot]": {"id": 99}})
        run = self.train("propose", answers, PLAN=str(self.plan), APP_SLUG="train-app")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = api_calls(self.log)
        commit = next(call for call in calls if call["path"] == "graphql")
        self.assertTrue(commit["body"]["variables"]["input"]["message"]["body"].endswith(
            "Signed-off-by: train-app[bot] <99+train-app[bot]@users.noreply.github.com>\n"))
        self.assertNotIn("reopen", calls[-1]["body"]["body"])

    def test_a_commit_the_api_refused_stops_the_train(self):
        run = self.train("propose", self.answers(**{"POST graphql": {"errors": [{"message": "expected head"}]}}),
                         PLAN=str(self.plan))
        self.assertEqual(run.returncode, 1)
        self.assertIn("the release commit was not made", run.stdout)

    def test_the_default_branch_is_never_the_release_branch(self):
        run = self.train("propose", self.answers(), PLAN=str(self.plan), BRANCH="main")
        self.assertEqual(run.returncode, 1)
        self.assertIn("main cannot be the release branch", run.stdout)
        self.assertEqual(api_calls(self.log), [])

    def test_a_path_that_leaves_the_repository_stops_the_train_before_any_call(self):
        for path in ["/etc/passwd", "../outside", "crates/../../outside", "./crates/one", "crates//one", ""]:
            for key in ["written", "deleted"]:
                with self.subTest(path=path, key=key):
                    plan = {"tag": "v0.2.0", "sha": self.GATED, "written": [], "deleted": [], key: [path]}
                    (self.plan / "plan.json").write_text(json.dumps(plan))
                    self.log.write_text("")
                    run = self.train("propose", self.answers(), PLAN=str(self.plan))
                    self.assertEqual(run.returncode, 1)
                    self.assertIn("the plan names", run.stdout)
                    self.assertEqual(api_calls(self.log), [])

    def test_a_copy_linked_out_of_the_plan_stops_the_train(self):
        (self.plan / "files/crates/one/CHANGELOG.md").unlink()
        (self.plan / "files/crates/one/CHANGELOG.md").symlink_to(self.root / "secret")
        (self.root / "secret").write_text("key")
        run = self.train("propose", self.answers(), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 1)
        self.assertIn("leaves its files", run.stdout)
        self.assertEqual(api_calls(self.log), [])

    def test_notes_too_long_for_a_pull_request_are_cut_short(self):
        (self.plan / "notes.md").write_text("x" * 70000)
        run = self.train("propose", self.answers(), PLAN=str(self.plan))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        body = api_calls(self.log)[-1]["body"]["body"]
        self.assertLessEqual(len(body), 65536)
        self.assertIn("The notes are cut short here", body)


class Tag(Train):
    GATED, MADE, LANDED, TREE = sha(1), sha(2), sha(3), sha(4)
    MESSAGE = (f"chore(release): v0.2.0\n\nEvery package.\n\nTrain-Gated: {sha(1)}\n"
               "Train-Writes: one/CHANGELOG.md\nTrain-Writes: Cargo.toml\nSigned-off-by: bot <b@b>")

    def event(self, **pull) -> str:
        given = {"number": 5, "merged": True, "merge_commit_sha": self.LANDED,
                 "head": {"ref": "release", "repo": {"full_name": REPOSITORY}}, "base": {"ref": "main"},
                 "body": "Release.\n\n<!-- notes -->\n### Fixed\n\n- A slip\n<!-- /notes -->\n", **pull}
        path = self.root / "event.json"
        path.write_text(json.dumps({"action": "closed", "pull_request": given}))
        return str(path)

    def answers(self, commits: list | None = None, landed: dict | None = None, **more) -> dict:
        return {f"GET repos/{REPOSITORY}/pulls/5/commits?per_page=100": [self.made()] if commits is None else commits,
                f"GET repos/{REPOSITORY}/git/commits/{self.LANDED}": landed or {
                    "tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": self.MESSAGE},
                f"GET repos/{REPOSITORY}/git/matching-refs/tags/v0.2.0": [],
                f"GET repos/{REPOSITORY}/releases/tags/v0.2.0": {"missing": True},
                f"POST repos/{REPOSITORY}/releases": {}, f"POST repos/{REPOSITORY}/git/refs": {},
                f"POST repos/{REPOSITORY}/actions/workflows/release.yml/dispatches": {},
                f"GET repos/{REPOSITORY}/compare/{self.GATED}...{self.MADE}": self.compared(
                    "one/CHANGELOG.md", "Cargo.toml"), **more}

    def compared(self, *paths: str, renamed: dict[str, str] | None = None) -> dict:
        """What GitHub's compare answers of a release commit that changes `paths`."""
        return {"files": [{"filename": path, "status": "modified"} for path in paths]
                + [{"filename": new, "previous_filename": old, "status": "renamed"}
                   for old, new in (renamed or {}).items()]}

    def made(self, **more) -> dict:
        return {"sha": self.MADE, "parents": [{"sha": self.GATED}], "author": {"login": "github-actions[bot]"},
                "committer": {"login": "web-flow"},
                "commit": {"message": self.MESSAGE, "tree": {"sha": self.TREE}, "verification": {"verified": True},
                           "committer": {"name": "GitHub", "email": "noreply@github.com"}},
                **more}

    def train(self, command: str, answers: dict | None = None, **env: str) -> subprocess.CompletedProcess:
        """A tag job held to no gate unless `env` names one."""
        return super().train(command, answers, **{"SWEEPS": "none", "PUSH_RUNS": "none", **env})

    def tag(self, answers: dict, **env: str) -> subprocess.CompletedProcess:
        """The tag job over a pull request merged by a commit of its own,
        as every merge but a fast-forward lands one; rebase unless `env`
        says another."""
        return self.train("tag", answers, GITHUB_EVENT_PATH=self.event(),
                          **{"RELEASE_WORKFLOW": "release.yml", "MERGE": "rebase", **env})

    def test_a_fast_forward_by_default_lands_the_release_commit_itself(self):
        landed = {"sha": self.MADE, "tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}],
                  "message": self.MESSAGE}
        answers = self.answers(**{f"GET repos/{REPOSITORY}/git/commits/{self.MADE}": landed})
        run = self.train("tag", answers, GITHUB_EVENT_PATH=self.event(merge_commit_sha=self.MADE),
                         RELEASE_WORKFLOW="")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        released = next(call for call in api_calls(self.log) if call["path"] == f"repos/{REPOSITORY}/releases")
        self.assertEqual(released["body"]["target_commitish"], self.MADE)
        self.assertEqual(outputs(self.root), {"tag": "v0.2.0", "sha": self.MADE})

    def test_a_fast_forward_that_landed_another_commit_is_refused(self):
        self.log.write_text("")
        run = self.train("tag", self.answers(), GITHUB_EVENT_PATH=self.event(), RELEASE_WORKFLOW="")
        self.assertEqual(run.returncode, 1)
        self.assertIn("expected to be fast-forwarded, and the merged commit is not the release commit", run.stdout)
        self.assertFalse([call for call in api_calls(self.log) if call["method"] == "POST"])

    def test_the_merged_commit_is_released_with_the_notes_and_the_release_workflow_started(self):
        run = self.tag(self.answers(), REGISTRIES="")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = {(call["method"], call["path"]): call["body"] for call in api_calls(self.log)}
        self.assertEqual(calls[("POST", f"repos/{REPOSITORY}/releases")], {
            "tag_name": "v0.2.0", "target_commitish": self.LANDED, "name": "v0.2.0",
            "body": "### Fixed\n\n- A slip", "prerelease": False, "make_latest": "true"})
        self.assertEqual(calls[("POST", f"repos/{REPOSITORY}/actions/workflows/release.yml/dispatches")], {
            "ref": "v0.2.0", "inputs": {"tag": "v0.2.0", "registries": "", "credentials": "oidc"}})
        self.assertNotIn(("POST", f"repos/{REPOSITORY}/git/refs"), calls)
        self.assertEqual(outputs(self.root), {"tag": "v0.2.0", "sha": self.LANDED})

    def test_a_candidate_is_a_pre_release_that_is_never_the_latest(self):
        tag, message = "v0.2.0-rc.1", self.MESSAGE.replace("v0.2.0", "v0.2.0-rc.1")
        made = self.made()
        made["commit"]["message"] = message
        answers = self.answers(commits=[made], **{
            f"GET repos/{REPOSITORY}/git/commits/{self.LANDED}": {
                "tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": message},
            f"GET repos/{REPOSITORY}/git/matching-refs/tags/{tag}": [],
            f"GET repos/{REPOSITORY}/releases/tags/{tag}": {"missing": True}})
        run = self.tag(answers)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        released = next(call for call in api_calls(self.log) if call["path"] == f"repos/{REPOSITORY}/releases")["body"]
        self.assertEqual((released["tag_name"], released["prerelease"], released["make_latest"]), (tag, True, "false"))

    def test_the_tag_alone_is_made_with_the_app_s_token_where_there_is_one(self):
        for env, made in [({"TAG_TOKEN": "app"}, "app"), ({"TAG_TOKEN": ""}, "run")]:
            for github_release in ("true", "false"):
                with self.subTest(env=env, github_release=github_release):
                    self.log.write_text("")
                    run = self.tag(self.answers(), GH_TOKEN="run", GITHUB_RELEASE=github_release, **env)
                    self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                    used = {call["path"].split("/", 3)[3]: call["token"] for call in api_calls(self.log)
                            if call["method"] == "POST"}
                    self.assertEqual(used, {"releases" if github_release == "true" else "git/refs": made,
                                            "actions/workflows/release.yml/dispatches": "run"})
                    self.assertEqual({call["token"] for call in api_calls(self.log) if call["method"] == "GET"}, {"run"})

    def test_notes_edited_on_github_s_page_are_read_as_written(self):
        edited = "Release.\r\n\r\n<!-- notes -->\r\n### Fixed\r\n\r\n- A slip, said better\r\n<!-- /notes -->\r\n"
        run = self.train("tag", self.answers(), GITHUB_EVENT_PATH=self.event(body=edited), RELEASE_WORKFLOW="",
                         MERGE="rebase")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        released = next(call for call in api_calls(self.log) if call["path"] == f"repos/{REPOSITORY}/releases")
        self.assertEqual(released["body"]["body"], "### Fixed\n\n- A slip, said better")

    def test_without_a_github_release_the_tag_alone_is_made(self):
        run = self.tag(self.answers(), GITHUB_RELEASE="false", RELEASE_WORKFLOW="")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        calls = {(call["method"], call["path"]): call["body"] for call in api_calls(self.log)}
        self.assertEqual(calls[("POST", f"repos/{REPOSITORY}/git/refs")],
                         {"ref": "refs/tags/v0.2.0", "sha": self.LANDED})
        self.assertNotIn(("POST", f"repos/{REPOSITORY}/releases"), calls)
        self.assertFalse(any("dispatches" in path for _, path in calls))

    def test_a_train_tagged_and_released_already_only_starts_the_release_again(self):
        answers = self.answers(**{
            f"GET repos/{REPOSITORY}/git/matching-refs/tags/v0.2.0":
                [{"ref": "refs/tags/v0.2.0", "object": {"sha": self.LANDED}}],
            f"GET repos/{REPOSITORY}/releases/tags/v0.2.0": {"id": 1}})
        run = self.tag(answers)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        posted = [call["path"] for call in api_calls(self.log) if call["method"] == "POST"]
        self.assertEqual(posted, [f"repos/{REPOSITORY}/actions/workflows/release.yml/dispatches"])

    def test_a_tag_of_another_commit_is_never_moved(self):
        answers = self.answers(**{f"GET repos/{REPOSITORY}/git/matching-refs/tags/v0.2.0":
                                  [{"ref": "refs/tags/v0.2.0", "object": {"sha": sha(9)}}]})
        run = self.tag(answers)
        self.assertEqual(run.returncode, 1)
        self.assertIn(f"v0.2.0 is a tag of {sha(9)} already", run.stdout)
        self.assertFalse([call for call in api_calls(self.log) if call["method"] == "POST"])

    def test_what_landed_must_be_the_release_commit_on_the_gated_commit_merged_as_expected(self):
        made = self.made()
        landed = {"tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": self.MESSAGE}
        cases = [
            ({"commits": [made, made]}, {}, "holds 2 commits, and the train makes one"),
            ({"commits": [dict(made, parents=[{"sha": sha(9)}])]}, {}, "does not stand on the commit the train gated"),
            ({"commits": [dict(made, commit=dict(made["commit"], message="fix: x"))]}, {},
             "names no tag of the train's"),
            ({"commits": [dict(made, author={"login": "someone"})]}, {},
             "the release commit was not made by github-actions[bot]"),
            ({"commits": [dict(made, author=None)]}, {}, "the release commit was not made by github-actions[bot]"),
            ({}, {"APP_SLUG": "train-app"}, "the release commit was not made by train-app[bot]"),
            ({"commits": [dict(made, commit=dict(made["commit"], verification={"verified": False}))]}, {},
             "carries no signature GitHub verified"),
            ({"commits": [dict(made, commit={"message": self.MESSAGE, "tree": {"sha": self.TREE}})]}, {},
             "carries no signature GitHub verified"),
            ({"landed": dict(landed, tree={"sha": sha(9)})}, {}, "holds another tree than the release commit"),
            ({"landed": dict(landed, parents=[{"sha": "a"}, {"sha": "b"}])}, {}, "merged by rebase, and the merged"),
            ({"landed": dict(landed, message="squashed (#5)")}, {}, "another message than the release commit"),
            ({}, {"MERGE": "merge"}, "expected to be merged by a merge commit, and the merged commit has 1 parents"),
            ({}, {"MERGE": "fast"}, "fast is no merge; name one of fast-forward, merge, rebase, squash"),
        ]
        for given, env, said in cases:
            with self.subTest(said=said):
                self.log.write_text("")
                run = self.tag(self.answers(**given), **env)
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn(said, run.stdout)
                self.assertFalse([call for call in api_calls(self.log) if call["method"] == "POST"])

    def test_a_squash_or_a_merge_is_taken_where_it_is_expected(self):
        landed = {"tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": "squashed (#5)"}
        self.assertEqual(self.tag(self.answers(landed=landed), MERGE="squash").returncode, 0)
        landed = dict(landed, parents=[{"sha": self.GATED}, {"sha": self.MADE}])
        self.assertEqual(self.tag(self.answers(landed=landed), MERGE="merge").returncode, 0)

    def test_a_commit_forged_as_the_train_s_is_refused_before_anything_is_written(self):
        made = self.made()
        compare = f"GET repos/{REPOSITORY}/compare/{self.GATED}...{self.MADE}"
        cases = [
            # Authored as the bot and signed with a person's own key.
            ({"commits": [dict(made, committer={"login": "someone"},
                               commit=dict(made["commit"], committer={"name": "s", "email": "s@s"}))]},
             "was not committed by GitHub"),
            ({"commits": [dict(made, committer={"login": "web-flow"},
                               commit=dict(made["commit"], committer={"name": "s", "email": "s@s"}))]},
             "was not committed by GitHub"),
            ({"commits": [dict(made, committer=None)]}, "was not committed by GitHub"),
            ({compare: self.compared("one/CHANGELOG.md", "Cargo.toml", "src/lib.rs")},
             "changes src/lib.rs, which its plan does not write"),
            ({compare: self.compared("one/CHANGELOG.md", renamed={"src/lib.rs": "Cargo.toml"})},
             "changes src/lib.rs, which its plan does not write"),
            ({compare: self.compared(".github/workflows/release.yml")}, "changes .github/workflows/release.yml, under"),
            ({compare: {"files": []}}, "changes 0 files, which the train cannot check whole"),
            ({compare: self.compared(*[f"f{n}" for n in range(300)])}, "changes 300 files"),
        ]
        for given, said in cases:
            with self.subTest(said=said):
                self.log.write_text("")
                run = self.tag(self.answers(**given))
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn(said, run.stdout)
                self.assertFalse([call for call in api_calls(self.log) if call["method"] == "POST"])

    def test_a_listed_path_under_github_s_directory_is_refused_too(self):
        message = self.MESSAGE.replace("Train-Writes: Cargo.toml", "Train-Writes: .github/x.yml")
        made = self.made(commit=dict(self.made()["commit"], message=message))
        compare = f"GET repos/{REPOSITORY}/compare/{self.GATED}...{self.MADE}"
        landed = {"tree": {"sha": self.TREE}, "parents": [{"sha": self.GATED}], "message": message}
        run = self.tag(self.answers(commits=[made], landed=landed,
                                    **{compare: self.compared("one/CHANGELOG.md", ".github/x.yml")}))
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("changes .github/x.yml, under .github/", run.stdout)

    def test_the_app_s_bot_makes_the_release_commit_where_an_app_is_given(self):
        answers = self.answers(commits=[self.made(author={"login": "train-app[bot]"})])
        run = self.tag(answers, APP_SLUG="train-app")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_the_gated_commit_is_held_to_every_gate_again_before_anything_is_written(self):
        night = f"GET repos/{REPOSITORY}/actions/workflows/ci.yml/runs?event=schedule&branch=main&per_page=100"
        pushed = f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.GATED}&event=push&per_page=100"
        green = {**swept("ci.yml", {self.GATED: ("completed", "success")}), pushed: pushes({"ci.yml": "success"})}
        for more, said in [({}, ""),
                           ({night: nights({self.GATED: ("completed", "failure")})}, "its night of ci.yml ended failure"),
                           ({night: nights({})}, "no night of ci.yml ran it"),
                           ({pushed: pushes({"ci.yml": "failure"})}, "its push run of ci.yml ended failure")]:
            with self.subTest(said=said):
                self.log.write_text("")
                run = self.tag(self.answers(**{**green, **more}), SWEEPS="ci.yml", PUSH_RUNS="all")
                if not said:
                    self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                    continue
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn(f"the gated commit {self.GATED} did not pass every gate: {said}", run.stdout)
                self.assertFalse([call for call in api_calls(self.log) if call["method"] == "POST"])

    def test_an_issue_opened_since_the_train_left_holds_the_tag(self):
        asked = f"GET repos/{REPOSITORY}/issues?labels=night-find&state=open&per_page=100"
        run = self.tag(self.answers(**{asked: [{"html_url": "https://i/1"}]}), HOLD_LABEL="night-find")
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("holds the train", run.stdout)
        self.assertFalse([call for call in api_calls(self.log) if call["method"] == "POST"])
        run = self.tag(self.answers(**{asked: []}), HOLD_LABEL="night-find")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_the_sweeps_by_default_are_the_gated_commit_s_scheduled_workflows(self):
        listing = f"GET repos/{REPOSITORY}/contents/.github/workflows?ref={self.GATED}"
        content = {name: base64.b64encode(text.encode()).decode() for name, text in [
            ("nightly.yml", "on:\n  schedule:\n    - cron: '0 3 * * *'\n"), ("pushed.yml", "on:\n  push:\n")]}
        answers = self.answers(**{
            listing: [{"name": "pushed.yml", "type": "file"}, {"name": "nightly.yml", "type": "file"},
                      {"name": "README.md", "type": "file"}, {"name": "parts", "type": "dir"}],
            **{f"GET repos/{REPOSITORY}/contents/.github/workflows/{name}?ref={self.GATED}": {"content": text}
               for name, text in content.items()},
            **swept("nightly.yml", {self.GATED: ("completed", "failure")})})
        run = self.tag(answers, SWEEPS="")
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("its night of nightly.yml ended failure", run.stdout)
        self.assertNotIn("pushed.yml", " ".join(call["path"] for call in api_calls(self.log) if "runs" in call["path"]))

    def test_an_event_that_is_no_merged_release_pull_request_is_refused(self):
        for pull in [{"merged": False}, {"head": {"ref": "feature", "repo": {"full_name": REPOSITORY}}},
                     {"head": {"ref": "release", "repo": {"full_name": "fork/app"}}}, {"base": {"ref": "next"}}]:
            with self.subTest(pull=pull):
                run = self.train("tag", self.answers(), GITHUB_EVENT_PATH=self.event(**pull))
                self.assertEqual(run.returncode, 1)
                self.assertIn("no release pull request from release merged into the default branch", run.stdout)
                self.assertEqual(api_calls(self.log), [])


if __name__ == "__main__":
    unittest.main()
