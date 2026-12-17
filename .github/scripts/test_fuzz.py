"""The targets fuzz.sh runs, and which of them a change reaches:
python3 -m unittest discover .github/scripts

Running them is fuzz.sh's own run, nightly in fuzz.yml and on a push for
the targets of what it changed."""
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


def share(seconds: int, within: int, count: int) -> int:
    run = subprocess.run(["bash", str(SCRIPT), "--share", str(seconds), str(within), str(count)],
                         capture_output=True, text=True, check=True)
    return int(run.stdout)


class Share(unittest.TestCase):
    def test_targets_that_fit_run_for_the_seconds_given(self):
        self.assertEqual(share(60, 2100, 20), 60)

    def test_targets_that_do_not_fit_share_the_time(self):
        self.assertEqual(share(60, 2100, 58), 36)

    def test_no_target_runs_shorter_than_the_fewest_seconds(self):
        self.assertEqual(share(60, 2100, 300), 10)

    def test_a_push_s_run_ends_inside_its_job_with_every_target_reached(self):
        """fuzz.yml's run of a push's targets, at most the job's hour less
        the time to build them, however many targets the push reaches."""
        workflow = (ROOT / ".github/workflows/fuzz.yml").read_text()
        jobs = workflow.split("\n  changed:\n", 1)[1]
        hour = int(re.search(r"timeout-minutes: (\d+)", jobs).group(1)) * 60
        seconds, within = map(int, re.search(r"fuzz\.sh (\d+) --since \"\$BASE\" --within (\d+)", jobs).groups())
        targets = len(fuzz("--targets"))
        # Each target's run starts, and ends, beside its seconds of fuzzing.
        self.assertLessEqual(share(seconds, within, targets) * targets + 5 * targets, hour - 15 * 60)


if __name__ == "__main__":
    unittest.main()
