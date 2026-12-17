"""The scripts that run a suite inside a host, which `conforms_in_node!`
drives: python3 -m unittest discover .github/scripts

The test reads the script's stdout and holds it to `it conforms` and
nothing else, so a host the script starts must write its own lines
elsewhere. Lambda's emulator writes a START, END and REPORT line of each
invocation, and a suite that passed was read as one that failed."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]

# A call to `spawn` up to the `);` that ends it, and the stdout its stdio
# names, a string or a file descriptor.
SPAWN = re.compile(r"\bspawn\((?:(?!\);).)*?stdio:\s*\[\s*[^,\]]+,\s*([^,\]]+)", re.S)


def inherited(script: str) -> list[str]:
    """Each call of `script` that starts a process writing to the script's
    own stdout: one that inherits it, or is given its descriptor, 1."""
    return [found.group(0) for found in SPAWN.finditer(script)
            if found.group(1).strip() in ('"inherit"', "'inherit'", "1", "process.stdout")]


class HostScripts(unittest.TestCase):
    def test_a_host_that_writes_to_the_script_s_stdout_is_found(self):
        self.assertEqual(len(inherited('const host = spawn("rie", [program], {\n  stdio: ["ignore", "inherit", "inherit"],\n});')), 1)
        self.assertEqual(len(inherited('spawn(program, [], { stdio: ["ignore", 1, "pipe"] });')), 1)
        self.assertEqual(inherited('spawn(program, [], { stdio: ["ignore", 2, "inherit"] });'), [])
        self.assertEqual(inherited('spawn(program, [], { stdio: ["ignore", "ignore", "pipe"] });'), [])

    def test_no_host_a_script_starts_writes_to_its_stdout(self):
        scripts = sorted(ROOT.glob("crates/*/tests/*.mjs"))
        self.assertTrue(scripts)
        for path in scripts:
            with self.subTest(script=str(path.relative_to(ROOT))):
                self.assertEqual(inherited(path.read_text()), [])


if __name__ == "__main__":
    unittest.main()
