"""The link check's patience, which is for a slow host and never for a wrong
link: python3 -m unittest discover .github/scripts

A host that leaves a runner without an answer says nothing about the change
that is checked, so lychee.toml names the slow hosts, the first pass leaves
them out, and a second pass checks them alone with `--accept-timeouts`. This
holds the two passes of links.sh to that: a timeout passes only on a host
that is named, and a 404 or a 410 fails everywhere.

And links.sh's reading of a change, over a history made for the test and a
stand-in for lychee: a dead link fails the change that adds it and the run
that is held against no change, which is the nightly one, and no other."""
import os
import pathlib
import re
import shlex
import subprocess
import sys
import tempfile
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
# A link that is wrong answers one of these.
WRONG = (404, 410)
SCRIPT = ROOT / ".github/scripts/links.sh"
RUN = re.compile(r"^\s*lychee\s+(--no-progress\s.*?)(?: \|\| failed=1)?$", re.M)


def passes(text: str) -> list[list[str]]:
    """The arguments of each run of lychee over links to hosts a script
    holds, in their order."""
    return [arguments for run in RUN.findall(text) if "--offline" not in (arguments := shlex.split(run))]


def valued(arguments: list[str], flag: str) -> list[str]:
    """Each value `flag` is given, as `--flag value` or `--flag=value`."""
    after = [value for name, value in zip(arguments, arguments[1:]) if name == flag]
    return after + [argument.split("=", 1)[1] for argument in arguments if argument.startswith(flag + "=")]


def accepted(selector: str) -> set[int]:
    """The status codes one selector of lychee's `accept` holds: `200`,
    `500..=599` or `500..600`."""
    first, _, last = selector.partition("..")
    if not last:
        return {int(first)}
    return set(range(int(first), int(last.lstrip("=")) + (1 if last.startswith("=") else 0)))


def timeouts(arguments: list[str]) -> bool:
    """Whether a run accepts a timeout."""
    return any(argument in ("--accept-timeouts", "--accept-timeouts=true") for argument in arguments)


def faults(config: dict, runs: list[list[str]]) -> list[str]:
    """What lets a wrong link pass, or a timeout on a host that is not
    named as slow: a sentence each, none where the check holds."""
    found = []
    if config.get("accept_timeouts"):
        found.append("lychee.toml accepts a timeout of every host")
    passed = set().union(*(accepted(selector) for selector in config.get("accept", [])))
    found += [f"lychee.toml accepts {status}, which a wrong link answers" for status in WRONG if status in passed]
    if len(runs) != 2:
        return [*found, f"{len(runs)} runs of lychee, where one checks every link and one the slow hosts"]
    whole, slow = runs
    for arguments in runs:
        if valued(arguments, "--config") != ["lychee.toml"]:
            found.append("a run does not read lychee.toml")
        if valued(arguments, "--accept") or valued(arguments, "-a"):
            found.append("a run accepts status codes of its own")
    if timeouts(whole) or valued(whole, "--include") or valued(whole, "--exclude"):
        found.append("the run over every link accepts a timeout, or checks a part of its own")
    if not timeouts(slow):
        found.append("the run over the slow hosts accepts no timeout")
    # Lychee checks a link that no `--include` and no `--exclude` matches,
    # so only an `--exclude` of everything keeps the run to its hosts.
    if valued(slow, "--exclude") != ["."]:
        found.append("the run over the slow hosts checks other links too")
    hosts = valued(slow, "--include")
    if not hosts:
        found.append("the run over the slow hosts names none")
    found += [f"{host} is checked as slow and is not left out in lychee.toml"
              for host in hosts if host not in config.get("exclude", [])]
    return found


def config() -> dict:
    return tomllib.loads((ROOT / "lychee.toml").read_text())


HELD = {"accept": ["200", "206", "429", "500..=599"],
        "exclude": ["^https://slow\\.example/", "^https://shut\\.example/"]}
WHOLE = ["--no-progress", "--config", "lychee.toml", "."]
SLOW = ["--no-progress", "--config", "lychee.toml", "--accept-timeouts", "--exclude", ".",
        "--include", "^https://slow\\.example/", "."]


class Patience(unittest.TestCase):
    def test_the_script_holds(self):
        self.assertEqual(faults(config(), passes(SCRIPT.read_text())), [])

    def test_the_links_the_script_lists_are_those_its_passes_ask(self):
        """A host that a pass asks and the listing leaves out would never count as added."""
        listed = [shlex.split(line) for line in re.findall(r"(?m)^ *lychee --quiet --dump (.*?) >>? ", SCRIPT.read_text())]
        asked = [[argument for argument in run if argument not in ("--no-progress", "--accept-timeouts")]
                 for run in passes(SCRIPT.read_text())]
        self.assertEqual(listed, asked)

    def test_every_run_is_read(self):
        text = ("links:\n    lychee --no-progress --config lychee.toml . || failed=1\n"
                "    lychee --no-progress --config lychee.toml --offline . || failed=1\n"
                "    lychee --no-progress --config lychee.toml --exclude '.' --include '^https://a\\.b/' .\n"
                "    typos\n")
        self.assertEqual(passes(text), [WHOLE, ["--no-progress", "--config", "lychee.toml", "--exclude", ".",
                                                "--include", "^https://a\\.b/", "."]])
        self.assertEqual(passes("links:\n    typos\n"), [])

    def test_a_flag_s_values_are_read_in_both_forms(self):
        self.assertEqual(valued(["--include", "a", "--include=b", "--exclude", "c", "."], "--include"), ["a", "b"])
        self.assertEqual(valued(["--include"], "--include"), [])
        self.assertEqual(valued(["--included=b"], "--include"), [])

    def test_a_selector_holds_its_codes(self):
        self.assertEqual(accepted("404"), {404})
        self.assertEqual(accepted("403..=404"), {403, 404})
        self.assertEqual(accepted("403..404"), {403})

    def test_two_runs_as_they_are_meant_hold(self):
        self.assertEqual(faults(HELD, [WHOLE, SLOW]), [])
        self.assertEqual(faults(HELD, [WHOLE, [*SLOW[:3], "--accept-timeouts=true", *SLOW[4:]]]), [])

    def test_a_timeout_of_every_host_is_refused(self):
        every = "lychee.toml accepts a timeout of every host"
        self.assertEqual(faults({**HELD, "accept_timeouts": True}, [WHOLE, SLOW]), [every])
        self.assertEqual(faults({**HELD, "accept_timeouts": False}, [WHOLE, SLOW]), [])
        part = "the run over every link accepts a timeout, or checks a part of its own"
        self.assertEqual(faults(HELD, [[*WHOLE[:3], "--accept-timeouts", "."], SLOW]), [part])
        self.assertEqual(faults(HELD, [[*WHOLE[:3], "--include", "x", "."], SLOW]), [part])
        self.assertEqual(faults(HELD, [[*WHOLE[:3], "--exclude", "x", "."], SLOW]), [part])

    def test_a_wrong_link_s_answer_is_never_accepted(self):
        for selector, status in (("404", 404), ("410", 410), ("400..=404", 404), ("410..411", 410)):
            with self.subTest(selector=selector):
                self.assertEqual(faults({**HELD, "accept": ["200", selector]}, [WHOLE, SLOW]),
                                 [f"lychee.toml accepts {status}, which a wrong link answers"])
        self.assertEqual(faults({**HELD, "accept": ["400..404", "405..=409", "411"]}, [WHOLE, SLOW]), [])
        own = "a run accepts status codes of its own"
        self.assertEqual(faults(HELD, [WHOLE, [*SLOW[:-1], "--accept", "404", "."]]), [own])
        self.assertEqual(faults(HELD, [WHOLE, [*SLOW[:-1], "-a", "404", "."]]), [own])
        self.assertEqual(faults(HELD, [WHOLE, [*SLOW[:-1], "--accept=404", "."]]), [own])

    def test_the_slow_run_is_kept_to_the_hosts_that_are_named(self):
        self.assertEqual(faults(HELD, [WHOLE, [argument for argument in SLOW if argument != "--accept-timeouts"]]),
                         ["the run over the slow hosts accepts no timeout"])
        others = "the run over the slow hosts checks other links too"
        self.assertEqual(faults(HELD, [WHOLE, [*SLOW[:4], *SLOW[6:]]]), [others])
        self.assertEqual(faults(HELD, [WHOLE, [*SLOW[:5], "^https://", *SLOW[6:]]]), [others])
        self.assertEqual(faults(HELD, [WHOLE, SLOW[:6] + ["."]]), ["the run over the slow hosts names none"])
        unnamed = [*SLOW[:7], "^https://other\\.example/", "."]
        self.assertEqual(faults(HELD, [WHOLE, unnamed]),
                         ["^https://other\\.example/ is checked as slow and is not left out in lychee.toml"])
        self.assertEqual(faults({"accept": ["200"]}, [WHOLE, SLOW]),
                         ["^https://slow\\.example/ is checked as slow and is not left out in lychee.toml"])

    def test_each_run_reads_the_one_config(self):
        unread = "a run does not read lychee.toml"
        self.assertEqual(faults(HELD, [["--no-progress", "."], SLOW]), [unread])
        self.assertEqual(faults(HELD, [WHOLE, ["--no-progress", "--config", "other.toml", *SLOW[3:]]]), [unread])

    def test_one_run_or_three_is_refused(self):
        self.assertEqual(faults(HELD, [WHOLE]),
                         ["1 runs of lychee, where one checks every link and one the slow hosts"])
        self.assertEqual(faults(HELD, [WHOLE, SLOW, SLOW]),
                         ["3 runs of lychee, where one checks every link and one the slow hosts"])
        self.assertEqual(faults({**HELD, "accept_timeouts": True}, []),
                         ["lychee.toml accepts a timeout of every host",
                          "0 runs of lychee, where one checks every link and one the slow hosts"])


# What links.sh asks of lychee, over the files below the directory it is run
# in: `DEAD` answer 404, `MUTE` never answer, and each host asked is written
# to ASKED. BLIND leaves an HTML file unread.
FAKE = r"""#!%s
import html, os, pathlib, re, sys, tomllib
given = sys.argv[1:]
def valued(flag):
    return [value for name, value in zip(given, given[1:]) if name == flag]
root = pathlib.Path(given[-1])
excluded = tomllib.loads(pathlib.Path(valued("--config")[0]).read_text()).get("exclude", []) + valued("--exclude")
wrong = []
for path in [root] if root.is_file() else sorted(root.rglob("*")):
    if path.suffix not in (".md", ".html") or (path.suffix == ".html" and "BLIND" in os.environ):
        continue
    text = html.unescape(path.read_text()) if path.suffix == ".html" else path.read_text()
    for link in re.findall(r'(?:\]\(|href=")([^)"]+)', text):
        if not link.startswith("http"):
            if "--dump" in given:
                print("file://" + link)
            elif not (path.parent / link).exists():
                wrong.append("[ERROR] file://" + link)
            continue
        if not any(re.search(each, link) for each in valued("--include")) and any(re.search(each, link) for each in excluded):
            continue
        if "--dump" in given:
            print(link)
        elif "--offline" not in given:
            with open(os.environ["ASKED"], "a") as asked:
                asked.write(link + "\n")
            if link in os.environ.get("DEAD", "").split():
                wrong.append("[404] " + link)
            if link in os.environ.get("MUTE", "").split() and "--accept-timeouts" not in given:
                wrong.append("[TIMEOUT] " + link)
print("\n".join(wrong))
sys.exit(2 if wrong else 0)
""" % sys.executable
OLD, NEW = "https://old.example/a", "https://new.example/b?x=1&y=2"
SLOW_HOST = "https://firstdonoharm.dev/"


class Change(unittest.TestCase):
    def setUp(self):
        self.root = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.bin = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory()))
        (self.bin / "lychee").write_text(FAKE)
        (self.bin / "lychee").chmod(0o755)
        self.git("init", "-q", "-b", "main")
        self.write("lychee.toml", 'exclude = ["^https://firstdonoharm\\\\.dev/", "^https://shut\\\\.example/"]\n')
        self.base = self.write("a.md", f"[old]({OLD}) [b](b.md)\n", "b.md", "b\n")

    def git(self, *arguments: str) -> str:
        isolated = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        return subprocess.run(["git", *arguments], cwd=self.root, capture_output=True, text=True,
                              check=True, env=isolated).stdout.strip()

    def write(self, *files: str) -> str:
        for name, text in zip(files[::2], files[1::2]):
            (self.root / name).write_text(text)
        self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "c")
        return self.git("rev-parse", "HEAD")

    def links(self, *arguments: str, **env: str) -> tuple[int, list[str], str]:
        """How links.sh ended, the hosts it asked, and what it said."""
        asked = self.bin / "asked"
        asked.write_text("")
        run = subprocess.run(["bash", str(SCRIPT), *arguments], capture_output=True, text=True, check=False,
                             env={**os.environ, "PATH": f"{self.bin}:{os.environ['PATH']}", "ASKED": str(asked),
                                  "LINKS_ROOT": str(self.root), **env})
        return run.returncode, asked.read_text().split(), run.stdout + run.stderr

    def test_a_dead_link_fails_the_change_that_adds_it(self):
        self.write("c.md", f"[new]({NEW})\n")
        status, asked, said = self.links("--since", self.base, DEAD=NEW)
        self.assertEqual((status, asked), (1, [NEW]))
        self.assertIn(f"::error::links: [404] {NEW}\n", said)
        self.assertEqual(self.links("--since", self.base)[:2], (0, [NEW]))

    def test_a_link_that_dies_fails_no_change_beside_it_and_fails_the_run_held_against_none(self):
        self.write("c.md", f"[new]({NEW}) [old]({OLD})\n")
        self.assertEqual(self.links("--since", self.base, DEAD=OLD)[:2], (0, [NEW]))
        for arguments in ([], ["--since", ""]):
            with self.subTest(arguments=arguments):
                status, asked, said = self.links(*arguments, DEAD=OLD)
                self.assertEqual((status, set(asked)), (1, {OLD, NEW}))
                self.assertIn(f"::error::links: [404] {OLD}\n", said)

    def test_a_link_that_moves_to_another_file_is_not_added(self):
        self.write("a.md", "[b](b.md)\n", "c.md", f"[old]({OLD})\n")
        self.assertEqual(self.links("--since", self.base, DEAD=OLD)[:2], (0, []))

    def test_a_link_to_a_file_the_change_removes_fails_wherever_it_is(self):
        (self.root / "b.md").unlink()
        self.write("c.md", "c\n")
        status, _, said = self.links("--since", self.base)
        self.assertEqual(status, 1)
        self.assertIn("::error::links: [ERROR] file://b.md\n", said)
        # A dead link it adds as well is named in the same run.
        self.write("c.md", f"[new]({NEW})\n")
        self.assertIn(f"[404] {NEW}", self.links("--since", self.base, DEAD=NEW)[2])

    def test_a_slow_host_s_added_link_may_time_out_and_may_not_be_wrong(self):
        self.write("c.md", f"[slow]({SLOW_HOST}) [new]({NEW})\n")
        self.assertEqual(self.links("--since", self.base, MUTE=SLOW_HOST)[:2], (0, [NEW, SLOW_HOST]))
        self.assertEqual(self.links("--since", self.base, DEAD=SLOW_HOST)[0], 1)
        self.assertEqual(self.links("--since", self.base, MUTE=NEW)[0], 1)
        # The second pass runs where the first one failed.
        self.assertEqual(self.links("--since", self.base, DEAD=NEW)[1], [NEW, SLOW_HOST])

    def test_a_link_no_longer_left_out_counts_as_added(self):
        shut = "https://shut.example/x"
        base = self.write("c.md", f"[shut]({shut})\n")
        self.write("lychee.toml", "exclude = []\n")
        self.assertEqual(self.links("--since", base, DEAD=shut)[:2], (1, [shut]))

    def test_a_file_kept_from_an_export_is_of_the_base_all_the_same(self):
        base = self.write(".gitattributes", "*.md export-ignore\nlychee.toml export-ignore\n")
        self.write("c.md", "c\n")
        self.assertEqual(self.links("--since", base, DEAD=OLD)[:2], (0, []))

    def test_a_base_that_cannot_be_read_asks_every_link(self):
        self.git("rm", "-q", "lychee.toml")
        bare = self.write("c.md", "c\n")
        self.write("lychee.toml", "exclude = []\n")
        for base in ("0" * 40, "HEAD^9", bare):
            with self.subTest(base=base):
                self.assertEqual(self.links("--since", base, DEAD=OLD)[:2], (1, [OLD]))

    def test_a_run_that_read_nothing_fails(self):
        self.write("c.md", f"[new]({NEW})\n")
        status, asked, said = self.links("--since", self.base, BLIND="1")
        self.assertEqual((status, asked), (1, []))
        self.assertIn("does not read back", said)
        self.write("a.md", "a\n", "c.md", "c\n")
        self.assertEqual(self.links()[:2], (1, []))
        self.assertEqual(self.links("--from", self.base)[0], 2)


class Callers(unittest.TestCase):
    def test_the_job_holds_a_change_against_its_base_and_the_recipe_runs_the_script(self):
        gate = (ROOT / ".github/workflows/ci.yml").read_text()
        job = gate[gate.index("\n  links:\n"):]
        job = job[:job.index("\n\n")]
        self.assertIn("    needs: [bases, reach]\n", job)
        self.assertIn("          fetch-depth: 0\n", job)
        self.assertIn("          BASE: ${{ github.event_name == 'pull_request' && 'HEAD^1' || needs.bases.outputs.links }}\n"
                      '        run: .github/scripts/links.sh --since "$BASE"', job)
        self.assertIn("      links: ${{ steps.bases.outputs.links }}\n", gate)
        # Only the nightly run and one started by hand have no base.
        self.assertRegex(gate, r"(?m)^  schedule:$")
        self.assertIn("\nlinks *ARGS:\n    .github/scripts/links.sh {{ARGS}}\n", (ROOT / "justfile").read_text())


if __name__ == "__main__":
    unittest.main()
