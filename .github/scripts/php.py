"""How php.yml deals the PHP packages out: python3 .github/scripts/php.py

The extension is built once for each PHP version, with every variant a
guard run loads, and the packages are dealt over SHARDS jobs for each PHP,
so that no job builds the extension and none holds every package. A package
in GUARDED runs its four guard modes as jobs of their own, since each runs
its vectors once more and its vectors take the longest.

It writes to $GITHUB_OUTPUT, or prints where there is none: `variants`, the
components and parts the extension is built without, space separated;
`shards`, each shard's packages; and `guarded`, GUARDED."""
import json
import os
import pathlib
import re
import sys

import whole

ROOT = whole.ROOT
SHARDS = 6
GUARDED = ["redact"]


def handing(root: pathlib.Path) -> list[str]:
    """The packages that hand their work to ext-lunarlight, as run.sh tells
    them: their source asks the extension for their component."""
    return [name for name in whole.packages(root)
            if any(f"Extension::answers('{name}')" in path.read_text()
                   for path in (root / "packages/php" / name / "src").rglob("*.php"))]


def variants(root: pathlib.Path) -> list[str]:
    """Each component a guard run loads the extension without, and each part
    of one that a build may leave out, as `webhook-sign`."""
    manifest = (root / "bindings/php/Cargo.toml").read_text()
    found = []
    for component in handing(root):
        found.append(component)
        found += re.findall(rf"(?m)^({re.escape(component)}-[a-z]+) = ", manifest)
    return found


def shards(names: list[str], count: int = SHARDS) -> list[dict[str, object]]:
    return [{"shard": index, "packages": " ".join(names[index::count])} for index in range(count)
            if names[index::count]]


def main() -> int:
    plan = {"variants": " ".join(variants(ROOT)), "shards": shards(whole.packages(ROOT)), "guarded": GUARDED}
    lines = [f"{key}={value if isinstance(value, str) else json.dumps(value, separators=(',', ':'))}"
             for key, value in plan.items()]
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write("".join(f"{line}\n" for line in lines))
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
