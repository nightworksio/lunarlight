package secret

import (
	"slices"
	"strings"
	"testing"
)

// A segment's words end where a capital opens the next: after a letter that
// is none, and before one, where it is the last of several. The last byte of
// À is 0x80, the first past ASCII.
func TestASegmentsWordsEndWhereACapitalOpensTheNext(t *testing.T) {
	for segment, want := range map[string][]string{
		"":              nil,
		"-2_":           nil,
		"a":             {"a"},
		"A":             {"A"},
		"Ab":            {"Ab"},
		"aB":            {"a", "B"},
		"ABc":           {"A", "Bc"},
		"APIKeys2":      {"API", "Keys"},
		"-api_key":      {"api", "key"},
		"Z2z":           {"Z", "z"},
		"CléÀla":        {"CléÀla"},
		"ÀB":            {"À", "B"},
		"userIDAndName": {"user", "ID", "And", "Name"},
	} {
		if got := segmentWords(segment); !slices.Equal(got, want) {
			t.Errorf("the words of %q are %q, not %q", segment, got, want)
		}
	}
}

// A strict reading takes a run for a key from its twentieth character on,
// where it holds a digit and a letter, and keeps what stands around it.
func TestARunOfLettersAndDigitsIsAKeyFromItsTwentiethCharacter(t *testing.T) {
	letters := strings.Repeat("a", shortestRun-1)
	for text, want := range map[string]string{
		"":                      "",
		"-":                     "-",
		letters[1:] + "9":       letters[1:] + "9",
		letters + "9":           "#",
		"9" + letters:           "#",
		letters + "a":           letters + "a",
		strings.Repeat("9", 20): strings.Repeat("9", 20),
		"x-" + letters + "0é--": "x-#é--",
		letters + "9.9b":        "#.9b",
	} {
		if got := withoutRunsIn(text, "#"); got != want {
			t.Errorf("%q is shown as %q, not %q", text, got, want)
		}
	}
}

// What is read of a text ends within a word, or after its white space: the
// word is the marker, and the white space in front of it stays, one that
// opens the text too.
func TestTheLastWordOfWhatIsReadIsTheMarkerAndTheWhiteSpaceBeforeItStays(t *testing.T) {
	withholder, _ := NewWithholder("#")
	for read, want := range map[string]string{
		"":            "",
		"word":        "#",
		" word":       " #",
		"\u3000word":  "\u3000#",
		"two words":   "two #",
		"two words ":  "two words ",
		"a  b\u3000c": "a  b\u3000#",
	} {
		if got := withholder.withoutLastWord(read); got != want {
			t.Errorf("%q is shown as %q, not %q", read, got, want)
		}
	}
}

// A marker of several words is part of one word, wherever it stands in it.
func TestTheWordsOfALineHoldTheMarkerWhole(t *testing.T) {
	const marker = "(set, not shown)"
	withholder, _ := NewWithholder(" " + marker + " ")
	for line, want := range map[string][]string{
		"":                                {},
		" \u3000 ":                        {},
		"a":                               {"a"},
		" a  b\u3000c ":                   {"a", "b", "c"},
		marker:                            {marker},
		marker + " a":                     {marker, "a"},
		"a" + marker + marker + "b c":     {"a" + marker + marker + "b", "c"},
		"a " + marker + "\u3000" + marker: {"a", marker, marker},
		"(set, not":                       {"(set,", "not"},
	} {
		if got := withholder.words(line); !slices.Equal(got, want) {
			t.Errorf("the words of %q are %q, not %q", line, got, want)
		}
	}
}

// An escape is read where all of it is there, and one past ASCII is no
// character of its own: its digits are none of the text's.
func TestAnEscapeIsReadOnceAndWhereItIsWhole(t *testing.T) {
	for _, one := range []struct{ text, stands, parted string }{
		{"%3Aa%3", ":a%3", "%3Aa%3"},
		{"%253A", "%3A", "%253A"},
		{"%7e%80%zz", "~%80%zz", "%7e %zz"},
		{"a%C3%A9", "a%C3%A9", "a  "},
		{"%8", "%8", "%8"},
	} {
		if got := standsFor(one.text); got != one.stands {
			t.Errorf("%q stands for %q, not %q", one.text, got, one.stands)
		}
		if got := parted(one.text); got != one.parted {
			t.Errorf("%q is parted as %q, not %q", one.text, got, one.parted)
		}
	}
}
