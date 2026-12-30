"""What package-age.py takes through its wait with a fix of an advisory:
the ranges a fix requires, the graph of a Cargo.lock and a pnpm-lock.yaml,
and the young version a fix cannot do without, with the network replaced
by the test's own, as test_package_age.py replaces it:
python3 -m unittest discover .github/scripts"""
import datetime
import re
import unittest

from test_package_age import CRATE, NOW, OSV, PACKAGIST, REGISTRY, ROOT, Network, age, ago, cargo_lock, crate


def pnpm_lock(*packages: tuple[str, str]) -> str:
    return "lockfileVersion: '9.0'\n\npackages:\n\n" + "".join(
        f"  {name}@{version}:\n    resolution: {{integrity: sha512-x}}\n\n" for name, version in packages)


class Exemptions(unittest.TestCase):
    def test_pnpm_lets_a_young_release_through_by_its_version_alone(self):
        for path in ["packages/ts/pnpm-workspace.yaml", "examples/ci/ts/pnpm-workspace.yaml"]:
            with self.subTest(path=path):
                text = (ROOT / path).read_text()
                listed = re.search(r"^minimumReleaseAgeExclude:\n((?:  .*\n)*)", text, re.M)
                entries = [] if listed is None else [line.strip()[2:].strip("'\"") for line in
                                                     listed.group(1).splitlines() if line.strip().startswith("- ")]
                for entry in entries:
                    self.assertRegex(entry, r"^(?:@[^@/]+/)?[^@/]+@\d+\.\d+\.\d+$",
                                     "an advisory's fix is let through by its name and one version")


class Requirements(unittest.TestCase):
    def test_a_fix_s_registry_names_the_ranges_it_requires_a_package_within(self):
        network = Network({
            f"{CRATE}a/1.0.0/dependencies": {"dependencies": [
                {"crate_id": "b", "kind": "normal", "req": "^1.2"}, {"crate_id": "b", "kind": "build", "req": ">=1.3"},
                {"crate_id": "b", "kind": "dev", "req": "^9"}, {"crate_id": "c", "kind": "normal", "req": "1"}]},
            "https://registry.npmjs.org/@s%2Fa": {"versions": {"1.0.0": {
                "dependencies": {"b": "^1", "al": "npm:@r/real@~2.1", "bare": "npm:real"},
                "optionalDependencies": {"c": "^1"}, "peerDependencies": {"e": "^1", "o": "^1"},
                "peerDependenciesMeta": {"o": {"optional": True}, "e": {"optional": False}},
                "devDependencies": {"d": "^1"}}}}})
        registry = network.registry()
        self.assertEqual(registry.requirement("crates.io", "a", "1.0.0", "b"), [("b", "^1.2"), ("b", ">=1.3")])
        self.assertEqual(registry.requirement("crates.io", "a", "1.0.0", "z"), [])
        for key, found in [("b", [("b", "^1")]), ("al", [("@r/real", "~2.1")]), ("bare", [("real", "*")]),
                           ("c", [("c", "^1")]), ("e", [("e", "^1")]), ("o", []), ("d", [])]:
            with self.subTest(key=key):
                self.assertEqual(registry.requirement("npm", "@s/a", "1.0.0", key), found)

    def test_a_requirement_that_cannot_be_read_or_does_not_come_is_no_answer(self):
        for ecosystem, url, answer in [
                ("crates.io", f"{CRATE}a/1.0.0/dependencies", {"dependencies": [{"crate_id": "b", "kind": "normal"}]}),
                ("npm", "https://registry.npmjs.org/a", {"versions": {}}),
                ("npm", "https://registry.npmjs.org/a", {"versions": {"1.0.0": []}}),
                ("npm", "https://registry.npmjs.org/a", {"versions": {"1.0.0": {"dependencies": {"b": 1}}}}),
                ("PyPI", "", None)]:
            with self.subTest(ecosystem=ecosystem, answer=answer):
                registry = Network({url: answer}).registry()
                with self.assertRaisesRegex(age.Unanswered, f"^{ecosystem} names nothing a 1.0.0 requires of b: "):
                    registry.requirement(ecosystem, "a", "1.0.0", "b")
        registry = Network({}).registry()
        with self.assertRaisesRegex(age.Unanswered, "^registry.npmjs.org did not answer "):
            registry.requirement("npm", "a", "1.0.0", "b")

    def test_a_registry_lists_every_release_of_a_package_but_a_yanked_one(self):
        network = Network({"https://registry.npmjs.org/a": {"time": {
                               "created": "2020-01-01T00:00:00Z", "modified": "2026-01-01T00:00:00Z",
                               "1.0.0": "2020-01-01T00:00:00Z"}},
                           f"{CRATE}b": {"versions": [{"num": "1.0.0", "created_at": "2020-01-01T00:00:00Z",
                                                       "yanked": False},
                                                      {"num": "1.0.1", "created_at": "2020-02-01T00:00:00Z",
                                                       "yanked": True}]}})
        registry = network.registry()
        when = datetime.datetime(2020, 1, 1, tzinfo=datetime.UTC)
        self.assertEqual(registry.releases("npm", "a"), {"1.0.0": when})
        self.assertEqual(registry.releases("crates.io", "b"), {"1.0.0": when})
        for ecosystem, answer in [("npm", {}), ("crates.io", {"versions": [{"num": "1.0.0"}]}), ("Go", None)]:
            with self.subTest(ecosystem=ecosystem):
                registry = Network({"https://registry.npmjs.org/a": answer, f"{CRATE}a": answer}).registry()
                with self.assertRaisesRegex(age.Unanswered, f"^{ecosystem} lists no releases of a: "):
                    registry.releases(ecosystem, "a")


class Ranges(unittest.TestCase):
    """The ranges are written as npm's and Cargo's manifests write them."""

    def test_a_version_is_within_a_range_as_npm_reads_it(self):
        for requirement, inside, outside in [
                ("^1.2.3", ["1.2.3", "1.9.0"], ["1.2.2", "2.0.0"]),
                ("^0.2.3", ["0.2.3", "0.2.9"], ["0.3.0", "0.2.2"]),
                ("^0.0.3", ["0.0.3"], ["0.0.4"]),
                ("^0.0", ["0.0.9"], ["0.1.0"]),
                ("^1.2", ["1.2.0", "1.99.0"], ["1.1.9", "2.0.0"]),
                ("~1.2.3", ["1.2.3", "1.2.9"], ["1.3.0"]),
                ("~>1.2", ["1.2.0", "1.2.9"], ["1.3.0"]),
                ("~1", ["1.0.0", "1.9.9"], ["2.0.0"]),
                ("1.2.3", ["1.2.3", "v1.2.3"], ["1.2.4"]),
                ("1.2.x", ["1.2.0", "1.2.9"], ["1.3.0"]),
                ("1", ["1.0.0", "1.9.0"], ["2.0.0"]),
                ("*", ["0.0.1", "9.0.0"], []),
                ("", ["1.0.0"], []),
                (">= 1.2.3 < 2", ["1.2.3", "1.9.9"], ["1.2.2", "2.0.0"]),
                (">1.2", ["1.3.0"], ["1.2.9"]),
                (">1.2.3", ["1.2.4"], ["1.2.3"]),
                ("<=1.2", ["1.2.9"], ["1.3.0"]),
                ("<=1.2.3", ["1.2.3"], ["1.2.4"]),
                ("1.2.3 - 2.3", ["1.2.3", "2.3.9"], ["2.4.0", "1.2.2"]),
                ("^1.0.0 || ^3.0.0", ["1.5.0", "3.0.0"], ["2.0.0", "4.0.0"])]:
            for version in inside:
                with self.subTest(requirement=requirement, version=version):
                    self.assertTrue(age.within(version, "npm", [requirement]))
            for version in outside:
                with self.subTest(requirement=requirement, version=version):
                    self.assertFalse(age.within(version, "npm", [requirement]))

    def test_a_version_is_within_a_range_as_cargo_reads_it(self):
        for requirement, inside, outside in [
                ("1.2.3", ["1.2.3", "1.9.0"], ["1.2.2", "2.0.0"]),
                ("0.2", ["0.2.0", "0.2.9"], ["0.3.0"]),
                ("=1.2.3", ["1.2.3"], ["1.2.4"]),
                (">=1.2, <1.5", ["1.2.0", "1.4.9"], ["1.5.0", "1.1.0"]),
                ("1.*", ["1.0.0", "1.9.0"], ["2.0.0"])]:
            for version in inside:
                with self.subTest(requirement=requirement, version=version):
                    self.assertTrue(age.within(version, "crates.io", [requirement]))
            for version in outside:
                with self.subTest(requirement=requirement, version=version):
                    self.assertFalse(age.within(version, "crates.io", [requirement]))

    def test_a_version_is_within_every_requirement_given(self):
        self.assertTrue(age.within("1.3.0", "crates.io", ["^1.2", ">=1.3"]))
        self.assertFalse(age.within("1.2.0", "crates.io", ["^1.2", ">=1.3"]))

    def test_a_prerelease_is_within_no_range(self):
        self.assertFalse(age.within("1.2.4-beta.1", "npm", ["^1.2.3"]))
        self.assertFalse(age.within("1.2.4-beta.1", "npm", ["*"]))

    def test_a_range_or_a_version_that_cannot_be_read_is_refused(self):
        for requirement in ["latest", "workspace:^", "git+https://example.com/a.git", "file:../a", "1.x.3", "<*",
                            ">x", "^1.2.3-beta.1", "!1"]:
            with self.subTest(requirement=requirement):
                with self.assertRaises(ValueError):
                    age.within("1.0.0", "npm", [requirement])
        with self.assertRaises(ValueError):
            age.within("1.0", "npm", ["*"])
        with self.assertRaises(ValueError):
            age.within("1.0.0", "PyPI", ["*"])


class Graphs(unittest.TestCase):
    def test_a_cargo_lock_names_the_versions_each_package_resolves_to(self):
        text = cargo_lock(("a", "1.0.0", REGISTRY), ("b", "1.0.0", REGISTRY), ("b", "2.0.0", REGISTRY),
                          ("c", "1.0.0", REGISTRY)).replace(
            'name = "a"\nversion = "1.0.0"\n',
            'name = "a"\nversion = "1.0.0"\ndependencies = ["b 2.0.0", "c", "b 1.0.0 (registry+x)"]\n')
        graph = age.cargo_graph(text)
        self.assertEqual(graph["a", "1.0.0"], {("b", "b", "2.0.0"), ("b", "b", "1.0.0"), ("c", "c", "1.0.0")})
        self.assertEqual(graph["c", "1.0.0"], set())
        unnamed = text.replace('"b 2.0.0"', '"b"')
        with self.assertRaisesRegex(ValueError, "'b' is no package the lockfile holds one of"):
            age.cargo_graph(unnamed)

    def test_a_pnpm_lock_names_what_each_snapshot_resolves_to_under_the_name_it_is_required_by(self):
        text = ("lockfileVersion: '9.0'\n\npackages:\n\n  a@1.0.0:\n    resolution: {integrity: x}\n\n"
                "snapshots:\n\n  '@s/a@1.0.0(p@1.0.0)':\n    dependencies:\n      b: 1.1.0(p@1.0.0)\n"
                "      al: '@r/real@2.1.0'\n      here: link:../here\n    optionalDependencies:\n      c: 1.0.0\n"
                "    transitivePeerDependencies:\n      - d\n\n  b@1.1.0(p@1.0.0): {}\n")
        graph = age.pnpm_graph(text)
        self.assertEqual(graph["@s/a", "1.0.0"], {("b", "b", "1.1.0"), ("al", "@r/real", "2.1.0"), ("c", "c", "1.0.0")})
        self.assertEqual(graph["b", "1.1.0"], set())
        self.assertNotIn(("a", "1.0.0"), graph)
        with self.assertRaisesRegex(ValueError, "is no `<name>@<version>` of pnpm-lock.yaml"):
            age.pnpm_graph("snapshots:\n\n  nothing:\n")


class Fixes(unittest.TestCase):
    def check(self, old: str | None, new: str, answers: dict, path: str = "fuzz/Cargo.lock"):
        self.network = Network(answers)
        return age.checked(path, old, new, self.network.registry(), NOW)

    def snapshot_lock(self, *packages: tuple, edges: dict) -> str:
        """A pnpm-lock.yaml of `packages`, in which each of `edges` resolves
        to what it maps to."""
        snapshots = "".join(f"  {name}@{version}:\n    dependencies:\n"
                            + "".join(f"      {dep}: {dep_version}\n" for dep, dep_version in edges[name, version])
                            for name, version in edges)
        return pnpm_lock(*packages) + ("\nsnapshots:\n\n" + snapshots if edges else "")

    def npm(self, name: str, times: dict, versions: dict | None = None) -> tuple[str, dict]:
        return f"https://registry.npmjs.org/{name}", {"time": times, "versions": versions or {}}

    def test_the_version_a_fix_cannot_do_without_is_taken_with_it_and_so_is_what_that_cannot(self):
        new = self.snapshot_lock(("a", "1.0.1"), ("b", "1.1.0"), ("c", "1.1.0"), ("d", "2.0.0"),
                                 edges={("a", "1.0.1"): [("b", "1.1.0")], ("b", "1.1.0"): [("c", "1.1.0")]})
        lines, failed = self.check(pnpm_lock(("a", "1.0.0"), ("b", "1.0.0"), ("c", "1.0.0")), new, {
            **dict([self.npm("a", {"1.0.1": ago(days=1)}, {"1.0.1": {"dependencies": {"b": "^1.1"}}}),
                    self.npm("b", {"1.0.0": ago(days=90), "1.1.0": ago(days=2)},
                             {"1.1.0": {"peerDependencies": {"c": "~1.1.0"}}}),
                    self.npm("c", {"1.0.0": ago(days=90), "1.1.0": ago(days=3)}),
                    self.npm("d", {"2.0.0": ago(days=4)})]),
            (OSV, "a", "1.0.0", None): {"vulns": [{"id": "GHSA-a"}]}, (OSV, "a", "1.0.1", None): {},
            (OSV, "b", "1.0.0", None): {}, (OSV, "b", "1.1.0", None): {}, (OSV, "c", "1.0.0", None): {},
            (OSV, "c", "1.1.0", None): {}}, path="packages/ts/pnpm-lock.yaml")
        self.assertEqual(lines, [
            "package-age: packages/ts/pnpm-lock.yaml: a 1.0.1 was published 1.0 days ago, and is taken since it "
            "fixes GHSA-a of a 1.0.0",
            "package-age: packages/ts/pnpm-lock.yaml: b 1.1.0 was published 2.0 days ago, and is taken since a "
            "1.0.1, which is taken for a fix, cannot do without it",
            "package-age: packages/ts/pnpm-lock.yaml: c 1.1.0 was published 3.0 days ago, and is taken since b "
            "1.1.0, which is taken for a fix, cannot do without it",
            "::error file=packages/ts/pnpm-lock.yaml::package-age: d 2.0.0 was published 4.0 days ago, and a "
            "release waits 7 days",
            "package-age: packages/ts/pnpm-lock.yaml gains 4 versions, 1 of which fail"])
        self.assertEqual(failed, 1)

    def fix_bringing(self, required: str, releases: dict, base: str = "1.0.0", manifest: dict | None = None):
        """What is said where a fix of a, resolved to b 1.1.0, requires b
        within `required`, b has `releases`, and the base holds b `base`."""
        new = self.snapshot_lock(("a", "1.0.1"), ("b", "1.1.0"), edges={("a", "1.0.1"): [("b", "1.1.0")]})
        return self.check(pnpm_lock(("a", "1.0.0"), ("b", base)), new, {
            **dict([self.npm("a", {"1.0.1": ago(days=1)},
                             {"1.0.1": manifest or {"dependencies": {"b": required}}}),
                    self.npm("b", {"1.1.0": ago(days=2), **releases})]),
            (OSV, "a", "1.0.0", None): {"vulns": [{"id": "GHSA-a"}]}, (OSV, "a", "1.0.1", None): {},
            (OSV, "b", base, None): {}, (OSV, "b", "1.1.0", None): {}}, path="packages/ts/pnpm-lock.yaml")

    def resolving(self, key: str, name: str, required: str):
        """What is said where a fix of a requires `required` under `key`,
        and the lockfile resolves `key` to the young `name` 1.1.0."""
        new = self.snapshot_lock(("a", "1.0.1"), (name, "1.1.0"),
                                 edges={("a", "1.0.1"): [(key, f"{name}@1.1.0" if key != name else "1.1.0")]})
        return self.check(pnpm_lock(("a", "1.0.0")), new, {
            **dict([self.npm("a", {"1.0.1": ago(days=1)}, {"1.0.1": {"dependencies": {key: required}}}),
                    self.npm(name, {"1.1.0": ago(days=2)})]),
            (OSV, "a", "1.0.0", None): {"vulns": [{"id": "GHSA-a"}]}, (OSV, "a", "1.0.1", None): {}},
                          path="packages/ts/pnpm-lock.yaml")

    def test_a_package_resolved_under_a_name_the_fix_requires_another_as_waits(self):
        for required in ["^1.1", "npm:b@^1.1", "npm:b"]:
            with self.subTest(required=required):
                lines, failed = self.resolving("b", "evil", required)
                self.assertEqual(failed, 1, lines)
                self.assertTrue(lines[1].endswith("; no fix takes it, since a 1.0.1 requires another package as b, "
                                                  "not evil"), lines[1])

    def test_an_alias_of_the_package_resolved_is_taken_through_as_its_range_allows(self):
        lines, failed = self.resolving("b", "real", "npm:real@^1.1")
        self.assertEqual(failed, 0, lines)
        self.assertIn("real 1.1.0 was published 2.0 days ago, and is taken since a 1.0.1", lines[1])

    def test_a_young_version_a_fix_resolves_to_waits_where_an_older_one_would_do(self):
        for required, releases, base, reason in [
                ("^1.0.0", {"1.0.0": ago(days=90)}, "1.0.0", "b 1.0.0 of the base is within ^1.0.0 already"),
                ("^1.0.5", {"1.0.0": ago(days=90), "1.0.6": ago(days=30)}, "1.0.0",
                 "b 1.0.6, old enough, is within ^1.0.5"),
                ("~1.0.5", {"1.0.0": ago(days=90)}, "1.0.0", "it is not within ~1.0.5, which a 1.0.1 requires"),
                ("latest", {"1.0.0": ago(days=90)}, "1.0.0",
                 "latest, which a 1.0.1 requires, cannot be read: 'latest' is no version of a range")]:
            with self.subTest(required=required):
                lines, failed = self.fix_bringing(required, releases, base)
                self.assertEqual(failed, 1, lines)
                self.assertEqual(lines[1], "::error file=packages/ts/pnpm-lock.yaml::package-age: b 1.1.0 was "
                                           "published 2.0 days ago, and a release waits 7 days; no fix takes it, "
                                           f"since {reason}")

    def test_a_young_version_a_fix_cannot_do_without_is_taken_where_no_older_one_would_do(self):
        lines, failed = self.fix_bringing("^1.1.0", {"1.0.0": ago(days=90), "1.1.1": ago(days=1)})
        self.assertEqual(failed, 0, lines)
        self.assertIn("b 1.1.0 was published 2.0 days ago, and is taken since a 1.0.1", lines[1])

    def test_an_optional_peer_or_a_development_dependency_of_a_fix_takes_nothing_through(self):
        for manifest in [{"peerDependencies": {"b": "^1.1.0"}, "peerDependenciesMeta": {"b": {"optional": True}}},
                         {"devDependencies": {"b": "^1.1.0"}}]:
            with self.subTest(manifest=manifest):
                lines, failed = self.fix_bringing("", {}, manifest=manifest)
                self.assertEqual(failed, 1, lines)
                self.assertIn("no fix takes it, since a 1.0.1 does not require it", lines[1])

    def test_a_version_the_fix_does_not_resolve_to_waits_whatever_the_fix_requires(self):
        new = self.snapshot_lock(("a", "1.0.1"), ("b", "1.1.0"), edges={("a", "1.0.1"): []})
        lines, failed = self.check(pnpm_lock(("a", "1.0.0"), ("b", "1.0.0")), new, {
            **dict([self.npm("a", {"1.0.1": ago(days=1)}, {"1.0.1": {"dependencies": {"b": "^1.1.0"}}}),
                    self.npm("b", {"1.1.0": ago(days=2)})]),
            (OSV, "a", "1.0.0", None): {"vulns": [{"id": "GHSA-a"}]}, (OSV, "a", "1.0.1", None): {},
            (OSV, "b", "1.0.0", None): {}, (OSV, "b", "1.1.0", None): {}}, path="packages/ts/pnpm-lock.yaml")
        self.assertEqual(failed, 1, lines)
        self.assertTrue(lines[1].endswith("a release waits 7 days"), lines[1])

    def test_a_crate_a_fix_cannot_do_without_is_read_from_the_cargo_lock_and_crates_io(self):
        old = cargo_lock(("a", "1.0.0", REGISTRY), ("b", "1.0.0", REGISTRY))
        new = cargo_lock(("a", "1.0.1", REGISTRY), ("b", "1.1.0", REGISTRY)).replace(
            'name = "a"\nversion = "1.0.1"\n', 'name = "a"\nversion = "1.0.1"\ndependencies = ["b"]\n')
        for yanked, failed_count in [(True, 0), (False, 1)]:
            with self.subTest(yanked=yanked):
                lines, failed = self.check(old, new, {
                    **dict([crate("a", "1.0.1", days=1), crate("b", "1.1.0", days=1)]),
                    f"{CRATE}a/1.0.1/dependencies": {"dependencies": [{"crate_id": "b", "kind": "normal",
                                                                       "req": "^1.0.5"}]},
                    f"{CRATE}b": {"versions": [{"num": "1.0.6", "created_at": ago(days=30), "yanked": yanked},
                                               {"num": "1.1.0", "created_at": ago(days=1), "yanked": False}]},
                    (OSV, "a", "1.0.0", None): {"vulns": [{"id": "RUSTSEC-2026-0001"}]},
                    (OSV, "a", "1.0.1", None): {}, (OSV, "b", "1.0.0", None): {}, (OSV, "b", "1.1.0", None): {}})
                self.assertEqual(failed, failed_count, lines)

    def test_a_fix_whose_requirement_cannot_be_asked_takes_nothing_through_and_says_so(self):
        old = cargo_lock(("a", "1.0.0", REGISTRY), ("b", "1.0.0", REGISTRY))
        new = cargo_lock(("a", "1.0.1", REGISTRY), ("b", "1.1.0", REGISTRY)).replace(
            'name = "a"\nversion = "1.0.1"\n', 'name = "a"\nversion = "1.0.1"\ndependencies = ["b"]\n')
        lines, failed = self.check(old, new, {
            **dict([crate("a", "1.0.1", days=1), crate("b", "1.1.0", days=1)]),
            (OSV, "a", "1.0.0", None): {"vulns": [{"id": "RUSTSEC-2026-0001"}]},
            (OSV, "a", "1.0.1", None): {}, (OSV, "b", "1.0.0", None): {}, (OSV, "b", "1.1.0", None): {}})
        self.assertEqual(failed, 1)
        self.assertIn("no fix takes it, since what a 1.0.1 requires of it could not be asked: crates.io did not "
                      f"answer {CRATE}a/1.0.1/dependencies", lines[1])

    def test_a_kind_with_no_graph_read_here_takes_nothing_through_a_fix(self):
        lock = '{"packages": [{"name": "v/a", "version": "%s"}, {"name": "v/b", "version": "%s"}]}'
        lines, failed = self.check(lock % ("1.0.0", "1.0.0"), lock % ("1.0.1", "1.1.0"),
                                   {"https://repo.packagist.org/p2/v/a.json": {"packages": {"v/a": [
                                       {"version": "1.0.1", "time": ago(days=2)}]}},
                                    "https://repo.packagist.org/p2/v/b.json": {"packages": {"v/b": [
                                        {"version": "1.1.0", "time": ago(days=2)}]}},
                                    (OSV, "v/a", "1.0.0", None): {"vulns": [{"id": "GHSA-x"}]},
                                    (OSV, "v/a", "1.0.1", None): {}, (OSV, "v/b", "1.0.0", None): {},
                                    (OSV, "v/b", "1.1.0", None): {}, f"{PACKAGIST}v/a": {"advisories": []},
                                    f"{PACKAGIST}v/b": {"advisories": []}}, path="composer.lock")
        self.assertEqual(failed, 1, lines)

    def test_what_a_fix_resolves_to_that_is_not_young_is_asked_nothing(self):
        new = self.snapshot_lock(("a", "1.0.1"), ("b", "1.0.0"), ("d", "2.0.0"),
                                 edges={("a", "1.0.1"): [("b", "1.0.0")]})
        lines, failed = self.check(pnpm_lock(("a", "1.0.0"), ("b", "1.0.0")), new, {
            **dict([self.npm("a", {"1.0.1": ago(days=1)}), self.npm("d", {"2.0.0": ago(days=2)})]),
            (OSV, "a", "1.0.0", None): {"vulns": [{"id": "GHSA-a"}]}, (OSV, "a", "1.0.1", None): {}},
                                   path="packages/ts/pnpm-lock.yaml")
        self.assertEqual(failed, 1, lines)
        self.assertTrue(lines[1].endswith("a release waits 7 days"), lines[1])

    def test_a_fix_alone_asks_for_nothing_it_requires(self):
        self.check(cargo_lock(("a", "1.0.0", REGISTRY)), cargo_lock(("a", "1.0.1", REGISTRY)),
                   {**dict([crate("a", "1.0.1", days=1)]),
                    (OSV, "a", "1.0.0", None): {"vulns": [{"id": "RUSTSEC-2026-0001"}]},
                    (OSV, "a", "1.0.1", None): {}})
        self.assertNotIn(f"{CRATE}a/1.0.1/dependencies", [url for url, _ in self.network.asked])
