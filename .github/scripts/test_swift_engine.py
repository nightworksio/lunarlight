"""The engine of the Swift package as it is written and packed, and what is
read of the package: python3 -m unittest discover .github/scripts

Building the engine and running the package's tests is swift.sh's own run,
in ci.yml and swift.yml."""
import contextlib
import io
import os
import pathlib
import plistlib
import re
import tempfile
import unittest
import zipfile

import swift_engine

ROOT = pathlib.Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "packages/swift"
MANIFEST = (PACKAGE / "Package.swift").read_text()


class Framework(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.scratch = pathlib.Path(scratch.name)
        self.libraries = {}
        for name in swift_engine.PLATFORMS:
            self.libraries[name] = self.scratch / f"{name}.a"
            self.libraries[name].write_bytes(name.encode())

    def built(self, library: pathlib.Path) -> tuple[list[str], set[int]]:
        """What Xcode's tools say of a library whose bytes begin with the name
        of the platform it is for."""
        name = library.read_bytes().decode().split()[0]
        return sorted(swift_engine.PLATFORMS[name][3]), {swift_engine.BUILT_FOR[name]}

    def made(self, into: str) -> pathlib.Path:
        path = self.scratch / into / "CLunarlight.xcframework"
        swift_engine.framework(path, self.libraries, self.built)
        return path

    def zipped(self, source: pathlib.Path) -> bytes:
        return swift_engine.zipped(source, self.built)

    def test_each_platform_has_its_library_the_header_and_the_module_map(self):
        made = self.made("one")
        described = plistlib.loads((made / "Info.plist").read_bytes())
        self.assertEqual(described["CFBundlePackageType"], "XFWK")
        listed = {each["LibraryIdentifier"]: each for each in described["AvailableLibraries"]}
        self.assertEqual(sorted(listed), sorted(each[0] for each in swift_engine.PLATFORMS.values()))
        for name, (identifier, platform, variant, architectures) in swift_engine.PLATFORMS.items():
            with self.subTest(platform=name):
                each = listed[identifier]
                self.assertEqual(each["SupportedPlatform"], platform)
                self.assertEqual(each.get("SupportedPlatformVariant"), variant)
                self.assertEqual(each["SupportedArchitectures"], architectures)
                self.assertEqual((made / identifier / each["LibraryPath"]).read_bytes(), name.encode())
                headers = made / identifier / each["HeadersPath"] / "CLunarlight"
                self.assertEqual((headers / "lunarlight.h").read_bytes(), swift_engine.HEADER.read_bytes())
                self.assertIn("module CLunarlight", (headers / "module.modulemap").read_text())

    def test_the_same_libraries_are_packed_into_the_same_bytes(self):
        one, two = self.made("one"), self.made("two")
        for path in two.rglob("*"):
            os.utime(path, (1, 1))
        first = self.zipped(one)
        self.assertEqual(first, self.zipped(two))
        with zipfile.ZipFile(io.BytesIO(first)) as packed:
            names = packed.namelist()
            self.assertEqual(names, sorted(names, key=lambda name: pathlib.PurePath(name).parts))
            self.assertIn("CLunarlight.xcframework/Info.plist", names)
            self.assertEqual({entry.date_time for entry in packed.infolist()}, {swift_engine.EPOCH})
        self.libraries["ios"].write_bytes(b"ios another")
        self.assertNotEqual(first, self.zipped(self.made("three")))

    def test_a_library_is_held_to_the_platform_it_is_named_for(self):
        for name, given in (("ios", "simulator"), ("simulator", "macos"), ("macos", "simulator")):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, f"no library for {name}"):
                swift_engine.held(name, self.libraries[given], self.built)
        for architectures, platforms in ((["arm64"], {1}), (["arm64", "x86_64"], set()),
                                         (["arm64", "x86_64"], {1, 7}), ([], {1})):
            with self.subTest(architectures=architectures), self.assertRaises(ValueError):
                swift_engine.held("macos", self.libraries["macos"], lambda _: (architectures, platforms))
        self.libraries["ios"].write_bytes(b"simulator")
        with self.assertRaisesRegex(ValueError, "no library for ios"):
            self.made("swapped")
        self.assertFalse((self.scratch / "swapped").exists())
        del self.libraries["ios"]
        with self.assertRaisesRegex(ValueError, "simulator, macos were given"):
            self.made("two")

    def test_nothing_beside_what_the_framework_is_made_of_is_packed(self):
        outside = self.scratch / "outside"
        outside.write_text("private")

        def extra(made):
            (made / "ios-arm64" / "notes.txt").write_text("private")

        def directory(made):
            (made / "tvos-arm64").mkdir()

        def linked(made):
            (made / "Info.plist").unlink()
            (made / "Info.plist").symlink_to(outside)

        def linked_directory(made):
            (made / "ios-arm64").rename(self.scratch / "moved")
            (made / "ios-arm64").symlink_to(self.scratch / "moved")

        def missing(made):
            (made / "macos-arm64_x86_64" / swift_engine.LIBRARY).unlink()

        def older(made):
            (made / "ios-arm64" / "Headers" / "CLunarlight" / "lunarlight.h").write_text("// older")

        def swapped(made):
            (made / "ios-arm64" / swift_engine.LIBRARY).write_bytes(b"simulator")

        for change in (extra, directory, linked, linked_directory, missing, older, swapped):
            with self.subTest(change=change.__name__):
                made = self.made(change.__name__)
                change(made)
                with self.assertRaises(ValueError):
                    self.zipped(made)
        link = self.scratch / "link"
        link.symlink_to(self.made("whole"))
        for source in (link, self.scratch / "absent"):
            with self.assertRaisesRegex(ValueError, "no directory"):
                self.zipped(source)


class Arguments(unittest.TestCase):
    def test_no_argument_names_a_file(self):
        for arguments in (["framework", "elsewhere"], ["zipped", "elsewhere"], ["sizes", "elsewhere"],
                          ["uncovered", "elsewhere"], ["manifest", "Package.swift", "url", "a" * 64], []):
            with self.subTest(arguments=arguments), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(swift_engine.main(arguments), 2)

    def test_the_system_an_application_is_measured_for_is_the_package_s_first(self):
        named = re.search(r"\.iOS\(\.v(\d+)\)", MANIFEST).group(1)
        self.assertEqual(swift_engine.TARGET, f"arm64-apple-ios{named}.0")


class Manifest(unittest.TestCase):
    def test_what_is_published_names_the_engine_by_its_checksum_and_no_test(self):
        published = swift_engine.manifest(MANIFEST, "https://example.com/engine.zip", "a" * 64)
        self.assertIn(f'checksum: "{"a" * 64}"', published)
        self.assertIn('url: "https://example.com/engine.zip"', published)
        self.assertNotIn("testTarget", published)
        self.assertNotIn("tests", published)
        self.assertNotIn(".xcframework\")", published)
        self.assertIn("] + components\n)", published)

    def test_a_manifest_or_a_checksum_it_cannot_read_is_refused(self):
        for text, checksum in ((MANIFEST, "a" * 63), (MANIFEST.replace(" + [tests]", ""), "a" * 64),
                               (MANIFEST.replace("binaryTarget", "target"), "a" * 64)):
            with self.assertRaises(ValueError):
                swift_engine.manifest(text, "https://example.com/engine.zip", checksum)

    def test_the_library_is_built_for_the_systems_the_package_names(self):
        script = (ROOT / ".github/scripts/c.sh").read_text()
        for system, variable in (("macOS", "MACOSX"), ("iOS", "IPHONEOS")):
            named = re.search(rf"\.{system}\(\.v(\d+)\)", MANIFEST).group(1)
            self.assertIn(f"{variable}_DEPLOYMENT_TARGET={named}.0", script)

    def test_every_directory_of_a_component_is_a_module_of_the_package(self):
        directories = {path.parent.name for path in PACKAGE.glob("*/Component.swift")}
        self.assertTrue(directories)
        self.assertEqual(set(re.findall(r'component\("\w+", in: "(\w+)"', MANIFEST)), directories)


class Package(unittest.TestCase):
    def test_a_raw_pointer_is_held_in_one_file(self):
        self.assertEqual(swift_engine.pointers(PACKAGE), [])
        with tempfile.TemporaryDirectory() as scratch:
            package = pathlib.Path(scratch)
            for name in ("Lunarlight", "tests", "egress"):
                (package / name).mkdir()
                (package / name / "Native.swift").write_text("// OpaquePointer\nlet a: OpaquePointer?\n")
            self.assertEqual(swift_engine.pointers(package), ["egress/Native.swift:2: let a: OpaquePointer?"])

    def test_an_address_in_a_string_hides_no_pointer_after_it(self):
        found = {
            'f("https://a.example", OpaquePointer(p))': True,
            'let a = "\\(b ?? "//")" + c(OpaquePointer(p))': True,
            'let a = """\n// \\(OpaquePointer(p))\n"""': True,
            'let a = b // an OpaquePointer': False,
            '/// "OpaquePointer"': False,
            '/// a """ and\n// OpaquePointer': False,
        }
        for text, is_found in found.items():
            with self.subTest(text=text):
                named = any(swift_engine.POINTER.search(line) for line in swift_engine.uncommented(text))
                self.assertEqual(named, is_found)

    def test_every_function_a_module_calls_is_one_the_engine_has(self):
        header = swift_engine.HEADER.read_text()
        declared = set(swift_engine.DECLARED.findall(header))
        self.assertIn("lunarlight_buffer_free", declared)
        for path in sorted(PACKAGE.glob("*/*.swift")):
            if path.parent.name == "tests":
                continue
            with self.subTest(file=path.name):
                self.assertLessEqual(set(re.findall(r"\blunarlight_\w+(?=[(,)])", path.read_text())), declared)

    def test_a_module_calls_what_the_modules_it_imports_call(self):
        called = swift_engine.calls(PACKAGE, swift_engine.HEADER.read_text())
        self.assertLessEqual(called["LunarlightSecret"], called["LunarlightRedact"])
        self.assertLessEqual(called["LunarlightRedact"], called["LunarlightTrace"])
        self.assertFalse(called["LunarlightLocale"] & called["LunarlightHLS"] - called["Lunarlight"])

    def test_the_core_names_nothing_that_reads_a_host(self):
        # Such a function brings IDNA's tables into every application, and the
        # core is in each.
        reads = {"lunarlight_secret_bound_to", "lunarlight_secret_hosts", "lunarlight_secret_host"}
        called = swift_engine.calls(PACKAGE, swift_engine.HEADER.read_text())
        self.assertLessEqual(reads, called["LunarlightSecret"])
        self.assertFalse(reads & called["Lunarlight"])

    def test_a_core_past_its_budget_is_told(self):
        most = swift_engine.CORE_MOST * 1024
        self.assertIsNone(swift_engine.past(most))
        self.assertIn("past the", swift_engine.past(most + 1))

    def test_what_a_module_adds_is_told_beside_the_core_and_beside_the_others(self):
        called = {"Lunarlight": {"a"}, "LunarlightOne": {"a", "b", "c"}, "LunarlightTwo": {"a", "c"}}
        table = swift_engine.sizes(called, lambda wanted: 1024 * len(wanted))
        self.assertIn("| Lunarlight | 1 KiB in all | |", table)
        self.assertIn("| LunarlightOne | 2 KiB | 1 KiB |", table)
        self.assertIn("| LunarlightTwo | 1 KiB | 0 KiB |", table)
        self.assertIn("| every module | 2 KiB | |", table)
        self.assertNotIn("of it", table)
        called["LunarlightTwo"].add("lunarlight_zone_named")
        table = swift_engine.sizes(called, lambda wanted: 1024 * len(wanted))
        self.assertRegex(table, r"\| of it, the database of time zones.* \| \| 1 KiB \|")
        self.assertIn("lunarlight_zone_named", swift_engine.calls(PACKAGE, swift_engine.HEADER.read_text())
                      ["LunarlightSchedule"])

    def test_the_lines_no_test_ran_are_named_by_their_file(self):
        def file(name, covered, *segments):
            return {"filename": f"/src/packages/swift/{name}", "segments": segments,
                    "summary": {"lines": {"count": 4, "covered": covered, "percent": 25 * covered}}}
        export = {"data": [{"files": [
            file("http/A.swift", 3, [1, 1, 5, True, True, False], [7, 2, 0, True, True, False],
                 [9, 2, 0, False, False, False]),
            file("http/B.swift", 4, [1, 1, 1, True, True, False]),
            file("tests/C.swift", 0, [1, 1, 0, True, True, False]),
        ]}]}
        self.assertEqual(swift_engine.uncovered(export),
                         "http/A.swift: 75.0% of its lines ran; not run, from line 7\n7 of 8 lines ran, 87.5%\n")


if __name__ == "__main__":
    unittest.main()
