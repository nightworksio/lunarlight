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
