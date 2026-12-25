#!/usr/bin/env python3
"""Writes address.txt beside it: the words a language addresses its reader with, formally and
informally. It writes the vector that holds every reader to every word besides,
`vectors/locale/address/listed.json`.

    python3 -I crates/lunarlight-locale/data/regenerate-address.py

The words are the tables below, which are this file's to edit: closed classes of each grammar,
its pronouns of address and their possessives, in every case they are declined in. The file is
made from nothing else, which its first line says.

A word is held to what a reader finds it by: the characters a word is made of and the small
letter of a capital, which are tables of the crate `lunarlight-unicode`, read here from its
`data/word.txt` and `data/small-letters.txt`. Run this again after a newer Unicode is taken
there.

README.md says what the lines hold, and what each language's words are taken from.
"""

import json
import sys
import unicodedata
from pathlib import Path

# The tables of the crate that says what Unicode says of a character.
UNICODE = Path(__file__).resolve().parents[2] / "lunarlight-unicode/data"
# The runs of the characters a word is made of, each its first and its last.
PARTS = []
# The small letter of each capital that has one of a single character, by the capital.
SMALL = {}

# Where the vector of every word is written.
VECTOR = Path(__file__).resolve().parents[3] / "vectors/locale/address/listed.json"

# A word may be marked, after a `/`:
EXACT = "x"  # found only as it is written, where the capital is what tells it
AMBIGUOUS = "a"  # it also means something that addresses nobody this way
STARTING = "s"  # its capital tells nothing where a sentence starts, as every word has one there

# Each language that addresses every reader one way, as English does with `you`. Only a language
# whose grammars say so beyond doubt is here: one that is missing is unknown, which is another
# answer, and claims nothing.
ONE_WAY = ["en"]

# The characters after which a sentence starts, besides a line feed.
ENDS = ".!?…:"


def marked(words, marks):
    """Each of `words` with `marks`."""
    return [f"{word}/{marks}" for word in words.split()]


def capitalised(words):
    """`words` as a letter writes them to its reader: the capital is the courtesy, so a word is
    found only with it, and tells nothing where a sentence starts."""
    return marked(" ".join(word.capitalize() for word in words.split()), EXACT + STARTING)


def plural_or_formal(words):
    """`words` in small letters, where the same word speaks to several readers and politely to
    one: found as written, so that it is not the capitalised word, and ambiguous."""
    return marked(words, EXACT + AMBIGUOUS)


# Czech `vy` and its possessive `váš`, in each case and gender.
CS = "vy vás vám vámi váš vaše vaši vaší vašeho vašemu vašem vaším vašich vašim vašimi"
# Polish `pan`, `pani` and `państwo`, singular and plural, in each case.
PL = (
    "pan pana panu panem panie panowie panów panom panami panach "
    "pani panią pań paniom paniami paniach państwo państwa państwu państwem"
)
# Russian `вы` and its possessive `ваш`.
RU = "вы вас вам вами ваш ваша ваше ваши вашего вашей вашему вашу вашим вашем ваших вашими"
# Ukrainian `ви` and its possessive `ваш`.
UK = (
    "ви вас вам вами ваш ваша ваше ваші вашого вашої вашому вашій вашу вашим вашою ваших "
    "вашими"
)

# Each language, or language with a region, and its formal and its informal words. A region's
# words are added to its language's.
WORDS = {
    "cs": (
        capitalised(CS) + plural_or_formal(CS),
        # `ty` and `ti` are also "those".
        marked("ty ti", AMBIGUOUS)
        + "tě tebe tobě tebou tvůj tvoje tvoji tvojí tvá tvé tvou tví tvého tvému tvém tvým "
        "tvých tvými".split(),
    ),
    "de": (
        # In small letters these are "she", "they", "her" and "their".
        capitalised("sie ihnen ihr ihre ihrem ihren ihrer ihres"),
        "du dich dir dein deine deinem deinen deiner deines".split()
        # `ihr` speaks to several readers, and is also "her" and "their".
        + marked("ihr", EXACT + AMBIGUOUS)
        + "euch euer eure eurem euren eurer eures".split(),
    ),
    "es": (
        # `ustedes` is the only plural in the Americas, and `su` is also "his", "her", "their".
        "usted ud vd".split() + marked("ustedes uds vds su sus suyo suya suyos suyas", AMBIGUOUS),
        "tú te ti contigo tu tus tuyo tuya tuyos tuyas vosotros vosotras os vuestro vuestra "
        "vuestros vuestras".split(),
    ),
    # The River Plate says `vos` to a friend, which elsewhere is a word of old plays.
    "es-AR": ([], ["vos"]),
    "es-PY": ([], ["vos"]),
    "es-UY": ([], ["vos"]),
    "fr": (
        # Each also speaks to several readers.
        marked("vous votre vos vôtre vôtres", AMBIGUOUS),
        # `ton` is also a tone, and `tiens` what one holds.
        "tu te t' t’ toi ta tes tien tienne tiennes".split() + marked("ton tiens", AMBIGUOUS),
    ),
    "it": (
        # In small letters these are "she", "her" and "his"; `La` and `Le` are also articles
        # in a name.
        capitalised("lei suo sua suoi sue voi vi vostro vostra vostri vostre")
        + marked("La Le", EXACT + AMBIGUOUS),
        "tu te ti tuo tua tuoi tue".split(),
    ),
    "nl": ("u uw uwe uzelf".split(), "je jij jou jouw jouwe jezelf jullie".split()),
    "pl": (
        # In small letters also "gentleman", "lady" and "state".
        capitalised(PL) + plural_or_formal(PL),
        "ty ciebie cię tobie tobą twój twoja twoje twoi twojego twojej twojemu twoją twoim "
        "twoich twoimi wy was wam wami wasz wasza wasze wasi waszego waszej waszemu waszą "
        "waszym waszych waszymi".split()
        # `ci` is also "these".
        + marked("ci", AMBIGUOUS),
    ),
    "pt": (
        # "The gentleman" and "the lady" are how a reader is addressed, and are also said of
        # others; `vosso` is also the possessive of several readers.
        marked("senhor senhora senhores senhoras vosso vossa vossos vossas", AMBIGUOUS),
        "tu te ti contigo teu tua teus tuas".split(),
    ),
    # In Portugal `você` keeps a reader at a distance; in Brazil it is how everyone is
    # addressed, and tells nothing.
    "pt-PT": (["você"], []),
    "ro": (
        # `vă` also speaks to several readers.
        "dumneavoastră dumneavoastra dvs dv".split() + marked("vă", AMBIGUOUS),
        "tu tine te ție ţie îți îţi ți ţi tău ta tăi tale".split(),
    ),
    "ru": (
        capitalised(RU) + plural_or_formal(RU),
        "ты тебя тебе тобой тобою твой твоя твоё твое твои твоего твоей твоему твою твоим "
        "твоём твоем твоих твоими".split(),
    ),
    "uk": (
        capitalised(UK) + plural_or_formal(UK),
        "ти тебе тобі тобою твій твоя твоє твої твого твоєї твоєму твоїй твою твоїм твоєю "
        "твоїх твоїми".split(),
    ),
}


def is_word(character):
    """Whether a character is part of a word: a letter, a mark, a number, a connector such as
    `_`, or a character that formats a text and is not seen, such as a soft hyphen. A zero width
    space is none, since it is there to part two words."""
    return any(first <= ord(character) <= last for first, last in PARTS)


def small(text):
    """`text` with each capital as its small letter."""
    return "".join(SMALL.get(character, character) for character in text)


def run(word):
    """A run written `first-last` in hexadecimal, or one code point alone."""
    first, _, last = word.partition("-")
    return int(first, 16), int(last or first, 16)


def words_of(name, line):
    """The words of the line `line` opens in the table `name` of the crate of Unicode's."""
    lines = (UNICODE / name).read_text(encoding="utf-8").splitlines()
    (found,) = [held.split(" ")[1:] for held in lines if held.startswith(f"{line} ")]
    return found


def read():
    """Fills PARTS and SMALL from the tables."""
    PARTS.extend(run(word) for word in words_of("word.txt", "part"))
    for word in words_of("small-letters.txt", "small"):
        capitals, _, letter = word.partition("=")
        first, last = run(capitals)
        for capital in range(first, last + 1):
            SMALL[chr(capital)] = chr(int(letter, 16) + capital - first)


def parted(written):
    """A word as its text and its marks."""
    text, _, marks = written.partition("/")
    return text, marks


def found_as(written, text):
    """Whether `text` is found as the word."""
    held, marks = parted(written)
    return text == held if EXACT in marks else small(text) == held


def check(key, words):
    """Holds the words of one language, with its regions', to what the readers rely on."""
    for written in words:
        text, marks = parted(written)
        assert text and text == unicodedata.normalize("NFC", text), (key, written)
        assert not set(text) & set(" /=\n"), (key, written)
        assert set(marks) <= {EXACT, AMBIGUOUS, STARTING}, (key, written)
        # A word is characters of a word, and may end in one that is none, as `t'` does.
        assert all(is_word(character) for character in text[:-1]), (key, written)
        assert is_word(text[0]), (key, written)
        # A word found in any case is held in small letters.
        assert EXACT in marks or text == small(text), (key, written)
        # Only a capital that tells a word apart tells nothing where a sentence starts.
        starting = EXACT in marks and text[0] != small(text[0])
        assert STARTING not in marks or starting, (key, written)
    # No text is found as two words, so the first word that is found is the only one: neither
    # a word as it is held, nor one without the character it ends in that is of no word.
    for one in words:
        text, _ = parted(one)
        stem = text if is_word(text[-1]) else text[:-1]
        for other in words:
            clash = one is not other and (found_as(other, text) or found_as(other, stem))
            assert not clash, (key, one, other)


def write(name, lines):
    Path(__file__).with_name(name).write_text("".join(f"{line}\n" for line in lines))


def described(written):
    """A word as a vector describes it."""
    text, marks = parted(written)
    return {
        "word": text,
        "exact": EXACT in marks,
        "ambiguous": AMBIGUOUS in marks,
        "ambiguous_at_start": STARTING in marks,
    }


def listed():
    """The vector that asks the words of every key: its language's, and then its own."""
    answers = {}
    for key in sorted(WORDS):
        language = key.split("-")[0]
        keys = [language] if key == language else [language, key]
        answers[key] = {"addressing": "words"}
        for at, kind in enumerate(("formal", "informal")):
            answers[key][kind] = [described(word) for one in keys for word in WORDS[one][at]]
    vector = {
        "component": "locale",
        "case": "address/listed",
        "input": {"address_words": sorted(WORDS)},
        "expect": {"ok": answers},
    }
    VECTOR.parent.mkdir(exist_ok=True)
    VECTOR.write_text(json.dumps(vector, indent=2, ensure_ascii=False) + "\n")


def main(argv):
    if argv:
        print(__doc__, file=sys.stderr)
        return 2
    read()
    for key, (formal, informal) in WORDS.items():
        language = key.split("-")[0]
        assert language in WORDS and language not in ONE_WAY, key
        assert formal or informal, key
        shared = ([], []) if key == language else WORDS[language]
        check(key, shared[0] + shared[1] + formal + informal)
    lines = ["address hand-written", f"one-way {' '.join(sorted(ONE_WAY))}"]
    for key in sorted(WORDS):
        for kind, words in zip(("formal", "informal"), WORDS[key]):
            if words:
                lines.append(f"{kind}-{key} {' '.join(words)}")
    write("address.txt", [*lines, f"ends {ENDS}"])
    listed()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
