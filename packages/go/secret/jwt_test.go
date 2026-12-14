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
				t.Errorf("%q: the withholder shows %q, and the pattern finds %q", text, shown, found.String())
			}
		})
	}
}
