package secret

import (
	"strings"
	"testing"
)

// mostLooked is the most that is looked at for each byte: once by each that
// looks, and where one ends.
const mostLooked = 18

// The logins of a long text are found without looking at a byte of it again
// and again.
func TestATextOfManyAddressesIsLookedAtOnce(t *testing.T) {
	for _, piece := range []string{"://", "a:b", "@", "1:1", "a:b/@", "%3A%2F%2Fa:1", " ", "[", "?"} {
		text := strings.Repeat(piece, 65_536/len(piece))
		found := loginsOf(text)
		for start := range len(text) {
			found.ends(start)
		}
		if looked := found.looked(); looked > mostLooked*len(text) {
			t.Errorf("%q: %d bytes were looked at of %d", piece, looked, len(text))
		}
	}
}
