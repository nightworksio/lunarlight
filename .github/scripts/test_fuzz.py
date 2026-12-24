"""The targets fuzz.sh runs, and which of them a change reaches:
python3 -m unittest discover .github/scripts

Running them is fuzz.sh's own run, nightly in fuzz.yml and on a pull
request and a push for the targets of what it changed."""
import pathlib
import re
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".github/scripts/fuzz.sh"


def fuzz(argument: str, paths: list[str] | None = None) -> list[str]:
    run = subprocess.run(["bash", str(SCRIPT), argument], input="".join(f"{p}\n" for p in paths or []),
                         capture_output=True, text=True, check=True)
    return run.stdout.split()


class Targets(unittest.TestCase):
    def test_every_bin_of_the_fuzz_manifest_is_a_target(self):
        manifest = (ROOT / "fuzz/Cargo.toml").read_text()
        bins = re.findall(r'\[\[bin\]\]\nname = "([a-z0-9_]+)"', manifest)
        self.assertTrue(bins)
        self.assertEqual(fuzz("--targets"), bins)

    def test_every_target_answers_for_a_crate_a_change_can_reach(self):
        targets = fuzz("--targets")
        prefixes = {target.split("_")[0] for target in targets}
        crates = [f"crates/lunarlight-{prefix}/src/lib.rs" for prefix in prefixes
                  if (ROOT / f"crates/lunarlight-{prefix}").is_dir()]
        reached = fuzz("--changed", crates)
        for target in targets:
            with self.subTest(target=target):
                if target not in reached:
                    source = (ROOT / f"fuzz/fuzz_targets/{target}.rs").read_text()
                    self.assertRegex(source, r"lunarlight_[a-z]")


class Changed(unittest.TestCase):
    def test_a_crate_s_source_reaches_the_targets_of_its_prefix(self):
        self.assertEqual(fuzz("--changed", ["crates/lunarlight-yaml/src/read.rs"]), ["yaml_read", "yaml_edit"])

    def test_a_target_with_no_crate_of_its_prefix_follows_the_crates_it_names(self):
        self.assertIn("outward_literal", fuzz("--changed", ["crates/lunarlight-egress/src/outward.rs"]))

    def test_a_shared_module_or_a_dictionary_reaches_the_targets_of_its_prefix(self):
        reached = fuzz("--changed", ["fuzz/fuzz_targets/markdown_profile.rs"])
        self.assertIn("markdown_chat", reached)
        self.assertIn("markdown_chunk", reached)
        self.assertNotIn("json_parse", reached)
        self.assertIn("mail_reply", fuzz("--changed", ["fuzz/mail.dict"]))

    def test_a_module_reaches_each_target_that_takes_it_in_whatever_its_prefix(self):
        reached = fuzz("--changed", ["fuzz/fuzz_targets/service_response.rs"])
        self.assertEqual(sorted(reached), ["forge_read", "llm_read", "translate_read"])
        self.assertEqual(fuzz("--changed", ["fuzz/fuzz_targets/service_response.rs.orig"]), [])
        self.assertEqual(fuzz("--changed", ["fuzz/fuzz_targets/glob/reference.rs"]), [])
        both = fuzz("--changed", ["fuzz/fuzz_targets/service_response.rs", "crates/lunarlight-llm/src/lib.rs"])
        self.assertEqual(both.count("llm_read"), 1)

    def test_the_manifest_and_the_lockfile_reach_every_target(self):
        for path in ("fuzz/Cargo.toml", "fuzz/Cargo.lock"):
            with self.subTest(path=path):
                self.assertEqual(fuzz("--changed", [path]), fuzz("--targets"))

    def test_a_test_vector_or_another_crate_s_tests_reach_nothing(self):
        self.assertEqual(fuzz("--changed", ["crates/lunarlight-yaml/tests/vectors.rs", "vectors/yaml/a.json",
                                            "crates/lunarlight-yamlish/src/lib.rs"]), [])


def entry(line: str) -> bytes | None:
    """The bytes libFuzzer reads from a line of a dictionary, as its
    ParseOneDictionaryEntry reads them, or None where it refuses the line,
    which it refuses the whole dictionary for, and the target never starts.
    Between the quotes a byte is printable ASCII or white space, and a
    backslash escapes `\\`, `"` or two hexadecimal digits after `x`, and
    nothing else: not `\\r` nor `\\n`."""
    text = line.strip(" \t\n\v\f\r")
    if len(text) < 3 or not text.endswith('"') or text.find('"') >= len(text) - 1:
        return None
    inside = text[text.find('"') + 1:-1]
    read = bytearray()
    at = 0
    while at < len(inside):
        character = inside[at]
        if not ("\x20" <= character <= "\x7e" or character in " \t\n\v\f\r"):
            return None
        if character != "\\":
            read.append(ord(character))
            at += 1
        elif inside[at + 1:at + 2] in ("\\", '"'):
            read.append(ord(inside[at + 1]))
            at += 2
        elif inside[at + 1:at + 2] == "x" and re.fullmatch(r"[0-9A-Fa-f]{2}", inside[at + 2:at + 4]):
            read.append(int(inside[at + 2:at + 4], 16))
            at += 4
        else:
            return None
    return bytes(read)


class Dictionaries(unittest.TestCase):
    def test_libfuzzer_reads_an_entry_as_it_reads_one(self):
        self.assertEqual(entry('"\\x0D\\x00\\x0A\\x00"'), b"\r\x00\n\x00")
        self.assertEqual(entry('  name="a\\\\b\\"c"  '), b'a\\b"c')
        self.assertIsNone(entry('"\\r\\x00\\n\\x00"'))
        self.assertIsNone(entry('"\\x0"'))
        self.assertIsNone(entry('"é"'))
        self.assertIsNone(entry('""'))
        self.assertIsNone(entry('"a'))

    def test_every_line_of_every_dictionary_is_one_libfuzzer_reads(self):
        dictionaries = sorted((ROOT / "fuzz").glob("*.dict"))
        self.assertTrue(dictionaries)
        for dictionary in dictionaries:
            for number, line in enumerate(dictionary.read_text().split("\n"), start=1):
                if line.strip() == "" or line.strip().startswith("#"):
                    continue
                with self.subTest(dictionary=dictionary.name, line=number):
                    self.assertIsNotNone(entry(line), line)


def result(status: int, kept: int, log: str) -> tuple[str, str]:
    run = subprocess.run(["bash", str(SCRIPT), "--result", str(status), str(kept)], input=log,
                         capture_output=True, text=True, check=True)
    runs, said = run.stdout.rstrip("\n").split("\t")
    return runs, said


class Result(unittest.TestCase):
    DONE = "#1024 pulse cov: 12\nDone 52311 runs in 61 second(s)\n"

    def test_a_run_that_ran_inputs_and_found_nothing_held(self):
        self.assertEqual(result(0, 0, self.DONE), ("52311", "held"))

    def test_a_run_that_ran_no_input_fails(self):
        self.assertEqual(result(0, 0, "Done 0 runs in 60 second(s)\n"), ("0", "ran no input"))
        self.assertEqual(result(0, 0, "INFO: Seed: 1\n"), ("0", "ran no input"))

    def test_a_run_that_kept_an_input_found_one(self):
        self.assertEqual(result(77, 1, "==1== ERROR: libFuzzer: deadly signal\n"),
                         ("0", "found an input, which is in fuzz/artifacts"))

    def test_a_run_that_failed_and_kept_nothing_did_not_start(self):
        runs, said = result(101, 0, "error: no bin target named `x`\n")
        self.assertEqual(runs, "0")
        self.assertTrue(said.startswith("did not start"))


def asked(*arguments: str) -> subprocess.CompletedProcess:
    return subprocess.run(["bash", str(SCRIPT), *arguments], capture_output=True, text=True, check=False)


def plan(left: int, count: int, seconds: int) -> int:
    return int(asked("--plan", str(left), str(count), str(seconds)).stdout)


def most(seconds: int) -> int:
    return int(asked("--most", str(seconds)).stdout)


class Deadline(unittest.TestCase):
    def test_targets_that_fit_run_for_the_seconds_given(self):
        self.assertEqual(plan(2000, 10, 60), 60)

    def test_targets_that_do_not_fit_share_what_is_left(self):
        self.assertLess(plan(2000, 58, 60), 60)
        self.assertGreaterEqual(plan(2000, 58, 60), 10)

    def test_no_target_runs_shorter_than_the_fewest_seconds_unless_it_is_asked_to(self):
        self.assertEqual(plan(60, 3, 60), 10)
        self.assertEqual(plan(100, 1, 5), 5)

    def test_a_target_whose_longest_run_would_end_past_the_deadline_does_not_start(self):
        for left in range(0, 120):
            with self.subTest(left=left):
                each = plan(left, 1, 60)
                self.assertTrue(each == 0 or most(each) <= left)
        self.assertGreater(plan(most(10), 1, 60), 0)
        self.assertEqual(plan(most(10) - 1, 1, 60), 0)

    @staticmethod
    def ran(within: int, build: int, targets: int, took) -> tuple[int, int]:
        """How many of `targets` start after a build of `build` seconds,
        each planned as it starts and taking what `took` says of its
        seconds, and how many seconds are left to the deadline."""
        left, ran = within - build, 0
        for remaining in range(targets, 0, -1):
            each = plan(left, remaining, 60)
            if each:
                left -= took(each)
                ran += 1
        return ran, left

    def test_every_run_at_its_longest_ends_by_the_deadline_however_long_the_build_took(self):
        """Each run taking the most it can, which its outer limit holds it
        to: its last input as slow as libFuzzer lets one be."""
        targets = len(fuzz("--targets"))
        for build in (0, 300, 1200, 2400, 2690):
            with self.subTest(build=build):
                self.assertGreaterEqual(self.ran(2700, build, targets, most)[1], 0)

    def test_every_target_runs_where_each_starts_as_quickly_as_it_is_planned_to(self):
        targets = len(fuzz("--targets"))
        start = 10  # fuzz.sh's `startup`, what it plans a start to take
        for build in (0, 300, 900):
            with self.subTest(build=build):
                ran, left = self.ran(2700, build, targets, lambda each: each + start)
                self.assertEqual(ran, targets)
                self.assertGreaterEqual(left, 0)

    def test_a_push_s_run_is_given_less_than_its_job_s_hour(self):
        """The deadline counts the build and every run, and the job's
        other steps, the toolchain, the caches and cargo-fuzz, take the
        rest of the hour."""
        workflow = (ROOT / ".github/workflows/fuzz.yml").read_text()
        job = workflow.split("\n  changed:\n", 1)[1]
        hour = int(re.search(r"timeout-minutes: (\d+)", job).group(1)) * 60
        within = int(re.search(r'fuzz\.sh \d+ --since "\$BASE" --within (\d+)', job).group(1))
        self.assertLessEqual(within, hour - 15 * 60)

    def test_a_number_of_seconds_is_written_in_base_ten(self):
        self.assertEqual((asked("--within", "08").returncode, asked("--within", "08").stderr),
                         (2, "fuzz: --within takes a number of seconds\n"))
        run = asked("08")
        self.assertEqual(run.returncode, 2)
        self.assertNotIn("octal", run.stderr)
        self.assertNotIn("value too great", run.stderr)

if __name__ == "__main__":
    unittest.main()
