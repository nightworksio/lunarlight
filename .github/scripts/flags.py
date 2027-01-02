"""The flags the scripts pass to cargo-mutants and cargo-hack, asked of the
pinned tools themselves, building nothing but lunarlight-arch, which names
the workspaces under standalone/:
python3 .github/scripts/flags.py   (the scripts job runs it)

A flag one of them refuses, or two it refuses together, fails every shard
of a run only once the run has built for many minutes, so each flag set is
asked here first. cargo-mutants is run on each set as a workflow passes it
to mutants.sh, as standalone.sh passes it in each workspace under
standalone/, and as vectors-waived.sh passes it for a crate, with `--list` and a diff that touches nothing: it reads its
options and its configuration, and tests no mutant. A shard's command is
asked too as kit-mutants.sh hands it its names, and has to list those
names and no other.

cargo-hack is asked to list the commands the features steps of php-ext.sh
and python.sh would run, and runs none.

It needs the cargo-mutants and cargo-hack install-tool.sh pins."""
import os
import pathlib
import re
import shlex
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
# What a shard's arguments name, given a value for the question.
SHARD = {"${SHARD}": "0", "${SHARDS}": "8"}
# The scripts with a features step, and the manifest each names there.
FEATURES = {"php-ext.sh": "bindings/php/Cargo.toml", "python.sh": "bindings/python/Cargo.toml"}


def mutant_sets(root: pathlib.Path) -> list[tuple[str, list[str]]]:
    """Each workflow or action of the repository's that passes mutants.sh its
    arguments, in a step, as the kit's `mutants` and `mutants-list` inputs
    or as the mutants action's `command`, and those arguments."""
    found = []
    files = [*sorted((root / ".github/workflows").glob("*.yml")),
             *sorted((root / ".github/actions").glob("*/action.yml"))]
    for path in files:
        for line in path.read_text().splitlines():
            if called := re.search(r"(?:run|mutants|mutants-list|command): .*?\.github/scripts/mutants\.sh ([^|]*)", line):
                text = called.group(1).strip()
                for name, value in SHARD.items():
                    text = text.replace(name, value)
                if "$" in text:
                    raise ValueError(f"{path}: {line.strip()} names a value flags.py does not know")
                found.append((str(path.relative_to(root)), shlex.split(text)))
    return found


def waived_mutants(root: pathlib.Path) -> list[str]:
    """The arguments vectors-waived.sh passes cargo mutants beside a crate's
    package, diff and output."""
    called = re.search(r"^flags=\((.*)\)$", (root / ".github/scripts/vectors-waived.sh").read_text(), re.M)
    if called is None:
        raise ValueError("vectors-waived.sh sets no `flags=(...)` for cargo mutants")
    return shlex.split(called.group(1))


def standalone_mutants(root: pathlib.Path) -> list[str]:
    """The arguments standalone.sh's mutants step passes cargo mutants, after
    the variables it sets for it, such as nextest's profile, and bounded.sh,
    which it runs cargo mutants under."""
    text = (root / ".github/scripts/standalone.sh").read_text()
    called = re.search(r"^\s*mutants\) try mutants (?:env (?:[A-Z_]+=\S+ )+)?(?:\S*/bounded\.sh )?cargo mutants (.*?) ;;$", text, re.M)
    if called is None:
        raise ValueError("standalone.sh has no `mutants) try mutants cargo mutants ... ;;` step")
    return shlex.split(called.group(1))


def standalone(root: pathlib.Path) -> list[str]:
    """The workspaces under standalone/, by name, as lunarlight-arch's table
    lists them for CI's jobs of their gates."""
    listed = subprocess.run(["cargo", "run", "--quiet", "--locked", "-p", "lunarlight-arch", "--", "standalone"],
                            cwd=root, capture_output=True, text=True, check=True)
    return listed.stdout.split()


def hack_features(root: pathlib.Path, script: str) -> list[str]:
    """The arguments the features step of `script` passes cargo hack, up to
    the lints it hands clippy, with the manifest it names."""
    for line in (root / ".github/scripts" / script).read_text().splitlines():
        step = line.strip()
        given = step.removeprefix("features) try features cargo hack ")
        if given != step and " -- " in given and given.endswith(" ;;"):
            given = given.split(" -- ", 1)[0]
            return shlex.split(given.replace('"${manifest[@]}"', f"--manifest-path {FEATURES[script]}"))
    raise ValueError(f"{script} has no `features) try features cargo hack ... -- ... ;;` step")


def handed(every: list[str]) -> list[str]:
    """Two of `every`, the workspace's mutants, as a shard is handed them:
    one that deletes a field of a struct expression, which cargo-mutants 27
    takes by `--in-diff` and not by `--re`, and one on another line."""
    def line(name: str) -> str:
        return name.split(": ", 1)[0].rsplit(":", 1)[0]

    field = next(name for name in every if " delete field " in name)
    return [field, next(name for name in every if " delete field " not in name and line(name) != line(field))]


def ask_mutants(argv: list[str], cwd: pathlib.Path, env: dict) -> str | None:
    """What cargo-mutants says of `argv` when it refuses it, or None."""
    run = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True, check=False)
    return None if run.returncode == 0 else (run.stderr or run.stdout).strip()


def sets_refused(mutants: str, env: dict, selected: pathlib.Path) -> list[str]:
    """What cargo-mutants refuses of each set a workflow passes `mutants`,
    mutants.sh: as the set is passed, and as a push's shard runs it, over
    the mutants `selected` hands it by name (kit-mutants.sh)."""
    problems = []
    for name, argv in mutant_sets(ROOT):
        listed = argv if "--list" in argv else [*argv, "--list"]
        said = ask_mutants([mutants, *listed], ROOT, env)
        print(f"flags: mutants.sh {' '.join(argv)} ({name}): {said or 'taken'}")
        if said:
            problems.append(f"cargo-mutants refuses mutants.sh {' '.join(argv)} from {name}: {said}")
        if "--list" in argv:
            continue
        said = ask_mutants([mutants, *argv, "--list"], ROOT, {**env, "MUTANTS_SELECTED": str(selected)})
        print(f"flags: mutants.sh {' '.join(argv)} by name ({name}): {said or 'taken'}")
        if said:
            problems.append(f"cargo-mutants refuses mutants.sh {' '.join(argv)} by name from {name}: {said}")
    return problems


def features_refused() -> list[str]:
    """What cargo-hack refuses of each features step. It names the commands
    it would run, and runs none."""
    problems = []
    for script in FEATURES:
        argv = hack_features(ROOT, script)
        said = ask_mutants(["cargo", "hack", *argv, "--print-command-list"], ROOT, dict(os.environ))
        print(f"flags: cargo hack {' '.join(argv)} ({script}): {said or 'taken'}")
        if said:
            problems.append(f"cargo-hack refuses {script}'s {' '.join(argv)}: {said}")
    return problems


def main() -> int:
    problems = []
    with tempfile.TemporaryDirectory() as temp:
        empty = pathlib.Path(temp) / "nothing.diff"
        empty.write_text("")
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True,
                              text=True, check=True).stdout.strip()
        # A push whose base is HEAD itself: mutants.sh adds what it adds for
        # a push, a diff of nothing among it.
        env = {**os.environ, "EVENT": "push", "BASE": head, "RUNNER_TEMP": temp}
        env.pop("MUTANTS_SELECTED", None)
        mutants = str(ROOT / ".github/scripts/mutants.sh")
        plain = {**env, "CARGO_TERM_COLOR": "never"}
        listing = subprocess.run([mutants, "--list"], cwd=ROOT, env={**plain, "EVENT": "everything"},
                                 capture_output=True, text=True, check=False)
        if listing.returncode != 0:
            # What cargo said is the one clue to why, so it is shown.
            print(f"::error::mutants.sh --list fails, so no set can be asked of: {listing.stderr.strip()}")
            return 1
        every = listing.stdout.splitlines()
        selected = pathlib.Path(temp) / "selected.txt"
        selected.write_text("".join(f"{name}\n" for name in handed(every)))
        problems += sets_refused(mutants, env, selected)
        # A shard's names, and none of another shard's.
        listed = subprocess.run([mutants, "--list"], cwd=ROOT, env={**plain, "MUTANTS_SELECTED": str(selected)},
                                capture_output=True, text=True, check=False)
        print(f"flags: mutants.sh --list by name lists {len(listed.stdout.splitlines())} of the 2 handed it")
        if listed.returncode != 0 or sorted(listed.stdout.splitlines()) != sorted(handed(every)):
            problems.append(f"cargo-mutants lists {listed.stdout.splitlines()} where a shard is handed "
                            f"{handed(every)}: {listed.stderr.strip()}")
        # A crate passed by its waiver, tested against its vectors alone.
        argv = waived_mutants(ROOT)
        said = ask_mutants(["cargo", "mutants", "--package", "lunarlight-clock", "--in-diff", str(empty), "--output",
                            temp, *argv, "--list"], ROOT, dict(os.environ))
        print(f"flags: cargo mutants {' '.join(argv)} (vectors-waived.sh): {said or 'taken'}")
        if said:
            problems.append(f"cargo-mutants refuses vectors-waived.sh's {' '.join(argv)}: {said}")
        argv = standalone_mutants(ROOT)
        names = standalone(ROOT)
        if not names:
            problems.append("lunarlight-arch names no workspace under standalone/ to ask cargo-mutants in")
        for name in names:
            said = ask_mutants(["cargo", "mutants", *argv, "--list", "--in-diff", str(empty)],
                               ROOT / "standalone" / name, dict(os.environ))
            print(f"flags: cargo mutants {' '.join(argv)} (standalone.sh {name}): {said or 'taken'}")
            if said:
                problems.append(f"cargo-mutants refuses standalone.sh's {' '.join(argv)} in {name}: {said}")
    problems += features_refused()
    for problem in problems:
        print(f"::error::{problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
