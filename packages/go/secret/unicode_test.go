package secret

import (
	"fmt"
	"slices"
	"testing"
	"unicode/utf8"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// heldRanges is the ranges of the code points holds takes, each written as
// the crate writes one: `FIRST..LAST` in hexadecimal.
func heldRanges(holds func(rune) bool) []string {
	var ranges [][2]rune
	for r := rune(0); r <= utf8.MaxRune; r++ {
		if !holds(r) {
			continue
		}
		if last := len(ranges) - 1; last >= 0 && ranges[last][1]+1 == r {
			ranges[last][1] = r
		} else {
			ranges = append(ranges, [2]rune{r, r})
		}
	}
	written := make([]string, 0, len(ranges))
	for _, held := range ranges {
		written = append(written, fmt.Sprintf("%04X..%04X", held[0], held[1]))
	}
	return written
}

// The words a path segment is read by are the crate's.
func TestTheWordsOfASegmentAreTheCrates(t *testing.T) {
	for _, one := range []struct {
		crate, key string
		own        []string
	}{
		{"secret", "COMMIT_WORDS", commitWords},
		{"secret", "KEY_NAMES", keyNames},
		{"secret", "SEGMENT_WORDS", namingWords},
		{"redact", "CREDENTIAL_ENDINGS", credentialEndings},
	} {
		crates, ok := vectors.Texts(vectors.Tables(t, one.crate)[one.key])
		if !ok || !slices.Equal(one.own, crates) {
			t.Errorf("%s is %v, and the crate's %v", one.key, one.own, crates)
		}
	}
}

// What tells a key from a name is the crate's.
func TestThePiecesOfAKeyAreTheCrates(t *testing.T) {
	pieces, ok := vectors.Tables(t, "secret")["KEY_PIECES"].(map[string]any)
	if !ok || pieces["JOINTS"] != joints {
		t.Fatalf("the joints are %q, and the crate's %v", joints, pieces["JOINTS"])
	}
	for key, own := range map[string]int64{"COMMIT": commitLength, "MOST_NUMBER": mostNumber, "SHORT": shortPiece} {
		if crates, ok := vectors.Int(pieces[key]); !ok || crates != own {
			t.Errorf("%s is %d, and the crate's %v", key, own, pieces[key])
		}
	}
	prefixes, ok := vectors.Tables(t, "secret")["KEY_PREFIXES"].(map[string]any)
	if !ok || len(prefixes) != len(keyPrefixes) {
		t.Fatalf("there are %d prefixes, and the crate has %d", len(keyPrefixes), len(prefixes))
	}
	if kinded, _ := vectors.Tables(t, "secret")["KEY_KINDED"].([]any); len(kinded) != len(keyKinded) || kinded[0] != keyKinded[0] {
		t.Errorf("a kind follows %v, and the crate's %v", keyKinded, kinded)
	}
	for prefix, own := range keyPrefixes {
		crates, _ := prefixes[prefix].(map[string]any)
		if least, ok := vectors.Int(crates["least"]); !ok || least != int64(own.least) || crates["joints"] != own.joints {
			t.Errorf("what follows %s is %v, and the crate's %v", prefix, own, crates)
		}
	}
}

// Every code point is alphabetic, lowercase, a number and white space
// exactly where the crate's Rust says, whatever Unicode the Go that runs
// this knows.
func TestEveryCodePointIsReadAsTheCrateReadsIt(t *testing.T) {
	tables := vectors.Tables(t, "secret")
	if tables["UNICODE_VERSION"] != unicodeVersion {
		t.Fatalf("the tables are Unicode %s, and the crate's %v", unicodeVersion, tables["UNICODE_VERSION"])
	}
	for key, holds := range map[string]func(rune) bool{
		"ALPHABETIC":  isAlphabetic,
		"LOWERCASE":   isLowercase,
		"NUMERIC":     isNumeric,
		"WHITE_SPACE": isWhite,
	} {
		crates, ok := vectors.Texts(tables[key])
		if !ok {
			t.Fatalf("the tables hold no texts under %s", key)
		}
		own := heldRanges(holds)
		if slices.Equal(own, crates) {
			continue
		}
		at := 0
		for at < min(len(own), len(crates)) && own[at] == crates[at] {
			at++
		}
		t.Errorf("%s differs from the crate's from its range %d on", key, at)
	}
}
