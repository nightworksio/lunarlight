package secret

import "strings"

// What tells a key from a name where it stands in a path, by its letters
// alone. A key is drawn at random, and a name is written by somebody: a
// title, a slug, a date and a version are made of words and numbers, parted
// by what parts words. So a text is read piece by piece, and what is a word
// or a number says nothing of a key.

const (
	// shortPiece is the most characters of a piece that says nothing of what
	// it stands in: `Q4`, `v2` and `3D` are in titles, and a key is cut as
	// short. The words of a name are as long on the average at the least.
	shortPiece = 3
	// mostNumber is the most digits of a number that ends words written
	// together, `getUserById2`.
	mostNumber = 4
	// commitLength is the length of a commit's hash.
	commitLength = 40
	// joints is what parts the pieces of a name or of a key.
	joints = "_:.=+-"
)

// kinds is the kinds of characters a text holds.
type kinds struct {
	digit, capital, small bool
}

// add adds the kinds text holds.
func (k *kinds) add(text string) {
	for at := range len(text) {
		switch b := text[at]; {
		case isDigit(b):
			k.digit = true
		case isCapital(b):
			k.capital = true
		default:
			k.small = true
		}
	}
}

// isDigit answers whether a byte is an ASCII digit.
func isDigit(b byte) bool { return '0' <= b && b <= '9' }

// joinsPieces answers whether a byte parts the pieces of a name or of a key.
func joinsPieces(b byte) bool { return strings.IndexByte(joints, b) >= 0 }

// holdsOnly answers whether every byte of text is one holds takes.
func holdsOnly(text string, holds func(byte) bool) bool {
	for at := range len(text) {
		if !holds(text[at]) {
			return false
		}
	}
	return true
}

// pieces is the pieces of text, between what joins them.
func pieces(text string) []string {
	var found []string
	start := 0
	for at := range len(text) {
		if joinsPieces(text[at]) {
			found = append(found, text[start:at])
			start = at + 1
		}
	}
	return append(found, text[start:])
}

// readsAsKey answers whether text reads as a key rather than as a name:
// long, of ASCII letters and digits with `-`, `_`, `:`, `.`, `=` and `+`
// between them, and holding a run that is long on its own and mixes letters
// with digits or capitals with small letters, or a capital, a small letter
// and a digit in what is no word. A commit's hash is a name, and so is a
// digest after the name of its hash, `sha256:…`.
func readsAsKey(text string) bool {
	if len(text) < KeyLength || !holdsOnly(text, func(b byte) bool { return asciiAlphanumeric(b) || joinsPieces(b) }) {
		return false
	}
	var held kinds
	worded, keyed := false, false
	before := ""
	for _, piece := range pieces(text) {
		hash := isHash(piece, before)
		before = piece
		long := len(piece) > shortPiece
		switch {
		case hash:
		case isWords(piece):
			worded = worded || long
		case len(piece) >= KeyLength:
			return true
		default:
			keyed = keyed || long
			held.add(piece)
		}
	}
	return held.digit && held.capital && held.small && (keyed || !worded)
}

// isHash answers whether piece is a commit's hash, or a digest after before,
// the name of its hash.
func isHash(piece, before string) bool {
	if !holdsOnly(piece, func(b byte) bool { return isHex(b) && !isCapital(b) }) {
		return false
	}
	bits, sha := strings.CutPrefix(upper(before), "SHA")
	return len(piece) == commitLength || sha && bits != "" && allDigits(bits) || upper(before) == "MD5"
}

// isWords answers whether piece is a number, a word in one case or with a
// capital first, or words written together, `getUserById2`: those are three
// letters long on the average at the least, and what is drawn at random
// changes case sooner.
func isWords(piece string) bool {
	letters := strings.TrimRight(piece, "0123456789")
	if letters == "" {
		return true
	}
	var held kinds
	held.add(letters)
	if held.digit {
		return false
	}
	words, digits := len(segmentWords(letters)), len(piece)-len(letters)
	joined := held.capital && held.small && len(letters) >= shortPiece*words
	return joined && digits <= mostNumber || digits == 0 && words == 1
}
