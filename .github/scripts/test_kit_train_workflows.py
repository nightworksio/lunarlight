"""kit-train.yml, its jobs and their permissions, and the workflows that
call it, train.yml and kit.yml's dry runs, read as text:
python3 -m unittest discover .github/scripts"""
import json
import re
import unittest

import night_finds
from kit_train_case import job, ROOT, workflow


class Workflows(unittest.TestCase):
    def test_the_train_finds_the_kit_as_every_kit_workflow_does(self):
        from test_kit import kit_job
        self.assertEqual(kit_job("kit-train.yml"), kit_job("kit-rust.yml"))
        self.assertIn("          WORKFLOW: kit-train.yml\n", workflow("kit-train.yml"))

    def test_each_job_holds_only_the_permissions_it_uses(self):
        text = workflow("kit-train.yml")
        wanted = {"kit": {"actions": "read"}, "plan": {"contents": "read", "actions": "read", "issues": "read"},
                  "fill": {"contents": "read", "actions": "write"},
                  "propose": {"contents": "write", "pull-requests": "write"},
                  "tag": {"contents": "write", "actions": "write", "pull-requests": "read", "issues": "read"}}
        for name, permissions in wanted.items():
            with self.subTest(job=name):
                block = re.search(r"(?m)^    permissions:\n((?:      .*\n)+)", job(text, name)).group(1)
                self.assertEqual(dict(re.findall(r"^      ([a-z-]+): (\w+)$", block, re.M)), permissions)

    def test_the_tag_job_holds_the_gated_commit_to_the_gate_the_plan_held_it_to(self):
        text = workflow("kit-train.yml")
        for name in ["SWEEPS: ${{ inputs.sweeps }}", "PUSH_RUNS: ${{ inputs.push-runs }}"]:
            for held in ["plan", "fill", "tag"]:
                with self.subTest(env=name, job=held):
                    self.assertIn(f"          {name}\n", job(text, held))
        self.assertIn("          APP_SLUG: ${{ steps.app.outputs.app-slug }}\n", job(text, "tag"))

    def test_the_app_s_token_tags_and_the_run_s_starts_the_release(self):
        text = job(workflow("kit-train.yml"), "tag")
        self.assertIn("          permission-contents: write\n", text)
        self.assertEqual(text.count("steps.app.outputs.token"), 1)
        self.assertIn("          GH_TOKEN: ${{ github.token }}\n          TAG_TOKEN: ${{ steps.app.outputs.token }}\n", text)
        # A release the App makes starts what waits for one, so Lunarlight's
        # waits for the train's dispatch alone, or it would run twice.
        self.assertNotRegex(workflow("release.yml"), r"(?m)^  release:")

    def test_lunarlight_s_first_release_lists_no_history(self):
        self.assertIn("      first-notes: Initial release\n", workflow("train.yml"))
        self.assertIn("          FIRST_NOTES: ${{ inputs.first-notes }}\n", job(workflow("kit-train.yml"), "plan"))

    def test_an_issue_that_holds_the_train_is_asked_for_before_a_commit_is_taken_and_before_one_is_tagged(self):
        text = workflow("kit-train.yml")
        for name in ["plan", "tag"]:
            with self.subTest(job=name):
                self.assertIn("          HOLD_LABEL: ${{ inputs.hold-label }}\n", job(text, name))
        # The label a night's find is given (night_finds.py).
        self.assertIn(f"      hold-label: {night_finds.LABEL}\n", workflow("train.yml"))

    def test_only_the_plan_runs_the_project_s_commands(self):
        text = workflow("kit-train.yml")
        for name in ["fill", "propose", "tag"]:
            with self.subTest(job=name):
                self.assertNotIn("inputs.before", job(text, name))
                self.assertNotIn("inputs.set-version", job(text, name))
                self.assertNotIn("ref: ${{ github.sha }}", job(text, name))

    def test_every_input_the_guide_names_is_the_workflow_s_with_its_default(self):
        text = workflow("kit-train.yml")
        inputs = dict(re.findall(r"(?m)^      ([a-z-]+):\n        description: .*\n        type: \w+\n"
                                 r"        default: (.*)$", text))
        guide = (ROOT / ".docs/guides/release-train.md").read_text()
        rows = re.findall(r"(?m)^\| `([a-z-]+)` \| (.*?) \|", guide)
        self.assertTrue(rows)
        for name, default in rows:
            with self.subTest(input=name):
                self.assertIn(name, inputs)
                self.assertEqual("" if default == "none" else default.strip("`"), inputs[name].strip('"'))
        self.assertEqual({name for name, _ in rows}, set(inputs))

    def test_lunarlight_s_train_grants_what_the_jobs_ask_and_runs_for_a_release_pull_request_alone(self):
        text = workflow("train.yml")
        self.assertIn("uses: ./.github/workflows/kit-train.yml", text)
        block = re.search(r"(?m)^    permissions:\n((?:      .*\n)+)", text).group(1)
        self.assertEqual(dict(re.findall(r"^      ([a-z-]+): (\w+)$", block, re.M)),
                         {"contents": "write", "pull-requests": "write", "actions": "write", "issues": "read"})
        self.assertRegex(text, r"(?m)^    types: \[closed\]$")

    def test_lunarlight_s_train_fills_only_when_someone_starts_it(self):
        # The owner's choice: sweeps are started for a train asked for,
        # never on a schedule of the train's.
        text = workflow("train.yml")
        self.assertNotRegex(text, r"(?m)^  schedule:")
        self.assertIn("      dry-run: ${{ inputs.dry-run || false }}\n", text)
        self.assertNotIn("      fill:", text)

    def test_the_plan_waits_for_fill_and_hears_what_it_waits_for(self):
        text = workflow("kit-train.yml")
        plan = job(text, "plan")
        self.assertIn("    needs: [kit, fill]\n", plan)
        self.assertIn("(needs.fill.result == 'success' || needs.fill.result == 'skipped')", plan)
        for name in ["FILL_SHA: ${{ needs.fill.outputs.sha }}", "FILLED: ${{ needs.fill.outputs.started }}",
                     "WAITING: ${{ needs.fill.outputs.waiting }}"]:
            self.assertIn(f"          {name}\n", plan)
        self.assertIn("      - id: version\n        if: steps.pick.outputs.sha != ''\n", plan)

    def test_no_run_can_cancel_the_run_that_tags_a_release(self):
        # A run waiting in a group is cancelled by the next to join it, so
        # only runs started by hand share one.
        text = workflow("train.yml")
        group = re.search(r"(?m)^concurrency:\n  group: (.*)\n  cancel-in-progress: false$", text).group(1)
        self.assertEqual(group, "${{ github.event_name == 'workflow_dispatch' && github.workflow || "
                                "format('{0}-{1}', github.workflow, github.run_id) }}")
        for name in ["kit-train.yml", "train.yml"]:
            with self.subTest(workflow=name):
                self.assertEqual(workflow(name).count("concurrency:"), 0 if name == "kit-train.yml" else 1)

    def test_the_release_workflow_takes_the_inputs_the_train_hands_it(self):
        text = workflow("release.yml")
        dispatch = re.search(r"(?ms)^  workflow_dispatch:\n    inputs:\n(.*?)(?=^  \S|^\S)", text).group(1)
        self.assertEqual(re.findall(r"(?m)^      ([a-z-]+):$", dispatch), ["tag", "registries", "credentials"])

    def test_a_release_run_for_a_tag_runs_that_tag_s_workflow_before_it_builds(self):
        text = workflow("release.yml")
        guard = job(text, "ref")
        self.assertIn("      - if: inputs.tag != '' && github.ref != format('refs/tags/{0}', inputs.tag)\n", guard)
        self.assertIn("          exit 1\n", guard)
        names = re.findall(r"(?m)^  ([a-z-]+):\n    (?:if|runs-on|name|needs):", text)
        for name in names:
            if name == "ref":
                continue
            with self.subTest(job=name):
                needs = re.search(r"(?m)^    needs: (.*)$", job(text, name))
                self.assertIsNotNone(needs, f"{name} builds before the ref is checked")
                first = needs.group(1).strip("[]").split(", ")
                self.assertTrue("ref" in first or all("needs: ref\n" in job(text, need) for need in first),
                                f"{name} builds before the ref is checked")

    def test_kit_yml_holds_the_train_to_each_history_train_sh_makes(self):
        text = workflow("kit.yml")
        usage = re.search(r"usage: train\.sh <([a-z|]+)>", (ROOT / "examples/ci/train.sh").read_text()).group(1)
        cases = usage.split("|")
        calls = re.findall(r"(?m)^  (train-[a-z]+):\n(?:    .*\n)*?    uses: \./\.github/workflows/kit-train\.yml", text)
        self.assertEqual(calls, [f"train-{case}" for case in cases])
        for case in cases:
            with self.subTest(case=case):
                called = job(text, f"train-{case}")
                self.assertIn(f"        ../prepare.sh\n        ../train.sh {case}\n", called)
                self.assertIn("      dry-run: true\n", called)
                self.assertIn("      push-runs: none\n      sweeps: none\n      fill: false\n", called)
        outcomes = job(text, "train-outcomes")
        self.assertIn(f"    needs: [{', '.join(['landed', *calls])}]\n", outcomes)
        expected = re.search(r"EXPECTED: \|\n((?:            .*\n)+)", outcomes).group(1).split("\n")
        self.assertEqual([line.split()[0] for line in expected if line.strip()], calls)

    def test_every_step_that_keeps_the_plan_keeps_it_in_one_directory_outside_the_checkout(self):
        plan = job(workflow("kit-train.yml"), "plan")
        steps = re.findall(r"(?ms)^      - (.*?)(?=^      - |\Z)", plan)
        for command in ["changelogs", "collect"]:
            with self.subTest(command=command):
                step = next(step for step in steps if f'kit-train.py" {command}\n' in step)
                self.assertIn("          PLAN: ${{ runner.temp }}/train-plan\n", step)

    def test_git_cliff_is_pinned(self):
        tools = json.loads((ROOT / ".github/tools.json").read_text())["tools"]
        self.assertIn("git-cliff", tools)
        self.assertIn("tools: git-cliff ${{ inputs.tools }}", workflow("kit-train.yml"))


if __name__ == "__main__":
    unittest.main()
