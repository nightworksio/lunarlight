package secret_test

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

// longest is the longest one text may take, where its time is not held to
// that of a shorter one.
const longest = 5 * time.Second

// alone is the longest one text may take where no race detector watches. A
// stranger's text that is read once may not cost seconds either.
const alone = 2 * time.Second

// growth is the most times longer a text four times as long may take, as it
// does where every line is counted and every race is looked for: one read
// again for each piece takes sixteen times as long.
const growth = 10

// readIn is how long a text of piece, many times over behind as much of front
// and each size bytes long, takes to read in every way a text is read.
func readIn(front, piece string, size int) time.Duration {
	text := strings.Repeat(front, size) + strings.Repeat(piece, size/len(piece))
	start := time.Now()
	_ = secret.Withheld(text)
	_ = secret.WithheldText(text)
	_ = secret.TextOf(secret.Plain("https://a/" + text)).WithoutCredentials()
	_ = secret.PathWithoutCredentials(text)
	return time.Since(start)
}

// readOnce fails where a text of piece behind front is read again for each.
func readOnce(t *testing.T, front, piece string) {
	t.Helper()
	took := readIn(front, piece, long)
	if !raced {
		if took > alone {
			t.Errorf("%q behind %q took %s", piece, front, took)
		}
		return
	}
	if took > longest && took > growth*readIn(front, piece, long/4) {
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
