"""What `said` adds to a wasm module: the functions of a module by their
names, and the tables:
python3 -m unittest discover .github/scripts"""
import unittest

import said_sizes


def sized(held: bytes) -> bytes:
    return bytes([len(held)]) + held


def name(text: str) -> bytes:
    return sized(text.encode())


IMPORTS = bytes([4]) + b"".join([
    name("m") + name("f") + bytes([0, 0]),
    name("m") + name("t") + bytes([1, 0x70, 1, 2, 3]),
    name("m") + name("m") + bytes([2, 0, 1]),
    name("m") + name("g") + bytes([3, 0x7F, 0]),
])
NAMES = name("name") + bytes([0]) + sized(name("whole")) + bytes([1]) + sized(
    bytes([4]) + b"".join(bytes([at]) + name(one) for at, one in enumerate(["outside", "a", "b", "a"])))


def module(names: bytes) -> bytes:
    code = bytes([3]) + sized(b"\x00\x0b") + sized(b"\x00\x01\x0b") + sized(b"\x00\x01\x01\x0b")
    return b"\0asm\1\0\0\0" + bytes([2]) + sized(IMPORTS) + bytes([10]) + sized(code) + names


class Sizes(unittest.TestCase):
    def test_a_function_is_measured_by_its_name_past_those_imported(self):
        self.assertEqual(said_sizes.functions(module(bytes([0]) + sized(NAMES))), {"a": 6, "b": 3})

    def test_a_function_with_no_name_is_its_place(self):
        other = bytes([0]) + sized(name("producers"))
        self.assertEqual(said_sizes.functions(module(other)), {"function 1": 2, "function 2": 3, "function 3": 4})

    def test_a_module_that_ends_early_is_refused(self):
        cut = module(b"\x00\x05")
        with self.assertRaises(ValueError):
            said_sizes.functions(cut)
        endless = said_sizes.Reader(b"\xff" * 11)
        with self.assertRaises(ValueError):
            endless.number()

    def test_a_number_of_more_bytes_is_read(self):
        self.assertEqual(said_sizes.Reader(b"\xe5\x8e\x26").number(), 624_485)

    def test_the_tables_say_what_is_more_and_what_is_largest(self):
        def row(probe, gzipped):
            return {"probe": probe, "bytes": 9, "gzipped": gzipped, "written": "a | b"}
        added = {f"f{at}": at for at in range(40)}
        text = said_sizes.table([row("says nothing", 100), row("its English", 130)], added)
        self.assertIn("| says nothing | 9 | 100 | 0 | a &#124; b |\n", text)
        self.assertIn("| its English | 9 | 130 | 30 | a &#124; b |\n", text)
        self.assertIn("| `f39` | 39 |\n| `f38` | 38 |\n", text)
        self.assertNotIn("| `f14` |", text)


if __name__ == "__main__":
    unittest.main()
