//go:build !race

package secret_test

// How long a text takes is asked where no race detector watches: one makes each
// byte read cost many times what it does, and by how much is a matter of what
// else the machine does. The vector repeated/pieces has the same texts read
// under it.

import (
	"strings"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
)

// long is how long a text is, in bytes. It is read in a small part of
// longest, and in many times it once for each piece.
const long = 200_000

// longest is the longest one text may take.
const longest = 2 * time.Second

// readOnce fails where a text of piece, many times over behind as much of front
// and each long, is read again for each: it is read in every way a text is.
func readOnce(t *testing.T, front, piece string) {
	t.Helper()
	text := strings.Repeat(front, long) + strings.Repeat(piece, long/len(piece))
	start := time.Now()
	_ = secret.Withheld(text)
	_ = secret.WithheldText(text)
	_ = secret.TextOf(secret.Plain("https://a/" + text)).WithoutCredentials()
	_ = secret.PathWithoutCredentials(text)
	if took := time.Since(start); took > longest {
		t.Errorf("%q behind %q took %s", piece, front, took)
	}
}

// A text is a stranger's, and one that is read again for each piece of it
// costs the square of its length.
func TestALongTextIsReadOnceWhateverItRepeats(t *testing.T) {
	asked := 0
	for _, one := range vectors.Read(t, "secret") {
		if !strings.HasPrefix(one.Name, "repeated/") {
			continue
		}
		given, _, err := vectors.Vector(one.Text, "secret", one.Name)
		if err != nil {
			t.Fatal(err)
		}
		pieces, ok := vectors.Texts(given["repeated"])
		if !ok {
			t.Fatalf("%s holds no pieces", one.Name)
		}
		for _, piece := range pieces {
			for _, front := range []string{"", "a"} {
				readOnce(t, front, piece)
				asked++
			}
		}
	}
	if asked == 0 {
		t.Fatal("no piece was asked")
	}
}
