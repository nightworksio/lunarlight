"""The link check's patience, which is for a slow host and never for a wrong
link: python3 -m unittest discover .github/scripts

A host that leaves a runner without an answer says nothing about the change
that is checked, so lychee.toml names the slow hosts, the first pass leaves
them out, and a second pass checks them alone with `--accept-timeouts`. This
holds the two passes of `just links` and of the `links` job to that, and to
each other: a timeout passes only on a host that is named, and a 404 or a
410 fails everywhere."""
import pathlib
import re
import shlex
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
# A link that is wrong answers one of these.
WRONG = (404, 410)
RUN = re.compile(r"^\s*(?:args:\s*|lychee\s+)(--no-progress\s.*)$", re.M)


def passes(text: str) -> list[list[str]]:
    """The arguments of each run of lychee a justfile or a workflow holds,
    in their order."""
    return [shlex.split(run) for run in RUN.findall(text)]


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
    def test_the_job_and_the_recipe_hold(self):
        for path in (".github/workflows/ci.yml", "justfile"):
            with self.subTest(path=path):
                self.assertEqual(faults(config(), passes((ROOT / path).read_text())), [])

    def test_the_job_and_the_recipe_run_the_same(self):
        self.assertEqual(passes((ROOT / ".github/workflows/ci.yml").read_text()),
                         passes((ROOT / "justfile").read_text()))

    def test_every_run_is_read(self):
        text = ("links:\n    lychee --no-progress --config lychee.toml .\n"
                "          args: --no-progress --config lychee.toml --exclude '.' --include '^https://a\\.b/' .\n"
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


if __name__ == "__main__":
    unittest.main()
