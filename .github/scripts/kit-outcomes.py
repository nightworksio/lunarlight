"""Whether each call of a kit workflow in kit.yml ended as kit.yml expects:
python3 .github/scripts/kit-outcomes.py

NEEDS is the `needs` context of the job that runs it, as JSON: each call,
its result, and its outputs: a tier's outcome under the tier's name, and
the steps that failed under `<tier>-failed`. EXPECTED holds a line for
each tier a call runs, `<call> <tier> success`, or `<call> <tier> failure
<steps>` with the steps that must have failed, as kit-verdict.sh names
them, so a tier that fails for another reason than the one meant, such as
its project's own commands where the kit's check was meant, is told
apart. A call is made with `continue-on-error`, so each of its jobs
passes, but for one a step that is no check failed in, as in a failed
install, and its outputs say how each tier ended: the project as it is
passes every tier, and each twin fails the tier it breaks at the step
that checks it. It exits 0 when every call passed and every tier ended as
its line says, 1 naming each that did not, and a tier that ran with no
line, and 2 when NEEDS or a line cannot be read."""
import json
import os
import sys

OUTCOMES = {"success", "failure"}


class Unreadable(Exception):
    """NEEDS or EXPECTED is not what this script reads."""


def expected(text: str) -> dict[tuple[str, str], tuple[str, str]]:
    """Each line of `text`, a call and a tier to the outcome expected of it
    and the steps that must have failed. Blank lines and those that start
    with `#` are passed over."""
    found: dict[tuple[str, str], tuple[str, str]] = {}
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        words = line.split(maxsplit=3)
        if not (words[2:3] == ["success"] and len(words) == 3 or words[2:3] == ["failure"] and len(words) == 4):
            raise Unreadable(f"`{line.strip()}` is not `<call> <tier> success` or `<call> <tier> failure <steps>`")
        call, tier, outcome = words[:3]
        if (call, tier) in found:
            raise Unreadable(f"{call} {tier} is expected twice")
        found[(call, tier)] = (outcome, words[3] if len(words) == 4 else "")
    return found


def problems(needs: dict[str, dict], wanted: dict[tuple[str, str], tuple[str, str]]) -> list[str]:
    """Each way the calls in `needs` did not end as `wanted` says."""
    found = []
    for call in sorted({call for call, _ in wanted.keys()} - set(needs)):
        found.append(f"{call} is expected but kit.yml's outcomes job does not need it")
    for call, job in sorted(needs.items()):
        found += unexpected(call, job, wanted)
    for (call, tier), (outcome, steps) in sorted(wanted.items()):
        if call in needs:
            found += missed(call, tier, needs[call].get("outputs") or {}, outcome, steps)
    return found


def unexpected(call: str, job: dict, wanted: dict[tuple[str, str], tuple[str, str]]) -> list[str]:
    """How the job of `call` failed, or ended a tier that `wanted` has no
    line for."""
    found = []
    if job.get("result") != "success":
        found.append(f"{call} ended {job.get('result')}, and a call of the kit under continue-on-error passes")
    for tier, outcome in sorted((job.get("outputs") or {}).items()):
        if outcome and not tier.endswith("-failed") and (call, tier) not in wanted:
            found.append(f"{call}'s tier {tier} ended {outcome} with no line in EXPECTED")
    return found


def missed(call: str, tier: str, outputs: dict, outcome: str, steps: str) -> list[str]:
    """How `call`'s `tier`, by its job's `outputs`, did not end in `outcome`,
    or failed at other than `steps`, the steps that check what it breaks."""
    answered = outputs.get(tier) or "nothing"
    if answered != outcome:
        return [f"{call}'s tier {tier} ended {answered}, and {outcome} is expected"]
    failed = outputs.get(f"{tier}-failed") or ""
    if steps and " ".join(sorted(failed.split())) != steps:
        return [f"{call}'s tier {tier} failed at {failed or 'no step'}, and {steps} is the step that checks what it "
                f"breaks"]
    return []


def main() -> int:
    try:
        needs = json.loads(os.environ.get("NEEDS", ""))
        if not isinstance(needs, dict):
            raise Unreadable("NEEDS is not an object")
        wanted = expected(os.environ.get("EXPECTED", ""))
    except (ValueError, Unreadable) as error:
        print(f"kit-outcomes: {error}", file=sys.stderr)
        return 2
    found = problems(needs, wanted)
    for problem in found:
        print(f"::error::kit: {problem}")
    if not found:
        print(f"kit-outcomes: {len(wanted)} tiers ended as expected")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
