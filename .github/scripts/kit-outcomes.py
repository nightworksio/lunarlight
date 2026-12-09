"""Whether each call of a kit workflow in kit.yml ended as kit.yml expects:
python3 .github/scripts/kit-outcomes.py

NEEDS is the `needs` context of the job that runs it, as JSON: each call,
its result, and its outputs, a tier's outcome each. EXPECTED holds a line
for each tier a call runs, `<call> <tier> <success|failure>`. A call is
made with `continue-on-error`, so each of its jobs passes, and its outputs
say how each tier ended: the project as it is passes every tier, and each
twin fails the tier it breaks. It exits 0 when every call passed and every
tier ended as its line says, 1 naming each that did not, and a tier that
ran with no line, and 2 when NEEDS or a line cannot be read."""
import json
import os
import sys

OUTCOMES = {"success", "failure"}


class Unreadable(Exception):
    """NEEDS or EXPECTED is not what this script reads."""


def expected(text: str) -> dict[tuple[str, str], str]:
    """Each line of `text`, a call and a tier to the outcome expected of it.
    Blank lines and those that start with `#` are passed over."""
    found: dict[tuple[str, str], str] = {}
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        words = line.split()
        if len(words) != 3 or words[2] not in OUTCOMES:
            raise Unreadable(f"`{line.strip()}` is not `<call> <tier> <success|failure>`")
        call, tier, outcome = words
        if (call, tier) in found:
            raise Unreadable(f"{call} {tier} is expected twice")
        found[(call, tier)] = outcome
    return found


def problems(needs: dict[str, dict], wanted: dict[tuple[str, str], str]) -> list[str]:
    """Each way the calls in `needs` did not end as `wanted` says."""
    found = []
    for call in sorted({call for call, _ in wanted} - set(needs)):
        found.append(f"{call} is expected but kit.yml's outcomes job does not need it")
    for call, job in sorted(needs.items()):
        if job.get("result") != "success":
            found.append(f"{call} ended {job.get('result')}, and a call of the kit under continue-on-error passes")
        outputs = job.get("outputs") or {}
        for tier, outcome in sorted(outputs.items()):
            if outcome and (call, tier) not in wanted:
                found.append(f"{call}'s tier {tier} ended {outcome} with no line in EXPECTED")
    for (call, tier), outcome in sorted(wanted.items()):
        if call not in needs:
            continue
        answered = (needs[call].get("outputs") or {}).get(tier) or "nothing"
        if answered != outcome:
            found.append(f"{call}'s tier {tier} ended {answered}, and {outcome} is expected")
    return found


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
