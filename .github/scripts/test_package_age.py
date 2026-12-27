"""The versions a change adds to each kind of lockfile, how old the
registries say they are, and what package-age.py says of them, with the
network and git each replaced by the test's own:
python3 -m unittest discover .github/scripts"""
import contextlib
import datetime
import http.server
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import threading
import unittest
import warnings

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
age = __import__("package-age")

NOW = datetime.datetime(2026, 12, 22, 12, tzinfo=datetime.UTC)
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def ago(**passed: float) -> str:
    return (NOW - datetime.timedelta(**passed)).isoformat()


def cargo_lock(*packages: tuple) -> str:
    return "version = 4\n" + "".join(
        f'\n[[package]]\nname = "{name}"\nversion = "{version}"\n' + (f'source = "{source[0]}"\n' if source else "")
        for name, version, *source in packages)


class Lockfiles(unittest.TestCase):
    def test_each_kind_is_found_wherever_it_lies_and_nothing_else(self):
        paths = ["b/Cargo.lock", "Cargo.lock", "a/pnpm-lock.yaml", "x/package-lock.json", "p/composer.lock",
                 "py/uv.lock", "g/go.sum", "go.sum", "j/gradle/verification-metadata.xml", "README.md", "src/lock.rs", "Cargo.toml", "a/go.summary", ""]
        self.assertEqual(age.lockfiles(paths), ["Cargo.lock", "a/pnpm-lock.yaml", "b/Cargo.lock", "g/go.sum",
                                                "go.sum", "j/gradle/verification-metadata.xml", "p/composer.lock", "py/uv.lock", "x/package-lock.json"])

    def test_a_vector_named_as_a_lockfile_is_none(self):
        self.assertEqual(age.lockfiles(["vectors/config/Cargo.lock", "vectors/yarn.lock", "x/vectors/Cargo.lock"]),
                         ["x/vectors/Cargo.lock"])

    def test_a_lockfile_of_a_kind_no_reader_knows_is_refused_by_its_path(self):
        for path in ["web/yarn.lock", "bun.lockb", "a/npm-shrinkwrap-lock.json", "deno-lock.yaml", "Gemfile.lock"]:
            with self.subTest(path=path):
                with self.assertRaisesRegex(ValueError, f"no reader here knows {re.escape(path)}; add one to "
                                                        r"\.github/scripts/package-age\.py"):
                    age.lockfiles(["Cargo.lock", path])

    def test_every_lockfile_the_repository_tracks_is_read(self):
        tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
        found = age.lockfiles(tracked.splitlines())
        self.assertLessEqual({"Cargo.lock", "fuzz/Cargo.lock", "bindings/php/Cargo.lock", "packages/ts/pnpm-lock.yaml",
                              "bindings/php/tests/composer.lock", "packages/python/uv.lock", "packages/go/go.sum",
                              ".github/workerd/package-lock.json",
                              "packages/jvm/gradle/verification-metadata.xml"}, set(found))
        for path in found:
            with self.subTest(path=path):
                self.assertTrue(age.read(path, (ROOT / path).read_text()))


class Readers(unittest.TestCase):
    def test_cargo_takes_what_crates_io_serves_and_no_crate_of_the_workspace_or_of_git(self):
        text = cargo_lock(("serde", "1.0.1", REGISTRY), ("serde", "0.9.0+wasi", REGISTRY), ("own", "0.1.0"),
                          ("forked", "2.0.0", "git+https://example.com/forked#abc"),
                          ("other", "3.0.0", "registry+https://example.com/index"))
        self.assertEqual(age.cargo(text), {("serde", "1.0.1"), ("serde", "0.9.0+wasi")})
        self.assertEqual(age.cargo("version = 4\n"), set())

    def test_pnpm_takes_the_keys_of_every_packages_section_and_of_no_other(self):
        text = ("---\nlockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n      a:\n"
                "        specifier: 1.0.0\n        version: 1.0.0\n\npackages:\n\n  '@scope/exe.x64@12.29.0':\n"
                "    resolution: {integrity: sha512-x}\n    cpu: [x64]\n\n  plain@1.2.3-beta.1:\n"
                "    resolution: {integrity: sha512-y}\n  \n\nsnapshots:\n\n  ignored@9.9.9(peer@1.0.0):\n"
                "    dependencies:\n      plain: 1.2.3\n---\nlockfileVersion: '9.0'\n\npackages:\n\n"
                '  "double@2.0.0":\n    resolution: {integrity: sha512-z}\n\nsnapshots:\n\n  other@8.8.8: {}\n')
        self.assertEqual(age.pnpm(text), {("@scope/exe.x64", "12.29.0"), ("plain", "1.2.3-beta.1"),
                                          ("double", "2.0.0")})
        self.assertEqual(age.pnpm("lockfileVersion: '9.0'\n"), set())
        self.assertEqual(age.pnpm("packages:\n\nsnapshots:\n\n  a@1.0.0: {}\n"), set())

    def test_pnpm_refuses_a_key_that_is_no_name_and_version(self):
        for key in ["a@https://example.com/a.tgz", "'a@1.0.0\"", "a@file:../a", "a", "@1.0.0", "a@1.0.0(b@1.0.0)",
                    "a@1.0.0: {}", "'@s/a/b@1.0.0'", "a@"]:
            with self.subTest(key=key):
                with self.assertRaisesRegex(ValueError, "is no `<name>@<version>:` of pnpm-lock.yaml's packages"):
                    age.pnpm(f"packages:\n\n  {key}:\n    resolution: {{}}\n")

    def test_npm_takes_what_the_registry_resolved_by_its_own_name(self):
        text = json.dumps({"lockfileVersion": 3, "packages": {
            "": {"name": "root", "version": "0.0.0"},
            "node_modules/a": {"version": "1.0.0", "resolved": "https://registry.npmjs.org/a/-/a-1.0.0.tgz"},
            "node_modules/a/node_modules/@s/b": {"version": "2.0.0",
                                                 "resolved": "https://registry.npmjs.org/@s/b/-/b-2.0.0.tgz"},
            "node_modules/alias": {"name": "real", "version": "3.0.0",
                                   "resolved": "https://registry.npmjs.org/real/-/real-3.0.0.tgz"},
            "node_modules/linked": {"resolved": "packages/linked", "link": True},
            "node_modules/git": {"version": "4.0.0", "resolved": "git+ssh://git@example.com/x.git#abc"},
            "node_modules/bundled": {"version": "5.0.0", "inBundle": True},
            "packages/linked": {"version": "0.0.0"}}})
        self.assertEqual(age.npm(text), {("a", "1.0.0"), ("@s/b", "2.0.0"), ("real", "3.0.0")})
        self.assertEqual(age.npm("{}"), set())

    def test_composer_takes_the_packages_and_the_development_ones_and_no_path_repository(self):
        text = json.dumps({"packages": [{"name": "v/a", "version": "v1.2.3", "dist": {"type": "zip"}},
                                        {"name": "v/local", "version": "dev-main", "dist": {"type": "path"}},
                                        {"name": "v/source", "version": "2.0.0", "dist": None}],
                           "packages-dev": [{"name": "v/dev", "version": "3.0.0", "dist": {"type": "zip"}}]})
        self.assertEqual(age.composer(text), {("v/a", "v1.2.3"), ("v/source", "2.0.0"), ("v/dev", "3.0.0")})
        self.assertEqual(age.composer("{}"), set())
        self.assertEqual(age.composer('{"packages": [{"name": "v/a", "version": "1"}]}'), {("v/a", "1")})
        self.assertEqual(age.composer('{"packages-dev": [{"name": "v/a", "version": "1"}]}'), {("v/a", "1")})

    def test_uv_takes_what_pypi_serves_and_no_package_of_the_project(self):
        text = ('version = 1\n\n[[package]]\nname = "a"\nversion = "1.0.0"\n'
                'source = { registry = "https://pypi.org/simple" }\n\n[[package]]\nname = "own"\nversion = "0.0.0"\n'
                'source = { editable = "own" }\n\n[[package]]\nname = "elsewhere"\nversion = "2.0.0"\n'
                'source = { registry = "https://example.com/simple" }\n\n[[package]]\nname = "bare"\n'
                'version = "3.0.0"\n')
        self.assertEqual(age.uv(text), {("a", "1.0.0")})
        self.assertEqual(age.uv("version = 1\n"), set())

    def test_go_takes_each_module_once_for_its_two_lines(self):
        text = ("example.com/A/b v1.2.0 h1:x=\nexample.com/A/b v1.2.0/go.mod h1:y=\n\n"
                "example.com/c v0.1.0/go.mod h1:z=\n")
        self.assertEqual(age.go(text), {("example.com/A/b", "v1.2.0"), ("example.com/c", "v0.1.0")})
        self.assertEqual(age.go(""), set())
        for line in ["example.com/c v0.1.0", "example.com/c v0.1.0 h1:z= more"]:
            with self.subTest(line=line):
                with self.assertRaisesRegex(ValueError, "is no `<module> <version> <hash>` of go.sum"):
                    age.go(line + "\n")

    def test_gradle_takes_each_component_a_jar_is_listed_of(self):
        def component(name: str, *files: str) -> str:
            return (f'<component group="org.a" name="{name}" version="1.2.0">'
                    + "".join(f'<artifact name="{name}-1.2.0.{file}">\n<sha256 value="x"/>\n</artifact>'
                              for file in files) + "</component>\n")
        text = ("<verification-metadata>\n" + component("b", "jar", "pom") + component("parent", "pom")
                + component("c", "module", "jar") + "</verification-metadata>\n")
        self.assertEqual(age.gradle(text), {("org.a:b", "1.2.0"), ("org.a:c", "1.2.0")})
        with self.assertRaisesRegex(ValueError, "it is no verification metadata"):
            age.gradle("<project/>")

    def test_a_lockfile_is_read_by_its_name_and_one_that_cannot_be_is_named(self):
        self.assertEqual(age.read("a/b/Cargo.lock", cargo_lock(("x", "1.0.0", REGISTRY))), {("x", "1.0.0")})
        self.assertEqual(age.read("go.sum", "m v1.0.0 h1:x=\n"), {("m", "v1.0.0")})
        for path, text in [("Cargo.lock", "not = toml ="), ("a/composer.lock", "[]"), ("composer.lock", "not json"),
                           ("Cargo.lock", '[[package]]\nname = "x"\nsource = "' + REGISTRY + '"\n'),
                           ("package-lock.json", '{"packages": {"node_modules/a": 1}}'),
                           ("composer.lock", '{"packages": 5}'),
                           ("uv.lock", '[[package]]\nname = "x"\nversion = "1"\nsource = "text"\n')]:
            with self.subTest(path=path, text=text):
                with self.assertRaisesRegex(ValueError, f"^{re.escape(path)} cannot be read: "):
                    age.read(path, text)

    def test_each_kind_names_the_ecosystem_osv_knows_it_by(self):
        self.assertEqual({name: ecosystem for name, (_, ecosystem) in age.KINDS.items()},
                         {"Cargo.lock": "crates.io", "pnpm-lock.yaml": "npm", "package-lock.json": "npm",
                          "composer.lock": "Packagist", "uv.lock": "PyPI", "go.sum": "Go",
                          "verification-metadata.xml": "Maven"})


class Added(unittest.TestCase):
    def test_what_the_new_lockfile_holds_and_the_old_does_not_is_added_with_the_versions_it_follows(self):
        old = cargo_lock(("a", "1.0.0", REGISTRY), ("b", "1.0.0", REGISTRY), ("b", "0.9.0", REGISTRY),
                         ("gone", "1.0.0", REGISTRY), ("c", "5.0.0", REGISTRY))
        new = cargo_lock(("a", "1.0.0", REGISTRY), ("b", "1.0.1", REGISTRY), ("b", "0.9.0", REGISTRY),
                         ("new", "0.1.0", REGISTRY), ("c", "5.0.0", REGISTRY), ("a", "2.0.0", REGISTRY))
        self.assertEqual(age.added("Cargo.lock", old, new),
                         ([("a", "2.0.0"), ("b", "1.0.1"), ("new", "0.1.0")],
                          {"a": ["1.0.0"], "b": ["0.9.0", "1.0.0"], "new": []}))

    def test_a_lockfile_that_adds_nothing_adds_nothing(self):
        text = cargo_lock(("a", "1.0.0", REGISTRY))
        self.assertEqual(age.added("Cargo.lock", text, text), ([], {}))
        self.assertEqual(age.added("Cargo.lock", text, cargo_lock()), ([], {}))

    def test_a_new_lockfile_adds_all_it_holds(self):
        self.assertEqual(age.added("x/go.sum", None, "m v1.0.0 h1:x=\n"), ([("m", "v1.0.0")], {"m": []}))
        # An empty old lockfile is one that held nothing, and is still read.
        with self.assertRaisesRegex(ValueError, "composer.lock cannot be read"):
            age.added("composer.lock", "", '{"packages": []}')


class Age(unittest.TestCase):
    def test_a_release_is_young_until_the_seventh_day_is_over(self):
        self.assertEqual(age.DAYS, 7)
        day = datetime.timedelta(days=1)
        second = datetime.timedelta(seconds=1)
        self.assertTrue(age.young(NOW - 7 * day + second, NOW))
        self.assertFalse(age.young(NOW - 7 * day, NOW))
        self.assertFalse(age.young(NOW - 7 * day - second, NOW))
        self.assertTrue(age.young(NOW, NOW))
        # A release dated after now, by a clock that runs ahead, is young.
        self.assertTrue(age.young(NOW + day, NOW))
        self.assertFalse(age.young(NOW - 400 * day, NOW))

    def test_the_days_are_dependabot_s_cooldown_in_every_ecosystem(self):
        text = (ROOT / ".github/dependabot.yml").read_text()
        waits = re.findall(r"^ +default-days: (\d+)$", text, re.M)
        self.assertGreater(len(waits), 3)
        self.assertEqual(set(waits), {str(age.DAYS)})

    def test_an_age_is_said_in_days_to_a_tenth(self):
        self.assertEqual(age.aged(NOW - datetime.timedelta(days=2, hours=12), NOW), "2.5 days")
        self.assertEqual(age.aged(NOW - datetime.timedelta(hours=6), NOW), "0.2 days")
        self.assertEqual(age.aged(NOW, NOW), "0.0 days")

    def test_a_registry_s_time_is_read_with_its_zone_and_as_utc_without_one(self):
        expected = datetime.datetime(2026, 12, 20, 10, 30, 5, tzinfo=datetime.UTC)
        for text in ["2026-12-20T10:30:05Z", "2026-12-20T10:30:05+00:00", "2026-12-20T12:30:05+02:00",
                     "2026-12-20T10:30:05"]:
            with self.subTest(text=text):
                self.assertEqual(age.moment(text), expected)
        self.assertEqual(age.moment("2026-12-20T10:30:05.250000Z"),
                         expected + datetime.timedelta(milliseconds=250))
        for wrong in ["", "yesterday", None, 5, "__unset"]:
            with self.subTest(wrong=wrong):
                with self.assertRaises(ValueError):
                    age.moment(wrong)
        with self.assertRaisesRegex(ValueError, "None is no time"):
            age.moment(None)


class Then(list):
    """What an address answers call after call, the last from then on."""


class Network:
    """What stands for the network: each address answers what the test set,
    an error where it set one, a 404 where it set nothing, and every call
    is kept."""

    def __init__(self, answers: dict):
        self.answers, self.asked, self.waited = answers, [], []

    def ask(self, url: str, body: dict | None = None) -> object:
        self.asked.append((url, body))
        key = url if body is None else (url, body["package"]["name"], body["version"], body.get("page_token"))
        answer = self.answers.get(key, OSError("HTTP Error 404: Not Found"))
        if isinstance(answer, Then):
            answer = answer.pop(0) if len(answer) > 1 else answer[0]
        if isinstance(answer, Exception):
            raise answer
        return answer

    def registry(self) -> "age.Registry":
        return age.Registry(self.ask, self.waited.append)


OSV = "https://api.osv.dev/v1/query"
PACKAGIST = "https://packagist.org/api/security-advisories/?packages%5B%5D="


def held(name: str, *advisories: tuple) -> dict:
    """What Packagist answers of the advisories of `name`, each the versions
    it affects and the ids its sources give it."""
    return {"advisories": {name: [{"advisoryId": "PKSA-1", "affectedVersions": versions,
                                   "sources": [{"name": "GitHub", "remoteId": remote} for remote in ids]}
                                  for versions, *ids in advisories]}}

CRATE = "https://crates.io/api/v1/crates/"


class Registries(unittest.TestCase):
    def test_each_registry_is_asked_at_its_own_address_for_the_time_of_a_version(self):
        day = "2026-12-20T10:00:00+00:00"
        other = "2020-01-01T00:00:00+00:00"
        expected = datetime.datetime(2026, 12, 20, 10, tzinfo=datetime.UTC)
        for ecosystem, name, version, url, answer in [
                ("crates.io", "serde", "1.0.1+b", f"{CRATE}serde/1.0.1%2Bb", {"version": {"created_at": day}}),
                ("npm", "@s/b", "2.0.0", "https://registry.npmjs.org/@s%2Fb", {"time": {"1.0.0": other, "2.0.0": day}}),
                ("npm", "plain", "2.0.0", "https://registry.npmjs.org/plain", {"time": {"2.0.0": day}}),
                ("Packagist", "v/a", "v1.2.3", "https://repo.packagist.org/p2/v/a.json",
                 {"packages": {"v/a": [{"version": "v1.2.4", "time": other}, {"version": "v1.2.3", "time": day},
                                       {"version": "v1.2.2", "time": other}]}}),
                ("PyPI", "a", "1.0.0", "https://pypi.org/pypi/a/1.0.0/json",
                 {"urls": [{"upload_time_iso_8601": "2026-12-20T11:00:00Z"}, {"upload_time_iso_8601": day}]}),
                ("Go", "example.com/Az/b", "v1.2.0-RC", "https://proxy.golang.org/example.com/!az/b/@v/v1.2.0-!r!c.info",
                 {"Time": "2026-12-20T10:00:00Z"}),
                ("Maven", "org.a:b", "1.2.0",
                 "https://api.deps.dev/v3/systems/maven/packages/org.a%3Ab/versions/1.2.0", {"publishedAt": day})]:
            with self.subTest(ecosystem=ecosystem, name=name):
                network = Network({url: answer})
                self.assertEqual(network.registry().published(ecosystem, name, version), expected)
                self.assertEqual(network.asked, [(url, None)])

    def test_a_packagist_release_that_names_no_time_has_that_of_the_one_before_it(self):
        url = "https://repo.packagist.org/p2/v/a.json"
        network = Network({url: {"packages": {"v/a": [{"version": "2.0.0", "time": "2026-12-20T10:00:00+00:00"},
                                                      {"version": "1.0.0"}]}}})
        self.assertEqual(network.registry().published("Packagist", "v/a", "1.0.0"),
                         datetime.datetime(2026, 12, 20, 10, tzinfo=datetime.UTC))

    def test_an_answer_without_the_time_is_no_answer(self):
        for ecosystem, name, version, url, answer in [
                ("crates.io", "a", "1.0.0", f"{CRATE}a/1.0.0", {"errors": [{"detail": "not found"}]}),
                ("crates.io", "a", "1.0.0", f"{CRATE}a/1.0.0", {"version": {"created_at": None}}),
                ("crates.io", "a", "1.0.0", f"{CRATE}a/1.0.0", []),
                ("npm", "a", "1.0.0", "https://registry.npmjs.org/a", {"time": {"0.9.0": "2020-01-01T00:00:00Z"}}),
                ("npm", "a", "1.0.0", "https://registry.npmjs.org/a", {"time": {"1.0.0": "soon"}}),
                ("Packagist", "v/a", "1.0.0", "https://repo.packagist.org/p2/v/a.json",
                 {"packages": {"v/a": [{"version": "2.0.0", "time": "2020-01-01T00:00:00Z"}]}}),
                ("Packagist", "v/a", "1.0.0", "https://repo.packagist.org/p2/v/a.json",
                 {"packages": {"v/a": [{"version": "1.0.0"}]}}),
                ("Packagist", "v/a", "1.0.0", "https://repo.packagist.org/p2/v/a.json", {"packages": {"v/b": []}}),
                ("Packagist", "v/a", "1.0.0", "https://repo.packagist.org/p2/v/a.json",
                 {"packages": {"v/a": ["text"]}}),
                ("PyPI", "a", "1.0.0", "https://pypi.org/pypi/a/1.0.0/json", {"urls": []}),
                ("PyPI", "a", "1.0.0", "https://pypi.org/pypi/a/1.0.0/json", {"urls": [{}]}),
                ("Go", "m", "v1.0.0", "https://proxy.golang.org/m/@v/v1.0.0.info", {"Version": "v1.0.0"}),
                ("Maven", "g:a", "1.0.0",
                 "https://api.deps.dev/v3/systems/maven/packages/g%3Aa/versions/1.0.0", {"isDefault": True}),
                ("Hex", "a", "1.0.0", "https://example.com", {})]:
            with self.subTest(ecosystem=ecosystem, answer=answer):
                registry = Network({url: answer}).registry()
                with self.assertRaisesRegex(age.Unanswered,
                                            f"^{re.escape(ecosystem)} names no time {name} {version} was published at: "):
                    registry.published(ecosystem, name, version)

    def test_an_answer_of_another_kind_of_json_than_was_asked_for_is_refused_as_what_it_is(self):
        self.assertEqual(age.member({"time": 5}, "time"), 5)
        self.assertEqual(age.listed([1, 2]), [1, 2])
        for wrong in [[], "time", None]:
            with self.subTest(wrong=wrong):
                with self.assertRaisesRegex(TypeError, f"^{re.escape(repr(wrong))} is no object$"):
                    age.member(wrong, "time")
        for wrong in [{}, "urls", None]:
            with self.subTest(wrong=wrong):
                with self.assertRaisesRegex(TypeError, f"^{re.escape(repr(wrong))} is no array$"):
                    age.listed(wrong)
        registry = Network({"https://pypi.org/pypi/a/1.0.0/json": {"urls": "none"}}).registry()
        with self.assertRaisesRegex(age.Unanswered, r"published at: TypeError\(\"'none' is no array\"\)$"):
            registry.published("PyPI", "a", "1.0.0")

    def test_an_address_is_asked_once_in_a_run(self):
        network = Network({"https://registry.npmjs.org/a": {"time": {"1.0.0": "2020-01-01T00:00:00Z",
                                                                     "2.0.0": "2021-01-01T00:00:00Z"}}})
        registry = network.registry()
        registry.published("npm", "a", "1.0.0")
        registry.published("npm", "a", "2.0.0")
        registry.published("npm", "a", "1.0.0")
        self.assertEqual(len(network.asked), 1)
        self.assertEqual(network.waited, [])

    def test_crates_io_is_asked_once_a_second_and_what_was_answered_is_not_waited_for_again(self):
        network = Network({f"{CRATE}a/1.0.0": {"version": {"created_at": "2020-01-01T00:00:00Z"}},
                           f"{CRATE}b/1.0.0": {"version": {"created_at": "2020-01-01T00:00:00Z"}}})
        registry = network.registry()
        registry.published("crates.io", "a", "1.0.0")
        registry.published("crates.io", "b", "1.0.0")
        registry.published("crates.io", "a", "1.0.0")
        self.assertEqual(network.waited, [1, 1])
        self.assertEqual(len(network.asked), 2)

    def test_an_address_that_fails_is_asked_three_times_with_a_wait_between_and_then_named(self):
        self.assertEqual(age.TRIES, 3)
        url = "https://registry.npmjs.org/a"
        network = Network({url: Then([OSError("refused"), ValueError("no JSON"),
                                      {"time": {"1.0.0": "2020-01-01T00:00:00Z"}}])})
        network.registry().published("npm", "a", "1.0.0")
        self.assertEqual((len(network.asked), network.waited), (3, [1, 1]))
        network = Network({url: Then([OSError("refused"), OSError("timed out")])})
        registry = network.registry()
        with self.assertRaisesRegex(age.Unanswered, "^registry.npmjs.org did not answer "
                                                    "https://registry.npmjs.org/a: timed out$"):
            registry.answer(url)
        self.assertEqual((len(network.asked), network.waited), (3, [1, 1]))
        # A failure is not kept as an answer.
        with self.assertRaises(age.Unanswered):
            registry.answer(url)
        self.assertEqual(len(network.asked), 6)
        network = Network({f"{CRATE}a/1.0.0": OSError("refused")})
        registry = network.registry()
        with self.assertRaises(age.Unanswered):
            registry.published("crates.io", "a", "1.0.0")
        self.assertEqual(network.waited, [1, 1, 1])

    def test_an_error_that_is_not_the_network_s_is_not_swallowed(self):
        url = "https://registry.npmjs.org/a"
        registry = Network({url: RuntimeError("a bug")}).registry()
        with self.assertRaises(RuntimeError):
            registry.answer(url)

    def test_osv_is_asked_for_a_version_s_advisories_page_after_page(self):
        network = Network({(OSV, "a", "1.0.0", None): {"vulns": [{"id": "GHSA-1"}, {"id": "RUSTSEC-2"}],
                                                       "next_page_token": "more"},
                           (OSV, "a", "1.0.0", "more"): {"vulns": [{"id": "GHSA-3"}]},
                           (OSV, "a", "2.0.0", None): {}})
        registry = network.registry()
        self.assertEqual(registry.advisories("crates.io", "a", "1.0.0"), {"GHSA-1", "RUSTSEC-2", "GHSA-3"})
        self.assertEqual(network.asked, [
            (OSV, {"version": "1.0.0", "package": {"name": "a", "ecosystem": "crates.io"}}),
            (OSV, {"version": "1.0.0", "package": {"name": "a", "ecosystem": "crates.io"}, "page_token": "more"})])
        self.assertEqual(registry.advisories("crates.io", "a", "2.0.0"), set())
        self.assertEqual(registry.advisories("crates.io", "a", "1.0.0"), {"GHSA-1", "RUSTSEC-2", "GHSA-3"})
        self.assertEqual(len(network.asked), 3)
        self.assertEqual(network.waited, [])

    def test_an_answer_of_osv_s_that_cannot_be_read_or_does_not_come_is_no_answer(self):
        for answer in [[], {"vulns": [{}]}, {"vulns": ["text"]}, {"vulns": 5}]:
            with self.subTest(answer=answer):
                registry = Network({(OSV, "a", "1.0.0", None): answer}).registry()
                with self.assertRaisesRegex(age.Unanswered, "^OSV's answer for a 1.0.0 cannot be read: "):
                    registry.advisories("npm", "a", "1.0.0")
        registry = Network({}).registry()
        with self.assertRaisesRegex(age.Unanswered, "^api.osv.dev did not answer "):
            registry.advisories("npm", "a", "1.0.0")

    def test_packagist_is_asked_beside_osv_for_a_composer_package_alone(self):
        network = Network({(OSV, "v/a", "1.0.0", None): {"vulns": [{"id": "GHSA-1"}]},
                           (OSV, "a", "1.0.0", None): {},
                           f"{PACKAGIST}v/a": held("v/a", ("<1.0.1", "GHSA-1", "v/a/2.yaml"), ("<1.0.0", "GHSA-3"))})
        registry = network.registry()
        self.assertEqual(registry.advisories("Packagist", "v/a", "1.0.0"), {"GHSA-1", "v/a/2.yaml"})
        self.assertEqual(network.asked[1], (f"{PACKAGIST}v/a", None))
        self.assertEqual(registry.advisories("npm", "a", "1.0.0"), set())
        self.assertEqual(len(network.asked), 3)

    def test_a_package_packagist_holds_no_advisory_of_has_osv_s_alone(self):
        registry = Network({(OSV, "v/a", "dev-main", None): {}, f"{PACKAGIST}v/a": {"advisories": []}}).registry()
        self.assertEqual(registry.advisories("Packagist", "v/a", "dev-main"), set())

    def test_an_answer_of_packagist_s_that_cannot_be_read_or_does_not_come_is_no_answer(self):
        for answer in [[], {}, {"advisories": {}}, {"advisories": {"v/b": []}}, {"advisories": {"v/a": ["text"]}},
                       {"advisories": {"v/a": [{"affectedVersions": "<2"}]}}, {"advisories": {"v/a": [{"sources": []}]}},
                       {"advisories": {"v/a": [{"affectedVersions": "<2", "sources": [{}]}]}},
                       {"advisories": {"v/a": [{"affectedVersions": 2, "sources": []}]}},
                       held("v/a", ("~1.0", "GHSA-1"))]:
            with self.subTest(answer=answer):
                registry = Network({(OSV, "v/a", "1.0.0", None): {}, f"{PACKAGIST}v/a": answer}).registry()
                with self.assertRaisesRegex(age.Unanswered, "^Packagist's advisories for v/a 1.0.0 cannot be read: "):
                    registry.advisories("Packagist", "v/a", "1.0.0")
        registry = Network({(OSV, "v/a", "1.0.0", None): {}}).registry()
        with self.assertRaisesRegex(age.Unanswered, "^packagist.org did not answer "):
            registry.advisories("Packagist", "v/a", "1.0.0")

    def test_a_version_fixes_the_advisories_an_older_one_has_and_it_has_not(self):
        network = Network({(OSV, "a", "1.0.0", None): {"vulns": [{"id": "GHSA-1"}, {"id": "GHSA-kept"}]},
                           (OSV, "a", "0.9.0", None): {"vulns": [{"id": "GHSA-0"}]},
                           (OSV, "a", "1.0.1", None): {"vulns": [{"id": "GHSA-kept"}, {"id": "GHSA-new"}]},
                           (OSV, "a", "3.0.0", None): {"vulns": [{"id": "GHSA-0"}, {"id": "GHSA-1"},
                                                                 {"id": "GHSA-kept"}]}})
        registry = network.registry()
        self.assertEqual(registry.fixed("npm", "a", ["0.9.0", "1.0.0"], "1.0.1"), ["GHSA-0", "GHSA-1"])
        self.assertEqual(registry.fixed("npm", "a", ["1.0.0"], "1.0.1"), ["GHSA-1"])
        self.assertEqual(registry.fixed("npm", "a", ["1.0.0"], "3.0.0"), [])
        self.assertEqual(registry.fixed("npm", "a", ["1.0.1"], "1.0.0"), ["GHSA-new"])

    def test_a_version_that_follows_none_fixes_nothing_and_asks_nothing(self):
        network = Network({})
        self.assertEqual(network.registry().fixed("npm", "a", [], "1.0.0"), [])
        self.assertEqual(network.asked, [])

    def test_a_module_s_path_is_escaped_as_the_proxy_names_it(self):
        self.assertEqual(age.escaped("github.com/Azure/go-AutoRest"), "github.com/!azure/go-!auto!rest")
        self.assertEqual(age.escaped("golang.org/x/sys"), "golang.org/x/sys")
        self.assertEqual(age.escaped("example.com/a b"), "example.com/a%20b")


class Affected(unittest.TestCase):
    """The ranges are written as Packagist's answers write them."""

    def test_a_version_is_affected_within_every_bound_of_any_range(self):
        for constraint, within, without in [
                ("<3.17.0", ["3.16.9", "v3.16.9", "2.99.99.99", "0.1"], ["3.17.0", "3.17", "3.17.0.1", "4.0.0"]),
                ("<=3.15.1", ["3.15.1", "3.15.1.0", "3.15.1-RC1"], ["3.15.2", "3.15.1.1", "3.15.1-p1"]),
                (">1.2.3", ["1.2.4", "1.2.3-patch2"], ["1.2.3", "1.2.3-beta1"]),
                (">=2.0.0,<=3.15.1", ["2.0.0", "3.15.1"], ["1.9.9", "3.15.2"]),
                (">=3.0.0 <3.8.4|<2.72.6", ["3.0.0", "3.8.3", "2.72.5"], ["2.72.6", "2.99.0", "3.8.4"]),
                (">= 3.0 , < 3.8 || = 1.5", ["3.0.0", "3.7.10", "1.5.0"], ["3.8.0", "1.5.1", "1.4.9"]),
                ("1.0.0 - 1.4.2", ["1.0.0", "1.4.2"], ["0.9.9", "1.4.3"]),
                ("==2.1|2.3.0", ["2.1.0", "2.3"], ["2.2.0", "2.1.1", "2.3.1"]),
                (">=4.0.0-beta2,<4.0.0-rc3", ["4.0.0-beta2", "4.0.0-beta10", "4.0.0-RC2"],
                 ["4.0.0-beta1", "4.0.0-alpha3", "4.0.0-RC3", "4.0.0"])]:
            for version in within:
                with self.subTest(constraint=constraint, version=version):
                    self.assertTrue(age.affected(version, constraint))
            for version in without:
                with self.subTest(constraint=constraint, version=version):
                    self.assertFalse(age.affected(version, constraint))

    def test_a_bound_of_a_release_takes_in_what_was_published_ahead_of_it(self):
        # As Composer reads one: `<3.0` ends before 3.0's betas, and `>=3.0`
        # starts with them.
        self.assertFalse(age.affected("3.0.0-beta1", "<3.0.0"))
        self.assertTrue(age.affected("3.0.0-beta1", ">=3.0.0"))
        self.assertFalse(age.affected("3.0.0-dev", "<3.0.0"))

    def test_the_stabilities_are_in_composer_s_order(self):
        ordered = ["1.0-dev", "1.0-alpha1", "1.0a2", "1.0-beta1", "1.0b2", "1.0-RC1", "1.0rc2", "1.0+build", "1.0-p1",
                   "1.0pl2", "1.0-patch3", "1.0.1"]
        self.assertEqual(sorted(reversed(ordered), key=age.release), ordered)

    def test_a_range_or_a_version_that_cannot_be_read_is_refused_and_never_passes(self):
        for constraint in ["", "|<2", "<2|", "*", "^1.0", "~1.2", "1.*", "!=1.0", "<", "<1.0;", "dev-main", "1.0 - 2.1",
                           "<1.2.3.4.5"]:
            with self.subTest(constraint=constraint):
                with self.assertRaises(ValueError):
                    age.affected("1.0.0", constraint)
        for version in ["dev-main", "1.x-dev", "", "1.0.0 "]:
            with self.subTest(version=version):
                with self.assertRaises(ValueError):
                    age.affected(version, "<2.0")


def crate(name: str, version: str, **passed: float) -> tuple[str, dict]:
    return f"{CRATE}{name}/{version}", {"version": {"created_at": ago(**passed)}}


class Checked(unittest.TestCase):
    def check(self, old: str | None, new: str, answers: dict, path: str = "fuzz/Cargo.lock"):
        self.network = Network(answers)
        return age.checked(path, old, new, self.network.registry(), NOW)

    def test_a_version_old_enough_passes_and_asks_for_no_advisory(self):
        lines, failed = self.check(cargo_lock(("a", "1.0.0", REGISTRY)), cargo_lock(("a", "1.0.1", REGISTRY)),
                                   dict([crate("a", "1.0.1", days=7)]))
        self.assertEqual((lines, failed), (["package-age: fuzz/Cargo.lock gains 1 versions, 0 of which fail"], 0))
        self.assertEqual(len(self.network.asked), 1)

    def test_a_young_version_fails_and_is_named_with_its_age(self):
        lines, failed = self.check(cargo_lock(("a", "1.0.0", REGISTRY)),
                                   cargo_lock(("a", "1.0.1", REGISTRY), ("b", "2.0.0", REGISTRY),
                                              ("old", "1.0.0", REGISTRY)),
                                   {**dict([crate("a", "1.0.1", days=2), crate("b", "2.0.0", days=6, hours=23),
                                            crate("old", "1.0.0", days=30)]),
                                    (OSV, "a", "1.0.0", None): {}, (OSV, "a", "1.0.1", None): {}})
        self.assertEqual(failed, 2)
        self.assertEqual(lines, [
            "::error file=fuzz/Cargo.lock::package-age: a 1.0.1 was published 2.0 days ago, and a release waits 7 days",
            "::error file=fuzz/Cargo.lock::package-age: b 2.0.0 was published 7.0 days ago, and a release waits 7 days",
            "package-age: fuzz/Cargo.lock gains 3 versions, 2 of which fail"])
        # b follows no version, so no advisory is asked for it.
        self.assertEqual([body["package"]["name"] for _, body in self.network.asked if body], ["a", "a"])

    def test_a_young_version_that_fixes_an_advisory_is_taken_and_named_with_it(self):
        lines, failed = self.check(cargo_lock(("a", "1.0.0", REGISTRY), ("a", "0.9.0", REGISTRY)),
                                   cargo_lock(("a", "1.0.1", REGISTRY), ("a", "0.9.0", REGISTRY)),
                                   {**dict([crate("a", "1.0.1", days=1)]),
                                    (OSV, "a", "1.0.0", None): {"vulns": [{"id": "RUSTSEC-2026-0001"}]},
                                    (OSV, "a", "0.9.0", None): {}, (OSV, "a", "1.0.1", None): {}})
        self.assertEqual(failed, 0)
        self.assertEqual(lines, [
            "package-age: fuzz/Cargo.lock: a 1.0.1 was published 1.0 days ago, and is taken since it fixes "
            "RUSTSEC-2026-0001 of a 0.9.0, 1.0.0",
            "package-age: fuzz/Cargo.lock gains 1 versions, 0 of which fail"])

    def test_a_young_version_that_keeps_the_advisory_fails(self):
        _, failed = self.check(cargo_lock(("a", "1.0.0", REGISTRY)), cargo_lock(("a", "1.0.1", REGISTRY)),
                               {**dict([crate("a", "1.0.1", days=1)]),
                                (OSV, "a", "1.0.0", None): {"vulns": [{"id": "RUSTSEC-2026-0001"}]},
                                (OSV, "a", "1.0.1", None): {"vulns": [{"id": "RUSTSEC-2026-0001"}]}})
        self.assertEqual(failed, 1)

    def test_a_registry_that_does_not_answer_fails_the_version_and_the_others_are_still_asked(self):
        lines, failed = self.check(None, cargo_lock(("a", "1.0.0", REGISTRY), ("b", "1.0.0", REGISTRY)),
                                   dict([crate("b", "1.0.0", days=1)]))
        self.assertEqual(failed, 2)
        self.assertEqual(lines[0], "::error file=fuzz/Cargo.lock::package-age: a 1.0.0 could not be asked: crates.io "
                                   f"did not answer {CRATE}a/1.0.0: HTTP Error 404: Not Found")
        self.assertIn("b 1.0.0 was published 1.0 days ago", lines[1])
        self.assertEqual(lines[2], "package-age: fuzz/Cargo.lock gains 2 versions, 2 of which fail")

    def test_a_young_version_whose_advisories_cannot_be_asked_fails_as_unasked(self):
        lines, failed = self.check(cargo_lock(("a", "1.0.0", REGISTRY)), cargo_lock(("a", "1.0.1", REGISTRY)),
                                   dict([crate("a", "1.0.1", days=1)]))
        self.assertEqual(failed, 1)
        self.assertIn("a 1.0.1 could not be asked: api.osv.dev did not answer", lines[0])

    def test_each_kind_asks_its_own_registry_and_ecosystem(self):
        lines, failed = self.check('{"packages": [{"name": "v/a", "version": "1.0.0"}]}',
                                   '{"packages": [{"name": "v/a", "version": "1.0.1"}]}',
                                   {"https://repo.packagist.org/p2/v/a.json": {"packages": {"v/a": [
                                       {"version": "1.0.1", "time": ago(days=2)}]}},
                                    (OSV, "v/a", "1.0.0", None): {"vulns": [{"id": "GHSA-x"}]},
                                    (OSV, "v/a", "1.0.1", None): {}, f"{PACKAGIST}v/a": {"advisories": []}},
                                   path="bindings/php/tests/composer.lock")
        self.assertEqual(failed, 0, lines)
        self.assertIn("fixes GHSA-x of v/a 1.0.0", lines[0])
        self.assertEqual(self.network.asked[1][1]["package"], {"name": "v/a", "ecosystem": "Packagist"})

    def test_a_young_composer_version_is_taken_where_packagist_alone_holds_what_it_fixes(self):
        for versions, taken in [("<1.0.1", True), ("<=1.0.1", False), ("<1.0.0", False)]:
            with self.subTest(versions=versions):
                lines, failed = self.check('{"packages-dev": [{"name": "v/a", "version": "1.0.0"}]}',
                                           '{"packages-dev": [{"name": "v/a", "version": "1.0.1"}]}',
                                           {"https://repo.packagist.org/p2/v/a.json": {"packages": {"v/a": [
                                               {"version": "1.0.1", "time": ago(days=2)}]}},
                                            (OSV, "v/a", "1.0.0", None): {}, (OSV, "v/a", "1.0.1", None): {},
                                            f"{PACKAGIST}v/a": held("v/a", (versions, "GHSA-x"))}, path="composer.lock")
                self.assertEqual(failed, 0 if taken else 1, lines)
                self.assertIn("fixes GHSA-x of v/a 1.0.0" if taken else "a release waits 7 days", lines[0])

    def test_a_lockfile_that_gains_nothing_asks_nothing(self):
        text = cargo_lock(("a", "1.0.0", REGISTRY))
        self.assertEqual(self.check(text, text, {}), (["package-age: fuzz/Cargo.lock gains 0 versions, 0 of which "
                                                       "fail"], 0))
        self.assertEqual(self.network.asked, [])


class Git:
    """What stands for git: two commits, each a tree of files."""

    def __init__(self, base: dict[str, str], head: dict[str, str]):
        self.trees = {"base": base, "head": head, "HEAD": head}

    def show(self, *arguments: str) -> str | None:
        match arguments:
            case ["cat-file", "-e", commit]:
                return "" if commit.removesuffix("^{commit}") in self.trees and commit.endswith("^{commit}") else None
            case ["diff", "--name-only", "-z", old, new, "--"]:
                names = set(self.trees[old]) | set(self.trees[new])
                return "".join(f"{name}\0" for name in sorted(names)
                               if self.trees[old].get(name) != self.trees[new].get(name))
            case ["ls-tree", "-r", "--name-only", "-z", commit]:
                return "".join(f"{name}\0" for name in sorted(self.trees[commit]))
            case ["show", place]:
                commit, _, path = place.partition(":")
                return self.trees[commit].get(path)
        raise AssertionError(f"git {arguments} is not asked")


class Main(unittest.TestCase):
    def run_main(self, argv: list[str], base: dict, head: dict, answers: dict | None = None) -> tuple[int, str, str]:
        self.network = Network(answers or {})
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = age.main(argv, ask=self.network.ask, wait=self.network.waited.append, now=NOW,
                            show=Git(base, head).show)
        return code, out.getvalue(), err.getvalue()

    def test_a_change_to_no_lockfile_passes_says_so_and_asks_nothing(self):
        lock = cargo_lock(("a", "1.0.0", REGISTRY))
        code, out, err = self.run_main(["base", "head"], {"Cargo.lock": lock, "README.md": "a"},
                                       {"Cargo.lock": lock, "README.md": "b"})
        self.assertEqual((code, out, err), (0, "package-age: no lockfile differs between base and head\n", ""))
        self.assertEqual(self.network.asked, [])

    def test_the_head_is_HEAD_where_it_is_not_given(self):
        code, out, _ = self.run_main(["base"], {}, {})
        self.assertEqual((code, out), (0, "package-age: no lockfile differs between base and HEAD\n"))

    def test_each_changed_lockfile_is_checked_and_the_unchanged_are_not_read(self):
        code, out, err = self.run_main(
            ["base", "head"],
            {"Cargo.lock": cargo_lock(("a", "1.0.0", REGISTRY)), "fuzz/Cargo.lock": "never read",
             "packages/go/go.sum": "m v1.0.0 h1:x=\n"},
            {"Cargo.lock": cargo_lock(("a", "1.0.1", REGISTRY)), "fuzz/Cargo.lock": "never read",
             "packages/go/go.sum": "m v1.1.0 h1:x=\n", "new/uv.lock": "version = 1\n"},
            {**dict([crate("a", "1.0.1", days=8)]),
             "https://proxy.golang.org/m/@v/v1.1.0.info": {"Time": ago(days=30)}})
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "package-age: Cargo.lock gains 1 versions, 0 of which fail\n"
                              "package-age: new/uv.lock gains 0 versions, 0 of which fail\n"
                              "package-age: packages/go/go.sum gains 1 versions, 0 of which fail\n")

    def test_a_young_version_in_any_lockfile_exits_1_after_every_lockfile_is_checked(self):
        code, out, _ = self.run_main(
            ["base", "head"], {"Cargo.lock": cargo_lock(), "z/Cargo.lock": cargo_lock()},
            {"Cargo.lock": cargo_lock(("a", "1.0.1", REGISTRY)), "z/Cargo.lock": cargo_lock(("b", "1.0.0", REGISTRY))},
            dict([crate("a", "1.0.1", days=1), crate("b", "1.0.0", days=9)]))
        self.assertEqual(code, 1)
        self.assertIn("::error file=Cargo.lock::package-age: a 1.0.1 was published 1.0 days ago", out)
        self.assertIn("package-age: z/Cargo.lock gains 1 versions, 0 of which fail\n", out)
        self.assertNotIn("no lockfile differs", out)

    def test_one_run_asks_an_address_once_over_every_lockfile(self):
        code, _, _ = self.run_main(
            ["base", "head"], {},
            {"Cargo.lock": cargo_lock(("a", "1.0.1", REGISTRY)), "z/Cargo.lock": cargo_lock(("a", "1.0.1", REGISTRY))},
            dict([crate("a", "1.0.1", days=9)]))
        self.assertEqual((code, len(self.network.asked)), (0, 1))

    def test_what_cannot_be_read_exits_2_and_says_why(self):
        lock = cargo_lock(("a", "1.0.0", REGISTRY))
        for argv, base, head, why in [
                ([], {}, {}, "usage: package-age.py <base> [<head>]"),
                (["base", "head", "more"], {}, {}, "usage: "),
                ([""], {}, {}, "usage: "),
                (["base", ""], {}, {}, "usage: "),
                (["absent", "head"], {}, {}, "absent is no commit of this clone; fetch the whole history"),
                (["base", "absent"], {}, {}, "absent is no commit of this clone"),
                (["base", "head"], {}, {"yarn.lock": ""}, "no reader here knows yarn.lock"),
                (["base", "head"], {"Cargo.lock": lock}, {"Cargo.lock": "not = toml ="}, "Cargo.lock cannot be read"),
                (["base", "head"], {"Cargo.lock": "not = toml ="}, {"Cargo.lock": lock}, "Cargo.lock cannot be read")]:
            with self.subTest(argv=argv, head=head):
                code, out, err = self.run_main(argv, base, head)
                self.assertEqual((code, out), (2, ""))
                self.assertTrue(err.startswith("package-age: "), err)
                self.assertIn(why, err)

    def test_the_time_is_the_clock_s_where_none_is_given(self):
        for published, expected in [("2020-01-01T00:00:00Z", 0), ("2999-01-01T00:00:00Z", 1)]:
            with self.subTest(published=published):
                network = Network({f"{CRATE}a/1.0.1": {"version": {"created_at": published}}})
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    code = age.main(["base"], ask=network.ask, wait=network.waited.append,
                                    show=Git({}, {"Cargo.lock": cargo_lock(("a", "1.0.1", REGISTRY))}).show)
                self.assertEqual(code, expected, out.getvalue())


class Program(unittest.TestCase):
    """The script as CI starts it, in a repository of two commits, where no
    lockfile changes and so nothing is asked."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = pathlib.Path(directory.name)
        self.git("init", "-q", "-b", "main")
        (self.root / "Cargo.lock").write_text(cargo_lock(("a", "1.0.0", REGISTRY)))
        self.base = self.commit("one")
        (self.root / "README.md").write_text("two\n")
        self.commit("two")

    def git(self, *arguments: str) -> str:
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.com", "-c",
                               "commit.gpgsign=false", *arguments], cwd=self.root, capture_output=True, text=True,
                              check=True).stdout.strip()

    def commit(self, message: str) -> str:
        self.git("add", "-A")
        self.git("commit", "-q", "-m", message)
        return self.git("rev-parse", "HEAD")

    def script(self, *arguments: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, str(HERE / "package-age.py"), *arguments], cwd=self.root,
                              capture_output=True, text=True, check=False)

    def test_a_range_that_changes_no_lockfile_passes(self):
        run = self.script(self.base)
        self.assertEqual((run.returncode, run.stderr), (0, ""))
        self.assertEqual(run.stdout, f"package-age: no lockfile differs between {self.base} and HEAD\n")
        self.assertEqual(self.script("HEAD^1", "HEAD").returncode, 0)

    def test_a_base_that_is_no_commit_exits_2(self):
        run = self.script("0" * 40)
        self.assertEqual((run.returncode, run.stdout), (2, ""))
        self.assertIn("is no commit of this clone", run.stderr)
        # A tree or a file is no commit either.
        self.assertEqual(self.script("HEAD:Cargo.lock").returncode, 2)

    def test_git_answers_what_it_printed_or_nothing_where_it_failed(self):
        before = os.getcwd()
        os.chdir(self.root)
        self.addCleanup(os.chdir, before)
        self.assertEqual(age.git("show", "HEAD:README.md"), "two\n")
        self.assertIsNone(age.git("show", "HEAD:absent"))


class Job(unittest.TestCase):
    def setUp(self):
        text = (ROOT / ".github/workflows/ci.yml").read_text()
        self.jobs = dict(re.findall(r"(?m)^  ([\w-]+):\n((?:    .*\n|\n)*)", text.split("\njobs:\n", 1)[1]))

    def test_ci_checks_a_pull_request_against_what_it_is_merged_with_and_a_push_against_its_green_base(self):
        job = self.jobs["package-age"]
        self.assertIn("    needs: bases\n", job)
        self.assertIn("    if: ${{ github.event_name == 'pull_request' || github.event_name == 'push' }}\n", job)
        self.assertIn("          ref: ${{ github.sha }}\n          fetch-depth: 0\n", job)
        self.assertIn("          BASE: ${{ github.event_name == 'pull_request' && 'HEAD^1' || "
                      "needs.bases.outputs.age }}\n"
                      '        run: .github/scripts/package-age.py "$BASE"\n', job)

    def test_the_green_base_is_that_of_the_job_s_own_name(self):
        bases = self.jobs["bases"]
        self.assertIn("      age: ${{ steps.bases.outputs.age }}\n", bases)
        self.assertRegex(bases, r'(?m)^          for tier in .* "age=package-age="; do$')

    def test_the_script_is_a_program(self):
        self.assertTrue(os.access(HERE / "package-age.py", os.X_OK))


class Handler(http.server.BaseHTTPRequestHandler):
    def answer(self) -> None:
        length = int(self.headers.get("Content-Length") or 0)
        said = {"method": self.command, "path": self.path, "agent": self.headers.get("User-Agent"),
                "accept": self.headers.get("Accept"), "type": self.headers.get("Content-Type"),
                "body": self.rfile.read(length).decode()}
        text = b"not json" if self.path == "/text" else json.dumps(said).encode()
        self.send_response(404 if self.path == "/absent" else 200)
        self.send_header("Content-Length", str(len(text)))
        self.end_headers()
        self.wfile.write(text)

    do_GET = do_POST = answer

    def log_message(self, *arguments) -> None:
        pass


class Fetch(unittest.TestCase):
    """The one function that asks the network, against a server of the
    test's own on this machine."""

    def setUp(self):
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        thread.start()
        self.addCleanup(thread.join)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}"

    def test_a_question_names_the_tool_alone_and_asks_for_json(self):
        self.assertEqual(age.AGENT, "package-age-check")
        self.assertEqual(age.fetch(f"{self.url}/a"), {"method": "GET", "path": "/a", "agent": "package-age-check",
                                                      "accept": "application/json", "type": None, "body": ""})

    def test_a_body_is_posted_as_json(self):
        said = age.fetch(f"{self.url}/query", {"version": "1.0.0"})
        self.assertEqual((said["method"], said["type"], said["agent"]), ("POST", "application/json",
                                                                         "package-age-check"))
        self.assertEqual(json.loads(said["body"]), {"version": "1.0.0"})

    def test_an_address_that_is_not_there_and_an_answer_that_is_no_json_fail_as_the_registry_expects(self):
        with self.assertRaises(OSError) as raised:
            age.fetch(f"{self.url}/absent")
        raised.exception.close()
        with self.assertRaises(ValueError):
            age.fetch(f"{self.url}/text")
        registry = age.Registry(age.fetch, lambda seconds: None)
        with warnings.catch_warnings():
            # The answers the registry gave up on are closed as they are dropped.
            warnings.simplefilter("ignore", ResourceWarning)
            with self.assertRaisesRegex(age.Unanswered, "did not answer .*/absent: HTTP Error 404"):
                registry.answer(f"{self.url}/absent")


if __name__ == "__main__":
    unittest.main()
