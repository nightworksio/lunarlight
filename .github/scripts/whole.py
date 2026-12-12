"""The night's share of whole.yml: python3 .github/scripts/whole.py <day>

Every mutant of the workspace and of the extension, and every PHP package
checked whole, is more jobs than the organisation's runners can hold at
once and still take the pushes of the day, so each night of the week takes
a seventh of them: the mutant shards and the PHP jobs whose index modulo 7
is the day of the week, Sunday 0 as cron counts. Seven nights cover every
one exactly once.

It writes `shards`, `total`, `extension`, `extension-total` and `php` to
$GITHUB_OUTPUT, or prints them where there is none: the shard indices of
`--shard <index>/<total>` of the workspace and of the extension, and the
package and PHP version of each PHP job."""
import json
import os
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
DAYS = 7
# About seventeen thousand mutants over 128 shards is about 135 a shard,
# which a shard tests in nearly the six hours a hosted job may run.
SHARDS = 128
# About a thousand mutants of the extension, each the library built again
# and the PHP suite run with it, about half a minute on a hosted runner, is
# about eight hours, so a shard a night ends in about an hour and a half.
# As the extension grows by a component, so does this, by sevens, so a
# shard stays well within the six hours.
EXTENSION_SHARDS = 7
# The PHP versions php.yml's jobs run, which test_whole.py holds equal.
PHP = ["8.4", "8.5"]


def packages(root: pathlib.Path) -> list[str]:
    """Each directory of packages/php with a composer.json, the tools among
    them, so a new package is checked without being named here."""
    return sorted(manifest.parent.name for manifest in (root / "packages/php").glob("*/composer.json"))


def tonight(day: int, jobs: list) -> list:
    """The jobs whose index modulo 7 is `day`."""
    if not 0 <= day < DAYS:
        raise ValueError(f"{day} is no day of the week; Sunday is 0 and Saturday 6")
    return [job for index, job in enumerate(jobs) if index % DAYS == day]


def plan(day: int, names: list[str]) -> dict[str, object]:
    """The shards and PHP jobs of `day`, over the PHP packages `names`."""
    php = [{"package": name, "php": version} for name in names for version in PHP]
    return {"shards": tonight(day, list(range(SHARDS))), "total": SHARDS,
            "extension": tonight(day, list(range(EXTENSION_SHARDS))), "extension-total": EXTENSION_SHARDS,
            "php": tonight(day, php)}


def main(argv: list[str]) -> int:
    if len(argv) != 2 or not argv[1].isdigit():
        print("usage: whole.py <day of the week, Sunday 0>", file=sys.stderr)
        return 2
    try:
        night = plan(int(argv[1]), packages(ROOT))
    except ValueError as refused:
        print(f"whole.py: {refused}", file=sys.stderr)
        return 2
    lines = [f"{key}={json.dumps(value, separators=(',', ':'))}" for key, value in night.items()]
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write("".join(f"{line}\n" for line in lines))
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
