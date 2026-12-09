"""The vectors tier of the kit: a project's runner, started as
vectors/README.md says, over each component it names, and its report held
to the files: python3 .github/scripts/kit-vectors.py

VECTORS_RUNNER is the runner's command, split as a shell splits words and
handed `<vectors directory> <component>`; VECTORS_DIRECTORY is the directory
that holds the components; VECTORS_COMPONENTS names them, space separated.
A run passes when the runner exits with 0 and its report is what
vector_runner.problems holds a report to: every line a result, the cases
exactly the files below the component's directory, each once and at least
one, and every one passed. It exits 1 naming each problem, and 2 when the
three are not given."""
import os
import pathlib
import shlex
import subprocess
import sys

import vector_runner


def escaped(text: str) -> str:
    """`text` as a workflow command's message holds it: `%` and a line break
    would otherwise be read as an escape or end it."""
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def held(runner: list[str], vectors: pathlib.Path, component: str) -> list[str]:
    """Each problem of one run of `runner` over `component`."""
    run = subprocess.run([*runner, str(vectors), component], capture_output=True, text=True, check=False)
    sys.stderr.write(run.stderr)
    found = vector_runner.problems(vectors, component, [], run.stdout)
    if run.returncode != 0:
        found.insert(0, f"the runner exited with {run.returncode}")
    return found


def main() -> int:
    runner = shlex.split(os.environ.get("VECTORS_RUNNER", ""))
    directory = os.environ.get("VECTORS_DIRECTORY", "")
    components = os.environ.get("VECTORS_COMPONENTS", "").split()
    if not (runner and directory and components):
        print("kit-vectors: VECTORS_RUNNER, VECTORS_DIRECTORY and VECTORS_COMPONENTS name the run",
              file=sys.stderr)
        return 2
    failed = False
    for component in components:
        problems = held(runner, pathlib.Path(directory), component)
        for problem in problems:
            print(f"::error::{escaped(f'vectors of {component}: {problem}')}")
        print(f"kit-vectors: {component}: {'held' if not problems else f'{len(problems)} problems'}")
        failed = failed or bool(problems)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
