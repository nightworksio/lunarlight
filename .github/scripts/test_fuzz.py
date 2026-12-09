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


if __name__ == "__main__":
    unittest.main()
