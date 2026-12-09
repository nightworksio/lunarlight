"""The report of a run of ci.yml: python3 .github/scripts/report.py

ci.yml's report job hands it every other job's result as NEEDS, the JSON of
its `needs` context. It writes a table of them to the step summary,
ci-report.json beside it, which the job keeps as an artifact, and fails
while any job failed, timed out or was cancelled. A job skipped by its own
condition, as the nightly jobs on a push, is reported and fails nothing."""
import json
import os
import pathlib
import sys

PASSED = {"success", "skipped"}


def report(needs: dict) -> dict:
    jobs = {name: need.get("result", "unknown") for name, need in sorted(needs.items())}
    return {"jobs": jobs, "failed": sorted(name for name, result in jobs.items() if result not in PASSED)}


def table(found: dict) -> str:
    lines = ["| job | result |", "| --- | --- |"]
    lines += [f"| `{name}` | {result} |" for name, result in found["jobs"].items()]
    said = ", ".join(f"`{name}`" for name in found["failed"]) or "none"
    return "\n".join(["## ci", "", f"Failed: {said}.", "", *lines, ""])


def main() -> int:
    found = report(json.loads(os.environ.get("NEEDS", "{}")))
    pathlib.Path("ci-report.json").write_text(json.dumps(found, indent=2) + "\n")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as file:
            file.write(table(found))
    print(table(found))
    return 1 if found["failed"] else 0


if __name__ == "__main__":
    sys.exit(main())
