"""The targets fuzz.sh runs, and which of them a change reaches:
python3 -m unittest discover .github/scripts

Running them is fuzz.sh's own run, nightly in fuzz.yml and on a pull
request and a push for the targets of what it changed."""
import os
import pathlib
import re
import subprocess
import tempfile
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


# A public function that reads a text or bytes it is handed, by its name, with
# what it takes.
READS = re.compile(r"(?m)^\s*pub (?:const )?fn ((?:read|parse|decode|from_json)(?:_\w+)?)(?:<[^(]*>)?\(([^)]*)\)")
TEXT = re.compile(r":\s*(?:&\s*(?:'\w+ )?(?:str|\[u8\])|impl AsRef)")
# The crates whose readers take nothing a stranger sends, each with whose it is.
UNFUZZED = {
    "lunarlight-arch": "this workspace's own table and sources",
    "lunarlight-bundle": "the project's own pins and what its own build wrote",
    "lunarlight-check": "the project's own manifest",
    "lunarlight-shots": "the line a browser the project started says its address on",
    "lunarlight-store-js": "a value the host's JavaScript hands over, under wasm alone",
    "lunarlight-wrangler": "the project's own deployment file",
}


def readers(crate: pathlib.Path) -> list[str]:
    """The public functions of a crate that read a text or bytes, its tests
    left out."""
    found = []
    for source in sorted((crate / "src").rglob("*.rs")):
        if "tests" in source.relative_to(crate).parts or source.name in {"tests.rs", "testing.rs"}:
            continue
        text = source.read_text().split("\n#[cfg(test)]\nmod tests {")[0]
        found += [name for name, takes in READS.findall(text) if TEXT.search(takes)]
    return found


class Readers(unittest.TestCase):
    def test_every_crate_that_reads_what_it_is_handed_has_a_target(self):
        sources = "".join(path.read_text() for path in (ROOT / "fuzz/fuzz_targets").glob("*.rs"))
        named = {name.replace("_", "-") for name in re.findall(r"\blunarlight_[a-z0-9_]+", sources)}
        reading = {crate.name for crate in (ROOT / "crates").iterdir() if readers(crate)}
        self.assertIn("lunarlight-json", reading)
        self.assertEqual(reading - named, set(UNFUZZED),
                         "a crate with a public reader has a target in fuzz/, or UNFUZZED says whose text it reads")

    def test_a_reader_is_told_by_its_name_and_what_it_takes(self):
        with tempfile.TemporaryDirectory() as directory:
            crate = pathlib.Path(directory)
            (crate / "src/a").mkdir(parents=True)
            (crate / "src/lib.rs").write_text(
                "pub fn read(text: &str) -> A {}\n    pub fn parse_any<T: B>(\n        &self,\n        bytes: &'a [u8],\n    ) {}\n"
                "pub fn readable(text: &str) {}\npub fn read_node(node: Node) {}\nfn decode(text: &str) {}\n"
                "#[cfg(test)]\nmod tests {\n    pub fn read_own(text: &str) {}\n}\n")
            (crate / "src/a/tests.rs").write_text("pub fn read_other(text: &str) {}\n")
            self.assertEqual(readers(crate), ["read", "parse_any"])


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
        for build in (0, 300, 1200, 2400, 3590):
            with self.subTest(build=build):
                self.assertGreaterEqual(self.ran(3600, build, targets, most)[1], 0)

    def test_every_target_runs_where_each_starts_as_quickly_as_it_is_planned_to(self):
        targets = len(fuzz("--targets"))
        start = 10  # fuzz.sh's `startup`, what it plans a start to take
        for build in (0, 300, 900):
            with self.subTest(build=build):
                ran, left = self.ran(3600, build, targets, lambda each: each + start)
                self.assertEqual(ran, targets)
                self.assertGreaterEqual(left, 0)

    def test_a_push_s_run_is_given_less_than_its_job(self):
        """The deadline counts the build and every run, and the job's
        other steps, the toolchain, the caches and cargo-fuzz, take the
        rest of its time."""
        workflow = (ROOT / ".github/workflows/fuzz.yml").read_text()
        job = workflow.split("\n  changed:\n", 1)[1]
        whole = int(re.search(r"timeout-minutes: (\d+)", job).group(1)) * 60
        within = int(re.search(r'fuzz\.sh \d+ .*--within (\d+)', job).group(1))
        self.assertLessEqual(within, whole - 15 * 60)

    def test_a_number_of_seconds_is_written_in_base_ten(self):
        self.assertEqual((asked("--within", "08").returncode, asked("--within", "08").stderr),
                         (2, "fuzz: --within takes a number of seconds\n"))
        run = asked("08")
        self.assertEqual(run.returncode, 2)
        self.assertNotIn("octal", run.stderr)
        self.assertNotIn("value too great", run.stderr)


class Whole(unittest.TestCase):
    """A run where every target runs for all its seconds, or the run fails:
    fuzz.sh in a project of three targets, whose cargo runs nothing."""

    CARGO = """#!/usr/bin/env bash
if [[ "$3" == run ]]; then echo "Done 5 runs in 1 second(s)"; fi
"""

    def ran(self, *arguments: str) -> tuple[int, str]:
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "fuzz").mkdir()
            (root / "fuzz/Cargo.toml").write_text("".join(f'[[bin]]\nname = "{name}"\n' for name in "abc"))
            (root / "bin").mkdir()
            for name, text in (("cargo", self.CARGO), ("rustc", "#!/usr/bin/env bash\necho 'host: here'\n")):
                (root / "bin" / name).write_text(text)
                (root / "bin" / name).chmod(0o755)
            environment = {**os.environ, "FUZZ_ROOT": directory, "PATH": f"{root / 'bin'}:{os.environ['PATH']}"}
            environment.pop("GITHUB_STEP_SUMMARY", None)
            run = subprocess.run(["bash", str(SCRIPT), *arguments], capture_output=True, text=True, check=False,
                                 env=environment)
            return run.returncode, run.stdout

    def test_a_target_the_time_did_not_reach_fails_a_whole_run_alone(self):
        status, said = self.ran("120", "--within", "20", "--whole")
        self.assertEqual(status, 1)
        self.assertIn("::error::fuzz: the time ran out before 3 target(s): a b c\n", said)
        status, said = self.ran("120", "--within", "20")
        self.assertEqual(status, 0)
        self.assertIn("::warning::fuzz: the time ran out before 3 target(s): a b c\n", said)

    def test_a_whole_run_that_reaches_every_target_passes(self):
        status, said = self.ran("120", "--within", "1000", "--whole")
        self.assertEqual(status, 0, said)
        self.assertEqual(said.count(" for 120 s\n"), 3)

    def test_a_whole_run_shortens_no_target(self):
        self.assertLess(plan(most(120), 5, 120), 120)
        self.assertEqual(asked("--plan", str(most(120)), "5", "120", "whole").stdout, "120\n")
        self.assertEqual(asked("--plan", str(most(120) - 1), "5", "120", "whole").stdout, "0\n")

    def test_a_list_names_what_the_options_choose_and_runs_none(self):
        self.assertEqual(self.ran("--shard", "0/2", "--list"), (0, "a\nc\n"))
        self.assertEqual(self.ran("--shard", "1/2", "--list"), (0, "b\n"))
        self.assertEqual(self.ran("--shard", "3/4", "--list"), (0, ""))


class Finds(unittest.TestCase):
    """fuzz.sh in a project of one target, whose cargo leaves the inputs a
    test names on its first run, and ends as the test says on each."""

    CARGO = """#!/usr/bin/env bash
if [[ "$3" != run ]]; then exit 0; fi
for argument in "$@"; do
  if [[ "$argument" == fuzz/artifacts/* ]]; then echo "$argument" > again-ran; exit "$SECOND"; fi
done
mkdir -p fuzz/artifacts/a
for name in $LEFT; do echo input > "fuzz/artifacts/a/$name"; done
echo "panicked at x.rs:1:2:"
exit "$FIRST"
"""

    def ran(self, *arguments: str, left: str = "crash-1", first: int = 77, second: int = 77) -> tuple[int, str, dict]:
        """The exit status, what was said, and the files kept."""
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "fuzz").mkdir()
            (root / "fuzz/Cargo.toml").write_text('[[bin]]\nname = "a"\n')
            (root / "bin").mkdir()
            for name, text in (("cargo", self.CARGO), ("rustc", "#!/usr/bin/env bash\necho 'host: here'\n")):
                (root / "bin" / name).write_text(text)
                (root / "bin" / name).chmod(0o755)
            environment = {**os.environ, "FUZZ_ROOT": directory, "PATH": f"{root / 'bin'}:{os.environ['PATH']}",
                           "LEFT": left, "FIRST": str(first), "SECOND": str(second)}
            environment.pop("GITHUB_STEP_SUMMARY", None)
            run = subprocess.run(["bash", str(SCRIPT), "5", *arguments], capture_output=True, text=True, check=False,
                                 env=environment)
            kept = {str(file.relative_to(root / "finds")): file.read_text()
                    for file in (root / "finds").rglob("*") if file.is_file()}
            return run.returncode, run.stdout, kept

    def test_a_find_is_kept_and_fails_nothing_where_an_issue_tells_of_it(self):
        status, said, kept = self.ran("--finds", "finds", left="crash-1 slow-unit-0")
        self.assertEqual(status, 0, said)
        self.assertIn("::warning::fuzz: a found an input, which an issue tells of\n", said)
        self.assertEqual(kept, {"a/crash-1": "input\n", "a/log": "panicked at x.rs:1:2:\n", "a/again": "yes\n"})

    def test_a_find_fails_every_other_run(self):
        status, said, kept = self.ran()
        self.assertEqual((status, kept), (1, {}))
        self.assertIn("::error::fuzz: a found an input, which is in fuzz/artifacts\n", said)

    def test_a_crash_that_does_not_come_again_is_kept_and_a_run_too_long_is_not(self):
        status, _, kept = self.ran("--finds", "finds", second=0)
        self.assertEqual((status, kept["a/again"]), (0, "no\n"))
        status, said, kept = self.ran("--finds", "finds", left="timeout-1", second=0)
        self.assertEqual((status, kept), (0, {}))
        self.assertIn("::warning::fuzz: a took too long over an input once, and not when it was run again\n", said)
        self.assertEqual(self.ran("--finds", "finds", left="timeout-1")[2]["a/again"], "yes\n")

    def test_a_target_that_broke_with_no_input_fails_the_run_all_the_same(self):
        for left in ("", "slow-unit-0"):
            with self.subTest(left=left):
                status, said, kept = self.ran("--finds", "finds", left=left)
                self.assertEqual((status, kept), (1, {}))
                self.assertIn("::error::fuzz: a ", said)
        # So does one that ran no input at all.
        self.assertEqual(self.ran("--finds", "finds", left="", first=0)[0], 1)

    def test_a_find_that_cannot_be_kept_fails_the_run(self):
        self.assertEqual(self.ran("--finds", "bin/cargo")[0], 1)


class Corpus(unittest.TestCase):
    """fuzz.sh in a project of one target with a corpus, whose cargo says
    how many inputs each corpus dir and the seed list it was given hold,
    and finds one input, which it writes to the first dir."""

    CARGO = """#!/usr/bin/env bash
if [[ "$3" != run ]]; then exit 0; fi
# +toolchain fuzz run --fuzz-dir fuzz --target <host> <target>, then the dirs.
shift 8
for argument in "$@"; do
  if [[ "$argument" == -seed_inputs=@* ]]; then
    echo "seeds $(tr ',' '\\n' < "${argument#-seed_inputs=@}" | sort -u | grep -c .)"
  elif [[ "$argument" != -* ]]; then
    echo "given $(find "$argument" -type f | wc -l | tr -d ' ')"
  fi
done
first="$1"
if [[ "$first" == -- ]]; then first=fuzz/corpus/a; fi
echo found > "${first}/found-1"
echo "Done 5 runs in 1 second(s)"
"""

    def ran(self, inputs: int, seconds: int = 5, broken: bool = False) -> tuple[int, str, int]:
        """The exit status, what was said, and how many inputs the corpus
        holds after; `broken` gives it a mkdir that fails, so no sample can be drawn."""
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "fuzz/corpus/a").mkdir(parents=True)
            for k in range(inputs):
                (root / f"fuzz/corpus/a/{k:040x}").write_text(str(k))
            (root / "fuzz/Cargo.toml").write_text('[[bin]]\nname = "a"\n')
            (root / "bin").mkdir()
            tools = [("cargo", self.CARGO), ("rustc", "#!/usr/bin/env bash\necho 'host: here'\n")]
            for name, text in tools + ([("mkdir", "#!/usr/bin/env bash\nexit 1\n")] if broken else []):
                (root / "bin" / name).write_text(text)
                (root / "bin" / name).chmod(0o755)
            environment = {**os.environ, "FUZZ_ROOT": directory, "PATH": f"{root / 'bin'}:{os.environ['PATH']}"}
            environment.pop("GITHUB_STEP_SUMMARY", None)
            run = subprocess.run(["bash", str(SCRIPT), str(seconds)], capture_output=True, text=True, check=False,
                                 env=environment)
            return run.returncode, run.stdout + run.stderr, sum(1 for _ in (root / "fuzz/corpus/a").iterdir())

    def test_a_run_is_given_what_it_reads_in_half_its_seconds(self):
        self.assertEqual(int(asked("--seeds", "5").stdout), 250)
        self.assertEqual(int(asked("--seeds", "120").stdout), 6000)
        self.assertLess(int(asked("--seeds", "13").stdout) / 157, 13)

    def test_a_corpus_no_larger_than_that_is_given_whole(self):
        status, said, held = self.ran(250)
        self.assertEqual(status, 0, said)
        self.assertNotIn("given", said)
        self.assertNotIn("seeds", said)
        self.assertEqual(held, 251)

    def test_a_larger_corpus_is_sampled_and_what_the_run_finds_is_kept(self):
        status, said, held = self.ran(400)
        self.assertEqual(status, 0, said)
        self.assertIn("fuzz: a is given 250 of the inputs of its corpus\n", said)
        self.assertIn("given 0\nseeds 250\n", said)
        self.assertEqual(held, 401)

    def test_a_corpus_that_cannot_be_sampled_is_given_whole(self):
        status, said, held = self.ran(400, broken=True)
        self.assertEqual(status, 0, said)
        self.assertIn("::warning::fuzz: a's corpus could not be sampled, so it is given whole\n", said)
        self.assertNotIn("seeds", said)
        self.assertEqual(held, 401)


class Hour(unittest.TestCase):
    """fuzz-hour.yml, which a release's box in TODO.md asks a green run of."""

    def setUp(self):
        self.workflow = (ROOT / ".github/workflows/fuzz-hour.yml").read_text()
        self.shards = len(re.search(r"shard: \[([0-9, ]+)\]", self.workflow).group(1).split(","))
        self.seconds, self.within = map(int, re.search(
            r'fuzz\.sh (\d+) --shard "\$\{SHARD\}/\$\{SHARDS\}" --within (\d+) --whole\n', self.workflow).groups())

    def test_every_target_runs_for_an_hour_within_its_shard(self):
        self.assertEqual(self.seconds, 60 * 60)
        most = int(asked("--most", str(self.seconds)).stdout)
        dealt = [asked("--shard", f"{shard}/{self.shards}", "--list").stdout.split() for shard in range(self.shards)]
        self.assertEqual(sorted(sum(dealt, [])), sorted(fuzz("--targets")))
        for shard, targets in enumerate(dealt):
            self.assertLessEqual(Night.BUILD + most * len(targets), self.within,
                                 f"shard {shard} has no time for its targets: add a shard to fuzz-hour.yml")

    def test_it_ends_within_a_job_and_each_step_within_it(self):
        job, steps = self.workflow.split("\n    steps:\n", 1)
        limit = int(re.search(r"(?m)^    timeout-minutes: (\d+)$", job).group(1))
        given = [int(each) for each in re.findall(r"timeout-minutes: (\d+)", steps)]
        self.assertEqual(len(given), len(re.findall(r"(?m)^      - ", steps)))
        self.assertLess(sum(given), limit)
        self.assertLessEqual(limit, 360)
        self.assertIn(self.within / 60 + 10, given)

    def test_a_find_fails_it_and_it_is_started_by_hand_alone(self):
        self.assertNotIn("--finds", self.workflow)
        self.assertRegex(self.workflow, r"(?m)^on:\n  workflow_dispatch:\n\n")

    def test_it_starts_from_every_night_s_corpus_and_never_writes_one(self):
        night = re.search(r"shard: \[([0-9, ]+)\]", (ROOT / ".github/workflows/fuzz.yml").read_text()).group(1)
        self.assertIn(f'NIGHT: "{len(night.split(","))}"\n', self.workflow)
        self.assertNotIn("name: fuzz-corpus-", self.workflow)


class Night(unittest.TestCase):
    # What building a shard's targets is given: the slowest shard of run
    # 52295255721 took under eight minutes.
    BUILD = 10 * 60

    def setUp(self):
        workflow = (ROOT / ".github/workflows/fuzz.yml").read_text()
        self.job = workflow.split("\n  fuzz:\n", 1)[1].split("\n  finds:\n", 1)[0]
        self.shards = len(re.search(r"shard: \[([0-9, ]+)\]", self.job).group(1).split(","))
        self.seconds, self.within = map(int, re.search(
            r'fuzz\.sh (\d+) --shard "\$\{SHARD\}/\$\{SHARDS\}" --within (\d+) --whole '
            r'\$\{FINDS:\+--finds "\$FINDS"\}\n', self.job).groups())

    def test_every_target_is_one_shard_s(self):
        dealt = [asked("--shard", f"{shard}/{self.shards}", "--list").stdout.split() for shard in range(self.shards)]
        self.assertEqual(sorted(sum(dealt, [])), sorted(fuzz("--targets")))

    def test_every_target_fits_its_shard_for_two_minutes(self):
        """Fails when a new target no longer fits, before a night does:
        add a shard to fuzz.yml."""
        self.assertEqual(self.seconds, 120)
        start = 10  # fuzz.sh's `startup`, what it plans a start to take
        for shard in range(self.shards):
            left = self.within - self.BUILD
            targets = asked("--shard", f"{shard}/{self.shards}", "--list").stdout.split()
            for at, target in enumerate(targets):
                each = asked("--plan", str(left), str(len(targets) - at), str(self.seconds), "whole").stdout
                self.assertEqual(int(each), self.seconds,
                                 f"shard {shard} has no time left for {target}: add a shard to fuzz.yml")
                left -= self.seconds + start

    def test_a_step_that_takes_too_long_fails_before_the_job_is_cancelled(self):
        """GitHub cancels a job that passes its time, which is no failure
        and uploads no corpus; a step that passes its own fails."""
        head, steps = self.job.split("\n    steps:\n", 1)
        whole = int(re.search(r"(?m)^    timeout-minutes: (\d+)$", head).group(1))
        limits = []
        for step in re.split(r"(?m)^      - ", steps)[1:]:
            with self.subTest(step=step.splitlines()[0]):
                limit = re.search(r"(?m)^(?:        )?timeout-minutes: (\d+)$", step)
                self.assertIsNotNone(limit, "the step has no timeout-minutes")
                limits.append(int(limit.group(1)))
                if "--within" in step:
                    self.assertGreater(limits[-1] * 60, self.within)
        self.assertLess(sum(limits), whole)


if __name__ == "__main__":
    unittest.main()
