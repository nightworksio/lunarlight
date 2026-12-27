"""ICU4X's data with the dates of a few languages: the languages read, and the
files laid over each other:
python3 -m unittest discover .github/scripts"""
import contextlib
import io
import pathlib
import subprocess
import tempfile
import unittest
from unittest import mock

import date_languages


class Dates(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.root = pathlib.Path(held.name)

    def data(self, name, **files):
        directory = self.root / name
        directory.mkdir()
        for file, text in {"mod": "every marker", **files}.items():
            (directory / f"{file}.rs").write_text(text)
        return directory

    def test_a_language_is_a_tag_named_once(self):
        self.assertEqual(date_languages.named(["nl", "zh-Hant", "nl"]), ["nl", "zh-Hant"])
        for asked in ([], ["--out"], ["../nl"], [""], ["nl en"], ["NL"], ["nl-"], ["full\n"], ["xx"], ["Hant"],
                      ["BE-nl"], ["nl-BE-Latn"], ["nl-BE-BE"], ["nl", "--out"]):
            with self.subTest(asked), self.assertRaises(SystemExit):
                date_languages.named(asked)

    def test_a_tag_is_made_of_the_registry_s_words(self):
        # A language of two letters or three, a script, a region of letters or digits, and a variant.
        for asked in ("nl", "fil", "aaa", "zh-Hant", "en-IN", "es-419", "sr-Latn-ME", "el-polyton", "suz-Sunu"):
            with self.subTest(asked):
                self.assertEqual(date_languages.named([asked]), [asked])

    def run_with(self, *arguments):
        """What the script prints for `arguments` in `self.root / "here"`, and the commands it would have run."""
        commands = []

        def datagen(command, check):
            self.assertTrue(check)
            commands.append(command)
            out = pathlib.Path(command[command.index("--out") + 1])
            out.mkdir()
            locales = " ".join(command[command.index("--locales") + 1:command.index("--format")])
            for name, text in {"mod": "every marker", "datetime_names": locales, "decimal_symbols": locales}.items():
                (out / f"{name}.rs").write_text(text)

        here = self.root / "here"
        here.mkdir(exist_ok=True)
        printed = io.StringIO()
        with (contextlib.chdir(here), contextlib.redirect_stdout(printed), mock.patch.object(subprocess, "run", datagen),
              mock.patch("sys.argv", ["date_languages.py", *arguments])):
            date_languages.main()
        return printed.getvalue(), commands

    def test_the_command_is_handed_no_path_of_the_caller_s(self):
        printed, commands = self.run_with("target/dates", "nl", "en")
        out = self.root.resolve() / "here/target/dates"
        self.assertEqual(printed, f'[env]\nICU4X_DATA_DIR = "{out}"\nLUNARLIGHT_DATE_LANGUAGES = "nl en"\n')
        self.assertEqual((out / "datetime_names.rs").read_text(), "nl en")
        self.assertEqual((out / "decimal_symbols.rs").read_text(), "recommended")
        self.assertEqual(len(commands), 2)
        for command in commands:
            held = pathlib.Path(command[command.index("--out") + 1])
            self.assertFalse(held.resolve().is_relative_to(self.root.resolve()))
            self.assertFalse(held.exists())

    def test_a_later_run_goes_over_an_earlier_one_and_removes_nothing(self):
        self.run_with("dates", "nl")
        kept = self.root / "here/dates/kept"
        kept.write_text("kept")
        self.run_with("dates", "de")
        self.assertEqual((kept.parent / "datetime_names.rs").read_text(), "de")
        self.assertEqual(kept.read_text(), "kept")

    def test_a_directory_elsewhere_is_refused(self):
        (self.root / "here").mkdir()
        (self.root / "here/away").symlink_to(self.root)
        for asked in (["."], [""], [".."], ["../dates"], ["away/dates"], []):
            with self.subTest(asked), self.assertRaises(SystemExit):
                self.run_with(*asked, *(["nl"] if asked else []))
        self.assertEqual([entry.name for entry in self.root.iterdir()], ["here"])
        self.assertEqual([entry.name for entry in (self.root / "here").iterdir()], ["away"])

    def test_the_dates_of_a_few_take_the_place_of_every_one_s(self):
        whole = self.data("whole", datetime_names="every", timezone_names="every", decimal_symbols="every")
        few = self.data("few", datetime_names="few", timezone_names="few", decimal_symbols="few")
        self.assertEqual(date_languages.laid_over(whole, few), 2)
        self.assertEqual((whole / "datetime_names.rs").read_text(), "few")
        self.assertEqual((whole / "timezone_names.rs").read_text(), "few")
        self.assertEqual((whole / "decimal_symbols.rs").read_text(), "every")

    def test_data_laid_out_otherwise_is_refused(self):
        whole = self.data("whole", datetime_names="every")
        for few in (self.data("none", decimal_symbols="few"), self.data("more", datetime_names="few", datetime_other="few"),
                    self.data("other", mod="other markers", datetime_names="few")):
            with self.subTest(few.name), self.assertRaises(SystemExit):
                date_languages.laid_over(whole, few)
        self.assertEqual((whole / "datetime_names.rs").read_text(), "every")


if __name__ == "__main__":
    unittest.main()
