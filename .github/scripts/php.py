"""How php.yml deals the PHP packages out: python3 .github/scripts/php.py

The extension is built once for each PHP version, and the packages are
dealt over SHARDS jobs for each PHP, so that no job builds the extension and
none holds every package.

Where PHP_ONLY is set, the packages it names, space separated, are dealt
out and no other: php.yml sets it to what a push reaches
(`lunarlight-arch affected`), and leaves it out where everything is.

It writes to $GITHUB_OUTPUT, or prints where there is none: `shards`, each
shard's name and packages, the groups of kit-php.yml's test tier."""
import json
import os
import sys

import whole

ROOT = whole.ROOT
SHARDS = 6


def shards(names: list[str], count: int = SHARDS) -> list[dict[str, object]]:
    return [{"name": f"shard {index}", "packages": " ".join(names[index::count])} for index in range(count)
            if names[index::count]]


def chosen(names: list[str], only: str | None) -> list[str]:
    """The packages of `names` that `only` names, or all of them without it."""
    return names if only is None else [name for name in names if name in only.split()]


def main() -> int:
    names = chosen(whole.packages(ROOT), os.environ.get("PHP_ONLY"))
    lines = [f"shards={json.dumps(shards(names), separators=(',', ':'))}"]
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write("".join(f"{line}\n" for line in lines))
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
