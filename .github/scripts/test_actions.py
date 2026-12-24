"""The actions the workflows use, against the repository's Actions policy,
and the caches their steps save: python3 -m unittest discover .github/scripts

GitHub refuses a whole workflow before any job starts when one of its steps
uses an action the policy does not allow, or one not pinned to a full commit,
and names neither the step nor the action. This finds it before a push.

The caches of a repository share 10 GB, and what is over it is evicted,
main's with the rest. So a cache is saved from main alone: a run on a pull
request restores main's and saves none.

A run of main can write the caches every branch restores, whatever its
steps save, so the code it runs is its own commit's: a checkout takes the
run's commit or the kit's, and a job that takes any other keeps no cache."""
import fnmatch
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
USES = re.compile(r"^\s*(?:-\s+)?uses:\s*([^\s#]+)", re.M)
COMMIT = re.compile(r"[0-9a-f]{40}")

# The policy in Settings > Actions > General, which no file of the
# repository holds: GitHub's own actions, and these. An action joins the
# setting and this list in the same change.
ALLOWED = [
    "DavidAnson/markdownlint-cli2-action@*",
    "SonarSource/sonarqube-scan-action@*",
    "cloudflare/wrangler-action@*",
    "google/osv-scanner-action/osv-scanner-action@*",
    "lycheeverse/lychee-action@*",
    "ossf/scorecard-action@*",
    "ramsey/composer-install@*",
    "shivammathur/setup-php@*",
]
GITHUB_OWNED = ("actions/", "github/")


def refused(action: str) -> str | None:
    """Why the policy refuses `action`, or None where it allows it. A local
    action or a container is not the policy's to judge."""
    if action.startswith(("./", "docker://")):
        return None
    if "@" not in action or not COMMIT.fullmatch(action.rsplit("@", 1)[1]):
        return "is not pinned to a full commit"
    if action.startswith(GITHUB_OWNED) or any(fnmatch.fnmatchcase(action, p) for p in ALLOWED):
        return None
    return "is not among the actions the repository allows"


def used() -> list[tuple[str, str]]:
    """Each workflow or action of the repository's own, and an action one of
    its steps uses."""
    files = [*sorted((ROOT / ".github/workflows").glob("*.yml")),
             *sorted((ROOT / ".github/actions").glob("*/action.yml"))]
    return [(str(path.relative_to(ROOT)), action) for path in files for action in USES.findall(path.read_text())]


MAIN = "github.ref == 'refs/heads/main'"
# An action that saves a cache when its job ends unless it is told not to,
# and the line of its step that tells it.
SETUP = {"actions/setup-node": "package-manager-cache: false", "actions/setup-go": "cache: false"}


def indent(line: str) -> int:
    return len(line) - len(line.lstrip())


def steps(text: str) -> list[tuple[list[str], str]]:
    """Each step of `text` that uses an action: its own keys, the lines at
    the depth of its first after the `- ` that starts it, and all its
    lines, those of its inputs among them. A job that calls a workflow is
    no step."""
    lines = text.splitlines()
    found = []
    for index, line in enumerate(lines):
        if not USES.match(line):
            continue
        first = index
        if not line.lstrip().startswith("- "):
            while first > 0 and (not lines[first].strip() or indent(lines[first]) >= indent(line)):
                first -= 1
            if not lines[first].lstrip().startswith("- ") or indent(line) != indent(lines[first]) + 2:
                # A job's own `uses`, or a line of a script or of an input.
                continue
        depth = indent(lines[first]) + 2
        last = first + 1
        while last < len(lines) and (not lines[last].strip() or indent(lines[last]) >= depth):
            last += 1
        keys = [lines[first].lstrip().removeprefix("- ")]
        keys += [under.strip() for under in lines[first + 1:last] if under.strip() and indent(under) == depth]
        found.append((keys, "".join(f"{each}\n" for each in lines[first:last])))
    return found


def saved(keys: list[str], block: str) -> str | None:
    """Why the step of these keys and lines could save a cache from a run
    that is not main's, or None where it cannot."""
    action = next(key.split()[1].rsplit("@", 1)[0] for key in keys if key.startswith("uses: "))
    if action in ("actions/cache", "actions/cache/save"):
        conditions = [key.removeprefix("if: ") for key in keys if key.startswith("if: ")]
        if not conditions or MAIN not in conditions[0] or "||" in conditions[0]:
            return f"saves a cache and its `if` does not hold it to {MAIN}"
    elif action in SETUP:
        if not re.search(rf"(?m)^ +{SETUP[action]}$", block):
            return f"saves a cache when its job ends, without `{SETUP[action]}`"
    elif action == "actions/setup-python":
        if re.search(r"(?m)^ +cache:", block):
            return "saves a cache when its job ends, with `cache:`"
    elif action in ("ramsey/composer-install", "Swatinem/rust-cache"):
        return "saves a cache from every run; .github/actions holds the one that saves from main"
    return None


def unheld(text: str) -> list[str]:
    """Each action a step of `text` uses that could save a cache from a run
    that is not main's, with why."""
    return [f"{next(key.split()[1] for key in keys if key.startswith('uses: '))} {why}"
            for keys, block in steps(text) if (why := saved(keys, block))]


class Caches(unittest.TestCase):
    COMMIT = "a" * 40

    def held(self, *lines: str) -> list[str]:
        return unheld("jobs:\n  one:\n    steps:\n      - run: before\n" + "".join(f"{line}\n" for line in lines)
                      + "      - run: after\n")

    def test_a_step_is_its_own_keys_from_its_dash_to_the_next(self):
        text = ("steps:\n  - name: a\n    if: x\n    uses: actions/cache/save@1 # v1\n    with:\n\n      key: k\n"
                "      if: y\n  - run: |\n      uses: nothing\n  - uses: actions/checkout@2\n    with:\n"
                "      uses: other@3\n  - run: after\n")
        self.assertEqual(steps(text), [
            (["name: a", "if: x", "uses: actions/cache/save@1 # v1", "with:"],
             "  - name: a\n    if: x\n    uses: actions/cache/save@1 # v1\n    with:\n\n      key: k\n      if: y\n"),
            (["uses: actions/checkout@2", "with:"], "  - uses: actions/checkout@2\n    with:\n      uses: other@3\n")])
        self.assertEqual(steps("  - uses: actions/checkout@2"), [(["uses: actions/checkout@2"],
                                                                  "  - uses: actions/checkout@2\n")])
        self.assertEqual(steps("on: push\n"), [])

    def test_a_step_s_uses_is_found_below_a_list_among_its_inputs(self):
        text = "  - name: a\n    with:\n      paths:\n        - x\n\n    uses: actions/cache@1\n  - run: after\n"
        self.assertEqual([keys for keys, _ in steps(text)], [["name: a", "with:", "uses: actions/cache@1"]])
        self.assertEqual(len(unheld(text)), 1)

    def test_a_job_that_calls_a_workflow_is_no_step(self):
        text = ("jobs:\n  kit:\n    uses: ./.github/workflows/kit-ts.yml\n    with:\n      tiers: test\n"
                "  one:\n    steps:\n      - run: x\n  two:\n    needs: one\n    uses: actions/cache@1\n")
        self.assertEqual(steps(text), [])
        self.assertEqual(steps("    uses: actions/cache@1\n"), [])

    def test_a_restore_saves_nothing(self):
        self.assertEqual(self.held(f"      - uses: actions/cache/restore@{self.COMMIT} # v6", "        with:",
                                   "          key: k", f"      - uses: actions/checkout@{self.COMMIT}",
                                   "      - uses: ./.github/actions/rust-cache-save"), [])

    def test_a_save_held_to_main_is_allowed_in_a_workflow_and_in_an_action(self):
        for action in ["actions/cache", "actions/cache/save"]:
            for condition in [f"${{{{ always() && {MAIN} && github.event_name == 'push' }}}}",
                              f"inputs.tools != '' && {MAIN}", MAIN]:
                with self.subTest(action=action, condition=condition):
                    self.assertEqual(self.held(f"      - if: {condition}",
                                               f"        uses: {action}@{self.COMMIT} # v6"), [])
                    self.assertEqual(self.held("      - name: keep", f"        uses: {action}@{self.COMMIT}",
                                               f"        if: {condition}"), [])

    def test_a_save_a_pull_request_s_run_could_make_is_refused(self):
        for action in ["actions/cache", "actions/cache/save"]:
            for condition in [None, "inputs.install == 'true'", "github.ref != 'refs/heads/main'",
                              f"{MAIN} || github.event_name == 'pull_request'",
                              "github.event_name == 'push'"]:
                with self.subTest(action=action, condition=condition):
                    lines = [f"      - uses: {action}@{self.COMMIT}", "        with:", "          key: k"]
                    if condition:
                        lines.insert(1, f"        if: {condition}")
                    self.assertEqual(self.held(*lines), [f"{action}@{self.COMMIT} saves a cache and its `if` does "
                                                         f"not hold it to {MAIN}"])
        # The condition is the step's own, not a line under its inputs.
        self.assertEqual(len(self.held(f"      - uses: actions/cache@{self.COMMIT}", "        with:",
                                       f"          if: {MAIN}")), 1)

    def test_a_setup_action_is_told_to_save_no_cache(self):
        node = f"      - uses: actions/setup-node@{self.COMMIT} # v7"
        self.assertEqual(self.held(node, "        with:", '          node-version: "24"',
                                   "          package-manager-cache: false"), [])
        for lines in [["        with:", '          node-version: "24"'], [],
                      ["        with:", "          package-manager-cache: true"],
                      ["        with:", "          # package-manager-cache: false"]]:
            with self.subTest(lines=lines):
                self.assertEqual(self.held(node, *lines), [f"actions/setup-node@{self.COMMIT} saves a cache when its "
                                                           "job ends, without `package-manager-cache: false`"])
        go = f"      - uses: actions/setup-go@{self.COMMIT}"
        self.assertEqual(self.held(go, "        with:", "          cache: false"), [])
        self.assertIn("without `cache: false`", self.held(go)[0])
        self.assertIn("without `cache: false`", self.held(go, "        with:", "          cache: true")[0])
        python = f"      - uses: actions/setup-python@{self.COMMIT}"
        self.assertEqual(self.held(python, "        with:", '          python-version: "3.13"'), [])
        self.assertIn("with `cache:`", self.held(python, "        with:", "          cache: pip")[0])

    def test_an_action_that_saves_from_every_run_is_refused(self):
        for action in ["ramsey/composer-install", "Swatinem/rust-cache"]:
            with self.subTest(action=action):
                self.assertIn("saves a cache from every run", self.held(f"      - uses: {action}@{self.COMMIT}")[0])

    def test_every_step_of_a_file_is_read_and_each_that_could_save_is_named(self):
        found = self.held(f"      - uses: actions/setup-go@{self.COMMIT}", "        with:", "          cache: false",
                          f"      - uses: actions/cache@{self.COMMIT}",
                          f"      - uses: actions/setup-python@{self.COMMIT}", "        with:", "          cache: pip")
        self.assertEqual(len(found), 2, found)
        self.assertIn("actions/cache@", found[0])
        self.assertIn("actions/setup-python@", found[1])

    def test_a_pull_request_run_saves_no_cache(self):
        files = [*sorted((ROOT / ".github/workflows").glob("*.yml")),
                 *sorted((ROOT / ".github/actions").glob("*/action.yml"))]
        caching = [keys for path in files for keys, _ in steps(path.read_text())
                   if any(key.startswith("uses: actions/cache") for key in keys)]
        self.assertGreater(len(caching), 5)
        self.assertEqual([f"{path.relative_to(ROOT)}: {why}" for path in files for why in unheld(path.read_text())],
                         [])

    def test_the_caches_of_the_repository_s_own_actions_save_from_main_and_restore_elsewhere(self):
        for name, key in [("pnpm", "pnpm-"), ("php", "php-tools-")]:
            with self.subTest(action=name):
                text = (ROOT / f".github/actions/{name}/action.yml").read_text()
                own = [(keys, block) for keys, block in steps(text)
                       if any(key.startswith("uses: actions/cache") for key in keys)]
                self.assertEqual(len(own), 2, own)
                (saves, saving), (restores, restoring) = own
                self.assertTrue(saves[0].startswith("if: ") and saves[0].endswith(f" && {MAIN}"), saves)
                self.assertTrue(saves[1].startswith("uses: actions/cache@"), saves)
                self.assertEqual(restores[0], saves[0].removesuffix(MAIN) + "github.ref != 'refs/heads/main'")
                self.assertTrue(restores[1].startswith("uses: actions/cache/restore@"), restores)
                # Both read one cache: the same paths under the same key.
                given = saving.split("      with:\n")[1]
                self.assertIn(f"        key: {key}${{{{ hashFiles(", given)
                self.assertEqual(restoring.split("      with:\n")[1].removesuffix(f"        restore-keys: {key}\n"),
                                 given)
        # A store of another lockfile is a start pnpm adds to; tools of another are none (php's action says why).
        pnpm, php = [(ROOT / f".github/actions/{name}/action.yml").read_text() for name in ["pnpm", "php"]]
        self.assertIn("        restore-keys: pnpm-\n", pnpm)
        self.assertNotIn("restore-keys", php)


# What a checkout takes: with no `ref`, or with this one, the commit its run
# is of.
OWN = "${{ github.sha }}"
# The kit's actions and scripts, at the commit the workflow that runs them
# was called at, which is as much the run's own as the workflow is
# (test_kit.py's Where).
KIT = "${{ needs.kit.outputs.revision }}"
# Every other commit a checkout takes, and why it holds what the run may
# run. A job that takes one keeps no cache.
ELSEWHERE = {
    "main": "red.yml reads its one script from main, for a run of any branch",
    "${{ github.event.pull_request.head.sha || github.sha }}":
        "a pull request's own head, in a run of that pull request, which writes no cache of main's",
    "${{ inputs.tag || github.event.release.tag_name || github.sha }}":
        "the tag a release's run is of, which release.yml's `ref` job holds a run started by hand to",
    "${{ inputs.tag }}": "the same tag, in a job that runs only with one",
}
# A step that restores or saves a cache.
KEEPS = re.compile(r"actions/cache(/|$)|Swatinem/rust-cache$"
                   r"|^\./(\.lunarlight-kit/)?\.github/actions/(rust-cache|rust-cache-save|pnpm|php|kit-setup)$")
# The words CodeQL takes for a pull request's head in the name of an output
# a checkout's `ref` reads (actions/cache-poisoning/poisonable-step), whatever
# the output holds.
HEAD = re.compile(r"head|sha|commit|branch|ref")


def action(keys: list[str]) -> str:
    """The action a step of these keys uses, without what it is pinned to."""
    return next(key.split()[1].rsplit("@", 1)[0] for key in keys if key.startswith("uses: "))


def jobs(text: str) -> list[tuple[str, str]]:
    """Each job of a workflow, by name; an action's steps are one, unnamed."""
    if "\njobs:\n" not in text:
        return [("its steps", text)]
    return re.findall(r"^  ([\w-]+):\n((?:    .*\n|\n)*)", text[text.index("\njobs:\n"):], re.M)


def keeps(job: str) -> bool:
    """Whether a step of `job` restores or saves a cache. A step taken from
    another job by its anchor is not read here, and so may. The php action
    keeps the Composer tools it is told to install, and none when told none."""
    if re.search(r"(?m)^ +- \*", job):
        return True
    return any(KEEPS.search(action(keys))
               and not (action(keys).endswith("/php") and re.search(r'(?m)^ +tools: ""$', block))
               for keys, block in steps(job))


def astray(text: str) -> list[str]:
    """Each job of `text` that checks out a commit that is neither its
    run's, the kit's nor one ELSEWHERE names, and each that checks out one
    of those and keeps a cache, with why."""
    found = []
    for name, job in jobs(text):
        refs = [ref[1].strip() for keys, block in steps(job) if action(keys) == "actions/checkout"
                and (ref := re.search(r"(?m)^ +ref: (.+)$", block)) and ref[1].strip() not in (OWN, KIT)]
        found += [f"{name} checks out {ref}, which is neither its run's commit nor the kit's"
                  for ref in refs if ref not in ELSEWHERE]
        if refs and keeps(job):
            found.append(f"{name} checks out {refs[0]} and keeps a cache")
    return found


class Checkouts(unittest.TestCase):
    COMMIT = "a" * 40

    def found(self, ref: str | None, *lines: str) -> list[str]:
        given = [] if ref is None else ["        with:", f"          ref: {ref}"]
        return astray("on: push\n\njobs:\n  one:\n    steps:\n" + "".join(f"{line}\n" for line in [
            f"      - uses: actions/checkout@{self.COMMIT}", *given, *lines, "      - run: after"])
            + f"\n  other:\n    steps:\n      - uses: actions/cache/restore@{self.COMMIT}\n")

    def test_the_run_s_own_commit_and_the_kit_s_are_taken_with_a_cache(self):
        for ref in [None, OWN, KIT]:
            with self.subTest(ref=ref):
                self.assertEqual(self.found(ref, "      - uses: ./.github/actions/rust-cache-save"), [])

    def test_a_commit_no_rule_names_is_refused(self):
        for ref in ["${{ needs.kit.outputs.commit }}", "${{ inputs.ref }}", "next", "${{ inputs.ref || github.sha }}"]:
            with self.subTest(ref=ref):
                self.assertEqual(self.found(ref), [f"one checks out {ref}, which is neither its run's commit "
                                                   "nor the kit's"])

    def test_another_commit_is_taken_where_no_cache_is_kept(self):
        for ref in ELSEWHERE:
            with self.subTest(ref=ref):
                # Another job of the workflow keeps one, which is its own.
                self.assertEqual(self.found(ref, "      - run: cargo build"), [])

    def test_a_job_that_takes_another_commit_and_keeps_a_cache_is_refused(self):
        for step in [f"actions/cache@{self.COMMIT}", f"actions/cache/restore@{self.COMMIT}",
                     f"actions/cache/save@{self.COMMIT}", f"Swatinem/rust-cache@{self.COMMIT}",
                     "./.github/actions/rust-cache", "./.github/actions/rust-cache-save", "./.github/actions/pnpm",
                     "./.github/actions/php", "./.lunarlight-kit/.github/actions/rust-cache",
                     "./.lunarlight-kit/.github/actions/kit-setup"]:
            with self.subTest(step=step):
                self.assertEqual(self.found("main", f"      - uses: {step}"), ["one checks out main and keeps a cache"])
        self.assertEqual(self.found("main", f"      - uses: actions/cache-fork@{self.COMMIT}"), [])

    def test_a_step_taken_by_its_anchor_may_keep_a_cache(self):
        self.assertEqual(self.found("main", "      - *save"), ["one checks out main and keeps a cache"])

    def test_the_php_action_keeps_no_cache_when_it_installs_no_tools(self):
        step = ["      - uses: ./.github/actions/php", "        with:"]
        self.assertEqual(self.found("main", *step, '          tools: ""'), [])
        self.assertEqual(self.found("main", *step, "          tools: tools"), ["one checks out main and keeps a cache"])
        self.assertEqual(self.found("main", "      - uses: ./.github/actions/pnpm", "        with:",
                                    '          tools: ""'), ["one checks out main and keeps a cache"])

    def test_an_action_s_steps_are_read_as_one_job(self):
        self.assertEqual(astray("runs:\n  using: composite\n  steps:\n"
                                f"    - uses: actions/checkout@{self.COMMIT}\n      with:\n        ref: next\n"),
                         ["its steps checks out next, which is neither its run's commit nor the kit's"])

    def test_the_kit_s_commit_is_named_by_no_word_taken_for_a_pull_request_s_head(self):
        self.assertIsNone(HEAD.search(KIT.split(".")[-1]))
        self.assertIsNotNone(HEAD.search("${{ needs.kit.outputs.commit }}".split(".")[-1]))

    def test_every_checkout_takes_its_run_s_commit_the_kit_s_or_one_a_rule_names(self):
        files = [*sorted((ROOT / ".github/workflows").glob("*.yml")),
                 *sorted((ROOT / ".github/actions").glob("*/action.yml"))]
        texts = {str(path.relative_to(ROOT)): path.read_text() for path in files}
        self.assertEqual([f"{name}: {why}" for name, text in texts.items() for why in astray(text)], [])
        refs = [ref for text in texts.values() for ref in re.findall(r"(?m)^ +ref: (.+)$", text)]
        self.assertGreater(refs.count(OWN), 20)
        self.assertGreater(refs.count(KIT), 8)
        # A rule is of a checkout that is there.
        self.assertEqual(sorted(set(refs) - {OWN, KIT}), sorted(ELSEWHERE))


class Policy(unittest.TestCase):
    COMMIT = "a" * 40

    def test_an_allowed_action_pinned_to_a_commit_passes(self):
        self.assertIsNone(refused(f"lycheeverse/lychee-action@{self.COMMIT}"))
        self.assertIsNone(refused(f"actions/checkout@{self.COMMIT}"))
        self.assertIsNone(refused(f"github/codeql-action/init@{self.COMMIT}"))

    def test_an_action_outside_the_policy_is_refused(self):
        self.assertIsNotNone(refused(f"pnpm/action-setup@{self.COMMIT}"))
        self.assertIsNotNone(refused(f"lycheeverse/lychee-action-fork@{self.COMMIT}"))

    def test_an_action_pinned_to_a_tag_or_a_short_commit_is_refused(self):
        self.assertIsNotNone(refused("actions/checkout@v7"))
        self.assertIsNotNone(refused("lycheeverse/lychee-action@276087d"))
        self.assertIsNotNone(refused("lycheeverse/lychee-action"))

    def test_a_local_action_is_not_the_policy_s_to_judge(self):
        self.assertIsNone(refused("./.github/actions/setup"))

    def test_every_action_the_workflows_use_is_allowed(self):
        found = used()
        self.assertTrue(found)
        self.assertEqual([f"{name}: {action} {why}" for name, action in found
                          if (why := refused(action))], [])


if __name__ == "__main__":
    unittest.main()
