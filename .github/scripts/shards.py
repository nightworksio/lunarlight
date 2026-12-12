"""How many shards a push's mutants are dealt over: python3 .github/scripts/shards.py < list

The bases job of kit-rust.yml hands it the mutants the change brings, as
the caller's `mutants-list` names them (for Lunarlight, mutants.sh), one
to a line, and it writes `shards`, the indices of the mutants-shard matrix,
to $GITHUB_OUTPUT, or prints it where there is none. A shard tests about
PER_SHARD mutants, which with the baseline and a mutant that runs to its
timeout ends well within the time a shard is given; past MOST shards, which
leave the organisation's runners room for the other jobs, each shard takes
more. A push with no mutant has one shard, which passes saying so."""
import json
import os
import sys

PER_SHARD = 150
MOST = 16


def shards(mutants: int) -> list[int]:
    count = min(MOST, max(1, -(-mutants // PER_SHARD)))
    return list(range(count))


def main() -> int:
    mutants = sum(1 for line in sys.stdin if line.strip())
    line = f"shards={json.dumps(shards(mutants), separators=(',', ':'))}"
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write(line + "\n")
    print(f"shards: {mutants} mutants, {line}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
