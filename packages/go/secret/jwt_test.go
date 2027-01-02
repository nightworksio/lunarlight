package secret

import (
	"regexp"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// product calls each with every text of count of pieces, in order.
func product(pieces []string, count int, each func(string)) {
	if count == 0 {
		each("")
		return
	}
	product(pieces, count-1, func(before string) {
		for _, piece := range pieces {
			each(before + piece)
		}
	})
}

// Every text of up to four of the crate's pieces of a token is taken out
// by the withholder exactly where Go's own reading of the pattern finds a
// token, so the rule it reads and the pattern it hands out are one.
func TestTheJWTPatternFindsWhatTheWithholderFinds(t *testing.T) {
	pieces, ok := vectors.Texts(vectors.Tables(t, "secret")["JWT_PIECES"])
	if !ok || len(pieces) == 0 {
		t.Fatal("the tables hold no pieces of a token")
	}
	pattern := regexp.MustCompile(JWT)
	withholder, _ := NewWithholder("#")
	for count := 1; count <= 4; count++ {
		product(pieces, count, func(text string) {
			var found strings.Builder
			at := 0
			for _, match := range pattern.FindAllStringSubmatchIndex(text, -1) {
				found.WriteString(text[at:match[2]])
				found.WriteString("#")
				at = match[1]
			}
			found.WriteString(text[at:])
			if shown := withholder.withoutTokens(text); shown != found.String() {
				t.Fatalf("%q: the withholder shows %q, and the pattern finds %q", text, shown, found.String())
			}
		})
	}
}

// A token behind a name glued to it, or after JSON's escape, is withheld, and
// a run of starts glued one to the next is read once.
func TestAJWTBehindAGluedNameIsWithheldAndItsRunReadOnce(t *testing.T) {
	const token = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl"
	withholder, _ := NewWithholder("#")
	for _, pair := range [][2]string{
		{"cookie session-" + token, "cookie session-#"},
		{"my_app-session_" + token, "my_app-session_#"},
		{"a_b-c_d-" + token, "a_b-c_d-" + token},
		{"_b-c_d-" + token, "_b-c_d-" + token},
		{"b--d-" + token, "b--d-#"},
		{"a_b-c_d é-" + token, "a_b-c_d é-#"},
		{`{\u0022jwt\u0022:\u0022` + token + `\u0022}`, `{\u0022jwt\u0022:\u0022#\u0022}`},
		{`\u002` + token, `\u002` + token},
		{"x1234" + token, "x1234" + token},
	} {
		if got := withholder.withoutTokens(pair[0]); got != pair[1] {
			t.Errorf("%q: %q, not %q", pair[0], got, pair[1])
		}
	}
	for _, text := range []string{
		strings.Repeat("-eyJ_eyJ", 100_000),
		strings.Repeat("a-eyJhbGciOiIifQ", 50_000) + ".eyJ",
	} {
		if got := withholder.withoutTokens(text); got != text {
			t.Errorf("a run of %d bytes is not kept", len(text))
		}
	}
}
