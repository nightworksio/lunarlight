"""The flags the scripts pass to cargo-mutants and Infection, asked of the
pinned tools themselves without building anything:
python3 .github/scripts/flags.py   (the scripts job runs it)

A flag one of them refuses, or two it refuses together, fails every shard
of a run only once the run has built for many minutes, so each flag set is
asked here first. cargo-mutants is run on each set as a workflow passes it
to mutants.sh, and as fastly-kv.sh passes it, with `--list` and a diff that
touches nothing: it reads its options and its configuration, and tests no
mutant. A shard's command is asked too as kit-mutants.sh hands it its
names, and has to list those names and no other. Infection is asked for its `run` command's options, and every flag
run.sh passes it is held to them, a flag with a value to one that takes it.

cargo-hack is asked to list the commands php-ext.sh's features step would
run, and runs none.

It needs the cargo-mutants and cargo-hack install-tool.sh pins, and the
tools of packages/php/tools installed."""
import json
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


def mutant_sets(root: pathlib.Path) -> list[tuple[str, list[str]]]:
    """Each workflow or action of the repository's that passes mutants.sh its
    arguments, in a step or as the kit's `mutants` and `mutants-list`
    inputs, and those arguments."""
    found = []
    files = [*sorted((root / ".github/workflows").glob("*.yml")),
             *sorted((root / ".github/actions").glob("*/action.yml"))]
    for path in files:
        for line in path.read_text().splitlines():
            if called := re.search(r"(?:run|mutants|mutants-list): .*?\.github/scripts/mutants\.sh ([^|]*)", line):
                text = called.group(1).strip()
                for name, value in SHARD.items():
                    text = text.replace(name, value)
                if "$" in text:
                    raise ValueError(f"{path}: {line.strip()} names a value flags.py does not know")
                found.append((str(path.relative_to(root)), shlex.split(text)))
    return found


def fastly_kv(root: pathlib.Path) -> list[str]:
    """The arguments fastly-kv.sh's mutants step passes cargo mutants, after
    the variables it sets for it, such as nextest's profile, and bounded.sh,
    which it runs cargo mutants under."""
    text = (root / ".github/scripts/fastly-kv.sh").read_text()
    called = re.search(r"^\s*mutants\) (?:[A-Z_]+=\S+ )*(?:\S*/bounded\.sh )?cargo mutants (.*?) ;;$", text, re.M)
    if called is None:
        raise ValueError("fastly-kv.sh has no `mutants) cargo mutants ... ;;` step")
    return shlex.split(called.group(1))


def hack_features(root: pathlib.Path) -> list[str]:
    """The arguments php-ext.sh's features step passes cargo hack, up to the
    lints it hands clippy, with the manifest it names."""
    text = (root / ".github/scripts/php-ext.sh").read_text()
    called = re.search(r"^\s*features\) cargo hack (.*?) -- .* ;;$", text, re.M)
    if called is None:
        raise ValueError("php-ext.sh has no `features) cargo hack ... -- ... ;;` step")
    return shlex.split(called.group(1).replace('"${manifest[@]}"', "--manifest-path bindings/php/Cargo.toml"))


def infection_flags(root: pathlib.Path) -> list[str]:
    """Every flag run.sh passes Infection, those of a diff's scope among them."""
    text = (root / "packages/php/tools/run.sh").read_text()
    called = re.search(r'/vendor/bin/infection" (.*?)\|\| status', text, re.S)
    scope = re.search(r"^\s*scope=\((--git-diff.*)\)$", text, re.M)
    if called is None or scope is None:
        raise ValueError("run.sh has no Infection call, or no diff scope for it, that flags.py can read")
    return re.findall(r"--[a-z][a-z0-9-]*=?", called.group(1) + " " + scope.group(1))


def refused(options: dict, flags: list[str]) -> list[str]:
    """Why Infection's `run` options, from `help run --format=json`, refuse
    each of `flags` it would."""
    problems = []
    for flag in flags:
        name = flag.removeprefix("--").removesuffix("=")
        option = options.get(name)
        if option is None:
            problems.append(f"Infection has no option {flag.removesuffix('=')}")
        elif flag.endswith("=") and not option["accept_value"]:
            problems.append(f"Infection's {option['name']} takes no value, and run.sh gives it one")
        elif not flag.endswith("=") and option["is_value_required"]:
            problems.append(f"Infection's {option['name']} needs a value, and run.sh gives it none")
    return problems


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
        every = subprocess.run([mutants, "--list"], cwd=ROOT, env={**plain, "EVENT": "everything"},
                               capture_output=True, text=True, check=True).stdout.splitlines()
        selected = pathlib.Path(temp) / "selected.txt"
        selected.write_text("".join(f"{name}\n" for name in handed(every)))
        for name, argv in mutant_sets(ROOT):
            listed = argv if "--list" in argv else [*argv, "--list"]
            said = ask_mutants([str(ROOT / ".github/scripts/mutants.sh"), *listed], ROOT, env)
            print(f"flags: mutants.sh {' '.join(argv)} ({name}): {said or 'taken'}")
            if said:
                problems.append(f"cargo-mutants refuses mutants.sh {' '.join(argv)} from {name}: {said}")
            # And as a push's shard runs it, over the mutants it is handed by
            # name (kit-mutants.sh).
            if "--list" not in argv:
                said = ask_mutants([str(ROOT / ".github/scripts/mutants.sh"), *argv, "--list"], ROOT,
                                   {**env, "MUTANTS_SELECTED": str(selected)})
                print(f"flags: mutants.sh {' '.join(argv)} by name ({name}): {said or 'taken'}")
                if said:
                    problems.append(f"cargo-mutants refuses mutants.sh {' '.join(argv)} by name from {name}: {said}")
        # A shard's names, and none of another shard's.
        listed = subprocess.run([mutants, "--list"], cwd=ROOT, env={**plain, "MUTANTS_SELECTED": str(selected)},
                                capture_output=True, text=True, check=False)
        print(f"flags: mutants.sh --list by name lists {len(listed.stdout.splitlines())} of the 2 handed it")
        if listed.returncode != 0 or sorted(listed.stdout.splitlines()) != sorted(handed(every)):
            problems.append(f"cargo-mutants lists {listed.stdout.splitlines()} where a shard is handed "
                            f"{handed(every)}: {listed.stderr.strip()}")
        argv = fastly_kv(ROOT)
        said = ask_mutants(["cargo", "mutants", *argv, "--list", "--in-diff", str(empty)],
                           ROOT / "standalone/lunarlight-store-fastly-kv", dict(os.environ))
        print(f"flags: cargo mutants {' '.join(argv)} (fastly-kv.sh): {said or 'taken'}")
        if said:
            problems.append(f"cargo-mutants refuses fastly-kv.sh's {' '.join(argv)}: {said}")
    # cargo hack names the commands it would run, and runs none.
    argv = hack_features(ROOT)
    said = ask_mutants(["cargo", "hack", *argv, "--print-command-list"], ROOT, dict(os.environ))
    print(f"flags: cargo hack {' '.join(argv)} (php-ext.sh): {said or 'taken'}")
    if said:
        problems.append(f"cargo-hack refuses php-ext.sh's {' '.join(argv)}: {said}")
    infection = ROOT / "packages/php/tools/vendor/bin/infection"
    answer = subprocess.run(["php", str(infection), "help", "run", "--format=json"],
                            capture_output=True, text=True, check=True)
    flags = infection_flags(ROOT)
    print(f"flags: Infection {' '.join(flags)} (run.sh)")
    problems += refused(json.loads(answer.stdout)["definition"]["options"], flags)
    for problem in problems:
        print(f"::error::{problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
