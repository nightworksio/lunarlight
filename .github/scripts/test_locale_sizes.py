"""What a language adds to a wasm module: the languages measured, the module
built, and the table:
python3 -m unittest discover .github/scripts"""
import unittest

import locale_sizes


class Sizes(unittest.TestCase):
    def test_the_languages_double_up_to_all_of_them(self):
        self.assertEqual(locale_sizes.growing(["en"]), [["en"]])
        self.assertEqual(locale_sizes.growing(["en", "nl", "de"]), [["en"], ["en", "nl"], ["en", "nl", "de"]])
        self.assertEqual([len(some) for some in locale_sizes.growing(locale_sizes.LANGUAGES)], [1, 2, 4, 6])

    def test_a_language_is_one_of_the_list(self):
        self.assertEqual(locale_sizes.known([]), locale_sizes.LANGUAGES)
        self.assertEqual(locale_sizes.known(["ja", "en", "ja"]), ["ja", "en"])
        for asked in (["en", "xx"], ["../en"], ["--help"], [""]):
            with self.assertRaises(SystemExit):
                locale_sizes.known(asked)

    def test_each_part_is_built_with_features_the_crate_has(self):
        crate = (locale_sizes.ROOT / "crates/lunarlight-messageformat/Cargo.toml").read_text()
        for features in locale_sizes.PARTS.values():
            for feature in features:
                self.assertIn(f"\n{feature} = [", crate)

    def test_a_module_is_built_as_an_engine_s_is(self):
        build = (locale_sizes.ROOT / "bindings/wasm/build.sh").read_text()
        for name, value in locale_sizes.PROFILE.items():
            self.assertIn(f"export {name}={value}\n", build)
        for flag in locale_sizes.OPTIMIZER:
            self.assertIn(flag, build)

    def test_the_versions_are_the_lockfile_s(self):
        lock = (locale_sizes.ROOT / "Cargo.lock").read_text()
        for name in ("wasm-bindgen", "icu_datetime_data"):
            self.assertRegex(locale_sizes.version(lock, name), r"^\d+\.\d+\.\d+$")
        with self.assertRaises(SystemExit):
            locale_sizes.version(lock, "no-such-package")

    def test_the_manifest_names_the_crate_and_its_features(self):
        manifest = locale_sizes.manifest({"lunarlight-messageformat": ["numbers", "lists"]}, "0.2.100")
        self.assertIn('crates/lunarlight-messageformat", features = ["numbers", "lists"] }', manifest)
        self.assertIn('wasm-bindgen = "=0.2.100"\n', manifest)

    def test_the_table_says_what_each_language_adds_to_the_same_parts(self):
        def row(part, languages, gzipped):
            return {"part": part, "languages": languages, "bytes": 9, "gzipped": gzipped, "written": "1"}
        text = locale_sizes.table([row("numbers", ["en"], 100), row("numbers", ["en", "nl", "de"], 140),
                                   row("numbers", [], 900), row("lists", ["en"], 200)])
        self.assertIn("| numbers | en | 9 | 100 |  | 1 |\n", text)
        self.assertIn("| numbers | en, nl, de | 9 | 140 | 20 | 1 |\n", text)
        self.assertIn("| numbers | every language | 9 | 900 |  | 1 |\n", text)
        self.assertIn("| lists | en | 9 | 200 |  | 1 |\n", text)

    def test_a_module_past_its_budget_is_named(self):
        languages = ("en", "nl")
        most = locale_sizes.BUDGETS[languages]
        row = {"part": locale_sizes.FEW, "languages": list(languages), "gzipped": most}
        self.assertEqual(locale_sizes.over([row, {"part": "numbers", "languages": [], "gzipped": most * 9}]), [])
        self.assertEqual(locale_sizes.over([{**row, "gzipped": most + 1}]),
                         [f"locale-sizes: dates in en, nl: {most + 1} bytes gzipped, of {most}"])

    def test_the_probe_asks_for_its_dates_where_it_is_built(self):
        self.assertTrue(locale_sizes.asking(["en", "nl"]).endswith('\nlunarlight_messageformat::dates_in!("en", "nl");\n'))


if __name__ == "__main__":
    unittest.main()
