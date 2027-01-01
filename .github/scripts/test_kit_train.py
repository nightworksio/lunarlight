"""kit-train.py's steps that plan a release, fill, pick, version, changelogs
and collect, over histories made for the test, git-cliff as
.github/tools.json pins it, and an API answered from JSON
(kit_train_case.py): python3 -m unittest discover .github/scripts"""
import base64
import json
import subprocess
import unittest

from kit_train_case import api_calls, CLIFF, outputs, pushes, REPOSITORY, sha, swept, Train


class Pick(Train):
    def setUp(self):
        super().setUp()
        self.a, self.b, self.c = (self.commit(f"fix: {name}") for name in "abc")

    def night(self, name: str, runs: dict, by_hand: dict | None = None) -> dict:
        return swept(name, runs, by_hand)

    def push(self, commit: str, runs: dict[str, str]) -> dict:
        return {f"GET repos/{REPOSITORY}/actions/runs?head_sha={commit}&event=push&per_page=100": pushes(runs)}

    def test_the_newest_commit_every_night_and_push_passed_is_taken_and_checked_out(self):
        done = ("completed", "success")
        answers = {**self.night("ci.yml", {self.c: ("completed", "failure"), self.b: done, self.a: done}),
                   **self.night("fuzz.yml", {self.c: done, self.b: done}),
                   **self.push(self.b, {"ci.yml": "success", "php.yml": "skipped"})}
        run = self.train("pick", answers, SWEEPS="ci.yml fuzz.yml")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(outputs(self.root), {"sha": self.b})
        self.assertEqual(self.git("rev-parse", "HEAD"), self.b)
        self.assertIn(f"{self.c[:12]} is not green: its night of ci.yml ended failure", run.stdout)

    def test_a_night_still_running_or_missing_is_not_green(self):
        answers = {**self.night("ci.yml", {self.c: ("in_progress", None)})}
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 1)
        self.assertIn("its night of ci.yml ended in_progress", run.stdout)
        self.assertIn(f"{self.b[:12]} is not green: no night of ci.yml ran it", run.stdout)
        self.assertIn("no commit of the newest 3 on main passed every gate, so no train leaves", run.stdout)

    def test_every_push_run_must_have_passed_and_one_must_have_run(self):
        for runs, said in [({"ci.yml": "success", "php.yml": "failure"}, "its push run of php.yml ended failure"),
                           ({}, "no push ran it")]:
            with self.subTest(runs=runs):
                run = self.train("pick", self.push(self.c, runs), SWEEPS="none", SHA=self.c)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)

    def test_the_newest_push_run_of_a_workflow_answers_for_it(self):
        answer = {"workflow_runs": [
            {"id": 1, "path": ".github/workflows/ci.yml", "status": "completed", "conclusion": "failure"},
            {"id": 2, "path": ".github/workflows/ci.yml", "status": "completed", "conclusion": "success"}]}
        run = self.train("pick", {f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.c}&event=push&per_page=100":
                                  answer}, SWEEPS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(outputs(self.root), {"sha": self.c})

    def test_the_push_runs_named_must_each_have_passed(self):
        run = self.train("pick", self.push(self.c, {"ci.yml": "success"}), SWEEPS="none", PUSH_RUNS="ci.yml php.yml")
        self.assertEqual(run.returncode, 1)
        self.assertIn("no push run of php.yml", run.stdout)

    def test_with_no_gate_the_head_is_taken(self):
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(outputs(self.root), {"sha": self.c})
        self.assertEqual(api_calls(self.log), [])

    def test_an_open_issue_of_the_label_that_holds_the_train_lets_no_commit_leave(self):
        asked = f"GET repos/{REPOSITORY}/issues?labels=night-find&state=open&per_page=100"
        issue, pull = {"html_url": "https://i/1"}, {"html_url": "https://i/2", "pull_request": {}}
        for dry in ["false", "true"]:
            with self.subTest(dry=dry):
                run = self.train("pick", {asked: [pull, issue]}, SWEEPS="none", PUSH_RUNS="none",
                                 HOLD_LABEL="night-find", DRY_RUN=dry)
                self.assertEqual(run.returncode, 1)
                self.assertIn("an open issue labelled night-find holds the train, so none leaves until it is closed: "
                              "https://i/1\n", run.stdout)
                self.assertEqual(outputs(self.root), {})
        run = self.train("pick", {asked: [pull]}, SWEEPS="none", PUSH_RUNS="none", HOLD_LABEL="night-find")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(outputs(self.root), {"sha": self.c})

    def test_the_sweeps_by_default_are_the_workflows_with_a_schedule(self):
        workflows = self.repo / ".github/workflows"
        workflows.mkdir(parents=True)
        (workflows / "nightly.yml").write_text("on:\n  schedule:\n    - cron: '0 3 * * *'\n")
        (workflows / "pushed.yml").write_text("on:\n  push:\n")
        run = self.train("pick", self.night("nightly.yml", {self.c: ("completed", "success")}), PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual([call["path"] for call in api_calls(self.log)],
                         [f"repos/{REPOSITORY}/actions/workflows/nightly.yml/runs?event={event}&branch=main"
                          "&per_page=100" for event in ["schedule", "workflow_dispatch"]])

    def test_a_sweep_started_by_hand_answers_for_its_commit_as_a_night_does(self):
        done = ("completed", "success")
        answers = self.night("ci.yml", {self.b: done}, by_hand={self.c: done})
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(outputs(self.root), {"sha": self.c})
        answers = self.night("ci.yml", {self.c: done}, by_hand={self.c: ("completed", "failure")})
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none", SHA=self.c)
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("its night of ci.yml ended failure", run.stdout)

    def test_a_commit_asked_for_must_be_on_the_branch_and_green(self):
        self.git("checkout", "-q", "-b", "side", self.a)
        side = self.commit("fix: side", "b.txt")
        self.git("checkout", "-q", "main")
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", SHA=side)
        self.assertEqual(run.returncode, 1)
        self.assertIn(f"{side} is not on main", run.stdout)
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", SHA=self.a)
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(outputs(self.root), {"sha": self.a})
        self.assertEqual(self.train("pick", {}, SWEEPS="none", SHA="--all").returncode, 1)

    def test_a_train_leaves_from_the_default_branch_alone_unless_it_is_a_dry_run(self):
        run = self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", REF_NAME="feature")
        self.assertEqual(run.returncode, 1)
        self.assertIn("a train leaves from main, and this run is on feature", run.stdout)
        self.assertEqual(self.train("pick", {}, SWEEPS="none", PUSH_RUNS="none", REF_NAME="feature",
                                    DRY_RUN="true").returncode, 0)

    def shards(self, name: str, runs: list[tuple[str, str, str, str]]) -> dict:
        """A sharded sweep's runs, each its event, its name, its commit and
        its conclusion, the newest first."""
        found = {}
        for event in ["schedule", "workflow_dispatch"]:
            found[f"GET repos/{REPOSITORY}/actions/workflows/{name}/runs?event={event}&branch=main&per_page=100"] = {
                "workflow_runs": [{"id": 100 - at, "display_title": title, "head_sha": commit, "status": "completed",
                                   "conclusion": conclusion}
                                  for at, (kind, title, commit, conclusion) in enumerate(runs) if kind == event]}
        return found

    def test_a_sharded_sweep_is_green_where_the_newest_run_of_every_shard_passed(self):
        runs = [("workflow_dispatch", "whole, day 2", self.c, "success"),
                ("workflow_dispatch", "whole, day 1", self.c, "success"),
                ("schedule", "whole, day 0", self.c, "success"),
                ("schedule", "whole, day 1", self.c, "failure"),
                ("schedule", "whole, day 2", self.b, "success")]
        run = self.train("pick", self.shards("whole.yml", runs), SWEEPS="whole.yml[day=0..2]", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(outputs(self.root), {"sha": self.c})

    def test_a_sharded_sweep_with_a_shard_missing_or_red_is_not_green(self):
        runs = [("schedule", "whole, day 1", self.c, "failure"),
                ("workflow_dispatch", "whole, day 1", self.c, "success"),
                ("schedule", "whole, day 0", self.c, "success"),
                ("schedule", "whole", self.c, "success"),
                ("schedule", "whole, day 12", self.c, "success")]
        answers = {**self.shards("whole.yml", runs), **self.night("ci.yml", {})}
        run = self.train("pick", answers, SWEEPS="ci.yml whole.yml[day=0,1,2]",
                         PUSH_RUNS="none", SHA=self.c)
        self.assertEqual(run.returncode, 1)
        self.assertIn("no night of ci.yml ran it", run.stdout)
        self.assertIn("its night of whole.yml[day=1] ended failure", run.stdout)
        self.assertIn("no night of whole.yml[day=2] ran it", run.stdout)
        self.assertNotIn("whole.yml[day=0]", run.stdout)

    def test_a_sharded_sweep_that_names_no_shards_is_refused(self):
        for given in ["whole.yml[day=]", "whole.yml[day=6..0]", "whole.yml[day=a..b]", "whole.yml[=1]",
                      "whole.yml[day=1;2]"]:
            with self.subTest(sweeps=given):
                run = self.train("pick", {}, SWEEPS=given, PUSH_RUNS="none")
                self.assertEqual(run.returncode, 1)
                self.assertEqual(api_calls(self.log), [])

    def test_a_dry_run_with_sweeps_running_on_the_head_ends_well_and_says_what_it_waits_for(self):
        summary = self.root / "summary"
        answers = self.night("ci.yml", {})
        waiting = {"WAITING": "2", "FILLED": "whole.yml[day=1]", "FILL_SHA": self.c}
        run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none", DRY_RUN="true",
                         GITHUB_STEP_SUMMARY=str(summary), **waiting)
        self.assertEqual(run.returncode, 0, run.stdout)
        said = f"filled: whole.yml[day=1]; waiting for 2 runs on {self.c}"
        self.assertIn(f"no commit of the newest 3 on main is green yet; {said}", run.stdout)
        self.assertIn(said, summary.read_text())
        self.assertEqual(outputs(self.root), {"sha": ""})
        self.assertEqual(self.git("rev-parse", "HEAD"), self.c)

    def test_a_run_with_no_green_commit_fails_unless_it_is_a_dry_run_that_waits(self):
        answers = self.night("ci.yml", {})
        for env in [{"WAITING": "2"}, {"WAITING": "0", "DRY_RUN": "true"}, {"DRY_RUN": "true"}]:
            with self.subTest(env=env):
                run = self.train("pick", answers, SWEEPS="ci.yml", PUSH_RUNS="none", **env)
                self.assertEqual(run.returncode, 1, run.stdout)
                self.assertIn("passed every gate, so no train leaves", run.stdout)

    def test_a_gate_that_names_no_workflow_file_is_refused(self):
        run = self.train("pick", {}, SWEEPS="ci", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 1)
        self.assertIn("ci is no workflow's file", run.stdout)


class Fill(Train):
    HEAD, OLD = sha(11), sha(12)

    def answers(self, **more) -> dict:
        done = ("completed", "success")
        return {f"GET repos/{REPOSITORY}/branches/main": {"commit": {"sha": self.HEAD}},
                f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.HEAD}&event=push&per_page=100":
                    pushes({"ci.yml": "success"}),
                **swept("ci.yml", {self.OLD: done}),
                **swept("fuzz.yml", {self.HEAD: ("completed", "failure")}),
                **swept("whole.yml", {}),
                f"POST repos/{REPOSITORY}/actions/workflows/ci.yml/dispatches": {},
                f"POST repos/{REPOSITORY}/actions/workflows/whole.yml/dispatches": {}, **more}

    def whole(self, runs: list[tuple[str, str, str]]) -> dict:
        """whole's runs, each its event, its name and its conclusion, all on
        the head, the newest first."""
        found = {}
        for event in ["schedule", "workflow_dispatch"]:
            found[f"GET repos/{REPOSITORY}/actions/workflows/whole.yml/runs?event={event}&branch=main&per_page=100"] = {
                "workflow_runs": [{"id": 100 - at, "display_title": title, "head_sha": self.HEAD,
                                   "status": "completed" if conclusion else "in_progress", "conclusion": conclusion}
                                  for at, (kind, title, conclusion) in enumerate(runs) if kind == event]}
        return found

    def dispatched(self) -> list[tuple[str, dict]]:
        return [(call["path"].split("/")[-2], call["body"]) for call in api_calls(self.log) if call["method"] == "POST"]

    def test_the_head_is_given_exactly_the_sweeps_and_shares_it_lacks(self):
        runs = [("schedule", "whole, day 3", "success"), ("workflow_dispatch", "whole, day 1", "failure"),
                ("workflow_dispatch", "whole, day 0", None), ("workflow_dispatch", "whole, day 2", "cancelled")]
        run = self.train("fill", self.answers(**self.whole(runs)), SWEEPS="ci.yml fuzz.yml whole.yml[day=0..4]")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.dispatched(), [
            ("ci.yml", {"ref": "main"}),
            ("whole.yml", {"ref": "main", "inputs": {"day": "2"}}),
            ("whole.yml", {"ref": "main", "inputs": {"day": "4"}})])
        self.assertEqual(outputs(self.root), {"sha": self.HEAD, "filled": "3",
                                          "started": "ci.yml whole.yml[day=2] whole.yml[day=4]", "waiting": "4"})

    def test_a_head_whose_push_runs_did_not_pass_is_given_nothing(self):
        answers = self.answers(**{f"GET repos/{REPOSITORY}/actions/runs?head_sha={self.HEAD}&event=push&per_page=100":
                                  pushes({"ci.yml": "failure"})})
        run = self.train("fill", answers, SWEEPS="ci.yml")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("is not green on push, so no sweep is started on it", run.stdout)
        self.assertEqual(self.dispatched(), [])
        self.assertEqual(outputs(self.root), {"sha": self.HEAD, "filled": "0", "started": "", "waiting": "0"})

    def test_a_head_every_sweep_ran_on_is_given_nothing(self):
        answers = self.answers(**swept("ci.yml", {}, by_hand={self.HEAD: ("in_progress", None)}))
        run = self.train("fill", answers, SWEEPS="ci.yml fuzz.yml", PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("no sweep is missing on", run.stdout)
        self.assertEqual(self.dispatched(), [])
        self.assertEqual(outputs(self.root)["waiting"], "1")

    def test_the_sweeps_by_default_are_the_head_s_scheduled_workflows(self):
        listing = f"GET repos/{REPOSITORY}/contents/.github/workflows?ref={self.HEAD}"
        nightly = base64.b64encode(b"on:\n  schedule:\n    - cron: '0 3 * * *'\n").decode()
        answers = self.answers(**{listing: [{"name": "nightly.yml", "type": "file"}],
                                  f"GET repos/{REPOSITORY}/contents/.github/workflows/nightly.yml?ref={self.HEAD}":
                                      {"content": nightly},
                                  **swept("nightly.yml", {}),
                                  f"POST repos/{REPOSITORY}/actions/workflows/nightly.yml/dispatches": {}})
        run = self.train("fill", answers, PUSH_RUNS="none")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.dispatched(), [("nightly.yml", {"ref": "main"})])


@unittest.skipIf(CLIFF is None, "git-cliff, which install-tool.sh installs, works out the version")
class Version(Train):
    def version(self, **env: str) -> tuple[subprocess.CompletedProcess, dict[str, str]]:
        run = self.train("version", **env)
        return run, outputs(self.root)

    def test_the_first_release_is_the_first_version(self):
        self.commit("feat: a start")
        run, found = self.version()
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(found, {"version": "0.1.0", "tag": "v0.1.0", "last": ""})

    def test_below_one_a_breaking_change_bumps_the_minor_and_anything_else_the_patch(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        for subject, wanted in [("fix(a): a slip", "0.1.1"), ("feat(a): more", "0.1.1"),
                                ("feat(a)!: another shape", "0.2.0")]:
            with self.subTest(subject=subject):
                self.commit(subject)
                (self.root / "outputs").unlink(missing_ok=True)
                run, found = self.version()
                self.assertEqual(run.returncode, 0, run.stdout)
                self.assertEqual(found, {"version": wanted, "tag": f"v{wanted}", "last": "v0.1.0"})

    def test_semver_bumps_the_minor_for_a_feature_and_the_major_for_a_breaking_change(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("feat(a): more")
        self.assertEqual(self.version(VERSION_RULE="semver")[1]["version"], "0.2.0")
        self.commit("fix(a)!: another shape")
        (self.root / "outputs").unlink()
        self.assertEqual(self.version(VERSION_RULE="semver")[1]["version"], "1.0.0")

    def test_a_version_below_the_first_after_tags_made_by_hand_is_the_first(self):
        self.commit("feat: a start")
        self.git("tag", "v0.0.2")
        self.commit("fix(a)!: another shape")
        run, found = self.version()
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(found, {"version": "0.1.0", "tag": "v0.1.0", "last": "v0.0.2"})
        self.assertIn("before the first version, 0.1.0", run.stdout)
        (self.root / "outputs").unlink()
        self.assertEqual(self.version(VERSION="0.0.3")[1]["version"], "0.0.3", "a version asked for is taken")

    def test_another_tag_is_no_release(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("fix(a): a slip")
        self.git("tag", "check-v0.9.0")
        self.commit("fix(a): another")
        self.git("tag", "v0.1.0-rc.1")
        self.assertEqual(self.version()[1], {"version": "0.1.1", "tag": "v0.1.1", "last": "v0.1.0"})

    def test_a_candidate_is_released_where_it_is_asked_for_and_what_follows_it_is_its_release(self):
        self.commit("feat: a start")
        self.git("tag", "v0.0.2")
        self.assertEqual(self.version(VERSION="0.1.0-rc.1")[1],
                         {"version": "0.1.0-rc.1", "tag": "v0.1.0-rc.1", "last": "v0.0.2"})
        self.git("tag", "v0.1.0-rc.1")
        self.commit("fix(a): a slip")
        for asked, wanted in [("v0.1.0-rc.10", "0.1.0-rc.10"), ("0.1.0-rc.2", "0.1.0-rc.2"), ("", "0.1.0")]:
            with self.subTest(asked=asked):
                (self.root / "outputs").unlink()
                self.assertEqual(self.version(VERSION=asked)[1]["version"], wanted)
        self.git("tag", "v0.1.0-rc.10")
        self.assertIn("0.1.0-rc.9 is not after v0.1.0-rc.10", self.version(VERSION="0.1.0-rc.9")[0].stdout)
        self.git("tag", "v0.1.0")
        self.assertIn("0.1.0-rc.11 is not after v0.1.0", self.version(VERSION="0.1.0-rc.11")[0].stdout)

    def test_the_release_a_candidate_was_of_is_cut_though_git_cliff_counts_less(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("fix(a): a slip")
        self.git("tag", "v0.2.0-rc.1")
        self.assertEqual(self.version()[1], {"version": "0.2.0", "tag": "v0.2.0", "last": "v0.2.0-rc.1"})
        self.commit("feat(a)!: another shape")
        self.git("tag", "v0.2.0")
        (self.root / "outputs").unlink()
        self.commit("fix(a): another slip")
        self.assertEqual(self.version()[1]["version"], "0.2.1")

    def test_a_candidate_nothing_landed_after_is_released_as_it_was(self):
        self.commit("feat: a start")
        for before, wanted in [("v0.0.2", "0.1.0"), ("v0.1.0", "0.1.1")]:
            self.git("tag", before)
            self.commit("fix(a): a slip")
            self.git("tag", f"v{wanted}-rc.1")
            self.commit(f"chore(release): v{wanted}-rc.1")
            with self.subTest(wanted=wanted):
                (self.root / "outputs").unlink(missing_ok=True)
                self.assertEqual(self.version()[1],
                                 {"version": wanted, "tag": f"v{wanted}", "last": f"v{wanted}-rc.1"})

    def test_a_prefix_of_its_own_names_the_tags(self):
        self.commit("feat: a start")
        self.git("tag", "release-0.3.0")
        self.commit("fix: a slip")
        self.assertEqual(self.version(TAG_PREFIX="release-")[1],
                         {"version": "0.3.1", "tag": "release-0.3.1", "last": "release-0.3.0"})

    def test_nothing_git_cliff_keeps_since_the_last_tag_is_nothing_to_release(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("test(a): one more case")
        self.commit("ci: a faster job")
        run, found = self.version()
        self.assertEqual(run.returncode, 0, run.stdout)
        self.assertEqual(found, {"version": "", "tag": "", "last": "v0.1.0"})
        self.assertIn("nothing git-cliff keeps has landed since v0.1.0", run.stdout)

    def test_a_version_asked_for_is_taken_where_it_comes_after_the_last(self):
        self.commit("feat: a start")
        self.git("tag", "v0.1.0")
        self.commit("test(a): one more case")
        self.assertEqual(self.version(VERSION="v0.3.0")[1]["version"], "0.3.0")
        for asked, said in [("0.1.0", "0.1.0 is not after v0.1.0"), ("0.3", "0.3 is no version X.Y.Z"),
                            ("01.2.3", "01.2.3 is no version X.Y.Z"), ("0.3.0-rc.0", "0.3.0-rc.0 is no version"),
                            ("0.3.0-rc1", "0.3.0-rc1 is no version"), ("0.3.0-beta.1", "nor a candidate X.Y.Z-rc.N")]:
            with self.subTest(asked=asked):
                run, _ = self.version(VERSION=asked)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)

    def test_the_configuration_is_the_project_s_own_named_from_its_directory(self):
        project = self.repo / "app"
        project.mkdir()
        self.commit("feat: a start", "app/a.txt")
        self.git("tag", "v0.1.0")
        self.commit("feat(a): more", "app/a.txt")
        rules = '[git]\nconventional_commits = true\n\n[bump]\nfeatures_always_bump_minor = false\n'
        (project / "cliff.toml").write_text(rules)
        (project / "other.toml").write_text(rules)
        for config in ["", "other.toml"]:
            with self.subTest(config=config):
                (self.root / "outputs").unlink(missing_ok=True)
                run = self.train("version", CWD=str(project), VERSION_RULE="cliff", CLIFF_CONFIG=config)
                self.assertEqual(run.returncode, 0, run.stdout)
                self.assertEqual(outputs(self.root)["version"], "0.1.1")
        (project / "cliff.toml").unlink()
        (self.root / "outputs").unlink()
        self.assertEqual(self.train("version", CWD=str(project), VERSION_RULE="cliff").returncode, 0)
        self.assertEqual(outputs(self.root)["version"], "0.2.0", "git-cliff's own rule, by the kit's configuration")

    def test_an_unknown_rule_a_bad_first_version_or_a_missing_configuration_is_refused(self):
        self.commit("feat: a start")
        for env, said in [({"VERSION_RULE": "calver"}, "calver is no version rule"),
                          ({"FIRST_VERSION": "1"}, "1 is no first version"),
                          ({"CLIFF_CONFIG": "nowhere.toml"}, "there is no git-cliff configuration nowhere.toml")]:
            with self.subTest(env=env):
                run, _ = self.version(**env)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)


@unittest.skipIf(CLIFF is None, "git-cliff, which install-tool.sh installs, writes each CHANGELOG")
class Changelogs(Train):
    def setUp(self):
        super().setUp()
        self.commit("feat(one): the first", "crates/one/src.rs")
        self.commit("fix(two): the second", "crates/two/src.rs")
        self.commit("fix(tool): the third", "crates/tool/src.rs")

    def changelogs(self, **env: str) -> subprocess.CompletedProcess:
        return self.train("changelogs", PLAN=str(self.root / "plan"), **env)

    def test_each_directory_s_changelog_holds_the_commits_that_touched_it(self):
        run = self.changelogs(TAG="v0.1.0", CHANGELOGS="crates/*\n!crates/tool")
        self.assertEqual(run.returncode, 0, run.stdout)
        one = (self.repo / "crates/one/CHANGELOG.md").read_text()
        two = (self.repo / "crates/two/CHANGELOG.md").read_text()
        self.assertIn("## [0.1.0]", one)
        self.assertIn("The first", one)
        self.assertNotIn("The second", one)
        self.assertIn("The second", two)
        self.assertFalse((self.repo / "crates/tool/CHANGELOG.md").exists())
        self.assertIn("Keep a Changelog", one)
        self.assertNotIn("\n\n\n", one)
        self.assertTrue(one.endswith("The first\n"))
        self.assertRegex(one, r"\.\n\n## \[0\.1\.0\] - ")

    def test_the_release_notes_are_the_release_s_commits_without_the_header(self):
        self.git("tag", "v0.1.0")
        self.commit("feat(two)!: another shape", "crates/two/src.rs")
        run = self.changelogs(TAG="v0.2.0", CHANGELOGS="crates/*")
        self.assertEqual(run.returncode, 0, run.stdout)
        notes = (self.root / "plan/notes.md").read_text()
        self.assertTrue(notes.startswith("## [0.2.0] - "), notes)
        self.assertIn("Another shape", notes)
        self.assertNotIn("The first", notes)
        self.assertNotIn("# Changelog", notes)
        two = (self.repo / "crates/two/CHANGELOG.md").read_text()
        self.assertLess(two.index("## [0.2.0]"), two.index("## [0.1.0]"))
        self.assertNotIn("## [0.2.0]", (self.repo / "crates/one/CHANGELOG.md").read_text())

    def test_the_first_release_says_one_line_in_place_of_the_history_before_it(self):
        self.git("tag", "v0.0.2")
        self.commit("feat(two)!: another shape", "crates/two/src.rs")
        told = {"CHANGELOGS": "crates/*", "FIRST_NOTES": "Initial release"}
        for tag in ("v0.1.0-rc.1", "v0.1.0"):
            with self.subTest(tag=tag):
                run = self.changelogs(TAG=tag, **told)
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                notes = (self.root / "plan/notes.md").read_text()
                self.assertRegex(notes, rf"\A## \[{tag[1:]}\] - \S+\n\n### Added\n\n- Initial release\n\Z")
                for crate in ("one", "two", "tool"):
                    text = (self.repo / f"crates/{crate}/CHANGELOG.md").read_text()
                    self.assertEqual(text.count("\n## "), 1)
                    self.assertTrue(text.endswith("### Added\n\n- Initial release\n"), text)
            self.git("tag", tag)
            self.git("add", "--all")
            self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", f"chore(release): {tag}")
        self.commit("fix(one): a slip", "crates/one/src.rs")
        self.assertEqual(self.changelogs(TAG="v0.1.1", **told).returncode, 0)
        one = (self.repo / "crates/one/CHANGELOG.md").read_text()
        self.assertRegex(one, r"(?s)## \[0\.1\.1\].*A slip.*## \[0\.1\.0\].*- Initial release\n\Z")
        self.assertNotIn("rc.1", one)
        self.assertNotIn("The first", one)
        self.assertIn("A slip", (self.root / "plan/notes.md").read_text())

    def test_the_whole_repository_s_is_written_at_its_top(self):
        run = self.changelogs(TAG="v0.1.0")
        self.assertEqual(run.returncode, 0, run.stdout)
        text = (self.repo / "CHANGELOG.md").read_text()
        for said in ["The first", "The second", "The third"]:
            self.assertIn(said, text)

    def test_a_directory_outside_the_project_or_none_at_all_is_refused(self):
        for lines, said in [("../elsewhere", "is not below the project"), ("nothing/*", "names no directory")]:
            with self.subTest(lines=lines):
                run = self.changelogs(TAG="v0.1.0", CHANGELOGS=lines)
                self.assertEqual(run.returncode, 1)
                self.assertIn(said, run.stdout)
        self.assertIn("is no tag of the train's", self.changelogs(TAG="0.1.0").stdout)

    def test_a_plan_with_no_directory_is_refused_and_nothing_is_written_in_the_checkout(self):
        run = self.train("changelogs", TAG="v0.1.0", PLAN="")
        self.assertEqual(run.returncode, 1)
        self.assertIn("PLAN names no directory", run.stdout)
        self.assertEqual(self.git("status", "--porcelain"), "")


class Collect(Train):
    def test_the_files_written_and_deleted_the_message_and_the_notes_are_kept(self):
        self.commit("feat(one): the first", "one/a.txt")
        self.commit("fix: gone soon", "gone.txt")
        gated = self.git("rev-parse", "HEAD")
        (self.repo / "one/CHANGELOG.md").write_text("changes\n")
        (self.repo / "one/a.txt").write_text("0.1.0\n")
        (self.repo / "gone.txt").unlink()
        plan = self.root / "plan"
        run = self.train("collect", PLAN=str(plan), TAG="v0.1.0", GATED=gated)
        self.assertEqual(run.returncode, 0, run.stdout)
        kept = json.loads((plan / "plan.json").read_text())
        self.assertEqual(kept, {"tag": "v0.1.0", "sha": gated, "written": ["one/CHANGELOG.md", "one/a.txt"],
                                "deleted": ["gone.txt"]})
        self.assertEqual((plan / "files/one/a.txt").read_text(), "0.1.0\n")
        message = (plan / "message").read_text()
        self.assertTrue(message.startswith("chore(release): v0.1.0\n\n"))
        self.assertTrue(message.endswith(f"\nTrain-Gated: {gated}\nTrain-Writes: one/CHANGELOG.md\n"
                                         "Train-Writes: one/a.txt\nTrain-Writes: gone.txt\n"))
        self.assertEqual(outputs(self.root), {"files": "3"})

    def test_a_release_that_would_change_github_s_directory_is_refused(self):
        gated = self.commit("feat: a start")
        (self.repo / ".github").mkdir()
        (self.repo / ".github/new.yml").write_text("on: push\n")
        run = self.train("collect", PLAN=str(self.root / "plan"), TAG="v0.1.0", GATED=gated)
        self.assertEqual(run.returncode, 1)
        self.assertIn("the release would change .github/new.yml, under .github/", run.stdout)

    def test_a_release_that_changes_nothing_is_refused(self):
        gated = self.commit("feat: a start")
        run = self.train("collect", PLAN=str(self.root / "plan"), TAG="v0.1.0", GATED=gated)
        self.assertEqual(run.returncode, 1)
        self.assertIn("the release changes no file", run.stdout)


class Usage(Train):
    def test_a_command_it_does_not_know_is_refused(self):
        run = self.train("depart")
        self.assertEqual(run.returncode, 2)
        self.assertIn("usage: kit-train.py <fill|pick|version|changelogs|collect|propose|tag>", run.stderr)


if __name__ == "__main__":
    unittest.main()
