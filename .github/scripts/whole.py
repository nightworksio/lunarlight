"""The night's share of whole.yml: python3 .github/scripts/whole.py <day>

Every mutant of the workspace, of the extension and of the TypeScript
packages is more jobs than the organisation's runners can hold at once and still take the pushes of the
day, so each night of the week takes a seventh of them: the mutant shards
whose index modulo 7 is the day of the week, Sunday 0 as cron counts.
Seven nights cover every one exactly once.

It writes `shards`, `total`, `wasm`, `wasm-total`, `extension`,
`extension-total`, `ts` and `ts-total` to $GITHUB_OUTPUT, or prints them
where there is none: the shard indices of `--shard <index>/<total>` of the
workspace, of the glue .cargo/mutants-wasm.toml lists and of the extension,
and those ts-mutants.sh takes as SHARD of SHARDS."""
import json
import os
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
DAYS = 7
# About 47,500 mutants, some thirteen seconds each built incrementally and
# tested: 64 shards of about 740 end in about two and a half hours. Each
# shard repeats its setup and its unmutated baseline, some eight minutes,
# so more and shorter shards cost more runner time for no other gain.
SHARDS = 64
# About 5,500 mutants of the extension, some four in five of them viable:
# each the library built again incrementally, about seven seconds, and the
# PHP suite run with it, about ten, and the rest refused by the compiler.
# That is about 24 hours, so each of 28 shards, four a night, ends in about
# an hour, its setup and its unmutated baseline of some eight minutes
# included: the seven shares started at once end together, none waiting on
# a few long shards. As the extension grows, so does this, by sevens.
EXTENSION_SHARDS = 28
# About six hundred mutants of the glue built for a wasm target alone, each
# the crate built for its target again and tested in its host: some seconds
# each in Node, a minute or two inside workerd, Deno, wasmtime or Spin, and
# some eight minutes for the engines' module, built once per engine and run
# through its vectors. About a day in all, so a shard a night ends in about
# three and a half hours, within the six.
WASM_SHARDS = 7
# As many as ci.yml's `mutants-shards`, whose costliest one test_ts_shards.py
# holds to what a shard tests in its time.
TS_SHARDS = 48


def tonight(day: int, jobs: list) -> list:
    """The jobs whose index modulo 7 is `day`."""
    if not 0 <= day < DAYS:
        raise ValueError(f"{day} is no day of the week; Sunday is 0 and Saturday 6")
    return [job for index, job in enumerate(jobs) if index % DAYS == day]


def plan(day: int) -> dict[str, object]:
    """The shards of `day`."""
    return {"shards": tonight(day, list(range(SHARDS))), "total": SHARDS,
            "wasm": tonight(day, list(range(WASM_SHARDS))), "wasm-total": WASM_SHARDS,
            "extension": tonight(day, list(range(EXTENSION_SHARDS))), "extension-total": EXTENSION_SHARDS,
            "ts": tonight(day, list(range(TS_SHARDS))), "ts-total": TS_SHARDS}


def main(argv: list[str]) -> int:
    if len(argv) != 2 or not argv[1].isdigit():
        print("usage: whole.py <day of the week, Sunday 0>", file=sys.stderr)
        return 2
    try:
        night = plan(int(argv[1]))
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
