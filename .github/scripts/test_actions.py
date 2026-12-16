"""The actions the workflows use, against the repository's Actions policy:
python3 -m unittest discover .github/scripts

GitHub refuses a whole workflow before any job starts when one of its steps
uses an action the policy does not allow, or one not pinned to a full commit,
and names neither the step nor the action. This finds it before a push."""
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
