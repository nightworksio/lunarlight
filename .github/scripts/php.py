"""How php.yml deals the PHP packages out: python3 .github/scripts/php.py

The extension is built once for each PHP version, with every variant a
guard run loads, and the packages are dealt over SHARDS jobs for each PHP,
so that no job builds the extension and none holds every package. A package
in GUARDED runs its four guard modes as jobs of their own, since each runs
its vectors once more and its vectors take the longest.

Where PHP_ONLY is set, the packages it names, space separated, are dealt
out and guarded and no other: php.yml sets it to what a push reaches
(`lunarlight-arch affected`), and leaves it out where everything is.

It writes to $GITHUB_OUTPUT, or prints where there is none: `variants`, the
components and parts the extension is built without, space separated;
`shards`, each shard's name and packages, the groups of kit-php.yml's test tier; and `guarded`, the packages of GUARDED it
deals out."""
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
    return [{"name": f"shard {index}", "packages": " ".join(names[index::count])} for index in range(count)
            if names[index::count]]


def chosen(names: list[str], only: str | None) -> list[str]:
    """The packages of `names` that `only` names, or all of them without it."""
    return names if only is None else [name for name in names if name in only.split()]


def main() -> int:
    names = chosen(whole.packages(ROOT), os.environ.get("PHP_ONLY"))
    plan = {"variants": " ".join(variants(ROOT)), "shards": shards(names),
            "guarded": [name for name in GUARDED if name in names]}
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
