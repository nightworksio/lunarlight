"""The README's table of languages counts what the repository holds:
python3 -m unittest discover .github/scripts

A reader chooses a language by that table, so its counts are held to the
packages. A component is a name in the table of layers in
.docs/components.md, which lunarlight-arch holds to the crates. What is not
one, such as the package the TypeScript packages share or an adapter, counts
for no language."""
import pathlib
import re
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
NAME = re.compile(r"`([a-z0-9-]+)`")


def rows(text: str, heading: str) -> list[list[str]]:
    """The cells of each row of the first table below the heading that ends
    in `heading`, as one may open with a picture, without its head."""
    below = re.split(rf"^##.* {re.escape(heading)}\n", text, maxsplit=1, flags=re.M)[1]
    table = re.search(r"(?:^\|.*\n)+", below, re.M)
    lines = table.group(0).splitlines()[2:] if table else []
    return [[cell.strip() for cell in line.strip("|").split("|")] for line in lines]


def components(page: str) -> set[str]:
    """Every component of the table of layers."""
    return {name for _, names in rows(page, "By layer") for name in NAME.findall(names)}


def packaged(directory: str, holds: str) -> set[str]:
    """The names of the directories of `directory` with a file `holds`."""
    return {found.parent.name for found in (ROOT / directory).glob(f"*/{holds}")}


def built(binding: str) -> set[str]:
    """The features of a binding, each a component or a part of one."""
    return set(tomllib.loads((ROOT / f"bindings/{binding}/Cargo.toml").read_text())["features"])


def carried() -> dict[str, set[str]]:
    """What each language carries, by its name in the README's table."""
    return {
        "Rust": {name.removeprefix("lunarlight-") for name in packaged("crates", "Cargo.toml")},
        "PHP": built("php"),
        "TypeScript": packaged("packages/ts", "package.json"),
        "Python": packaged("packages/python", "pyproject.toml"),
        "Go": packaged("packages/go", "README.md"),
        "Swift": packaged("packages/swift", "README.md"),
        "Java, Kotlin, Android": packaged("packages/jvm", "src"),
        "C": built("c"),
        "WIT": built("wit"),
    }


class Languages(unittest.TestCase):
    maxDiff = None

    def setUp(self):
        self.known = components((ROOT / ".docs/components.md").read_text())
        self.carried = {language: names & self.known for language, names in carried().items()}

    def test_the_readme_counts_the_components_each_language_carries(self):
        said = {row[0]: row[1] for row in rows((ROOT / "README.md").read_text(), "Every language, one version")}
        self.assertEqual(said, {language: str(len(names)) for language, names in self.carried.items()})

    def test_the_rust_crates_are_every_component(self):
        self.assertEqual(self.carried["Rust"], self.known)

    def test_the_start_page_names_what_the_early_languages_carry(self):
        page = (ROOT / ".docs/start/other-languages.md").read_text()
        said = {row[0]: set(NAME.findall(row[1])) for row in rows(page, "What each carries")}
        every, more = said["Python, Go, Swift and the JVM"], said["Python and Go"]
        self.assertEqual(every, self.carried["Swift"])
        self.assertEqual(every, self.carried["Java, Kotlin, Android"])
        self.assertEqual(every | more, self.carried["Python"])
        self.assertEqual(every | more, self.carried["Go"])

    def test_a_table_is_read_without_its_head_and_what_follows_it(self):
        page = "# A\n\n## By layer\n\nWords.\n\n| L | C |\n|---|---|\n| base | `a` · `b-c` (+ x) |\n\n| o | p |\n|---|---|\n| q | `r` |\n"
        self.assertEqual(rows(page, "By layer"), [["base", "`a` · `b-c` (+ x)"]])
        self.assertEqual(components(page), {"a", "b-c"})
        self.assertEqual(rows("## <picture> By layer\nno table\n", "By layer"), [])


if __name__ == "__main__":
    unittest.main()
