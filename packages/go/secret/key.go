package secret

import (
	"slices"
	"strings"
	"unicode"
)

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

// keyBody is what follows the opening of a vendor's key: the characters
// beside letters and digits it may hold, and how many it has at the least.
type keyBody struct {
	joints string
	least  int
}

// keyPrefixes is what the keys of a vendor open with, and what follows: that
// makes a key of it, though it reads as words. Fewer characters are the rest
// of a name, as in `hf_transfer`. The crate says where each is from.
var keyPrefixes = map[string]keyBody{
	"AIza":        {"_-", 30},
	"AKIA":        {"", 16},
	"ASIA":        {"", 16},
	"ATATT":       {"_=-", 41},
	"ATBB":        {"", 24},
	"GOCSPX-":     {"_-", 10},
	"SG.":         {"._-", 61},
	"cfat_":       {"_-", 40},
	"cfk_":        {"_-", 40},
	"cfoat_":      {"._-", 20},
	"cfut_":       {"_-", 40},
	"doo_v1_":     {"", 64},
	"dop_v1_":     {"", 64},
	"dor_v1_":     {"", 64},
	"gho_":        {"", 20},
	"ghp_":        {"", 20},
	"ghr_":        {"", 20},
	"ghs_":        {"", 20},
	"ghu_":        {"", 20},
	"github_pat_": {"_", 20},
	"glagent-":    {"._-", 20},
	"glcbt-":      {"._-", 20},
	"gldt-":       {"._-", 20},
	"glft-":       {"._-", 20},
	"glimt-":      {"._-", 20},
	"gloas-":      {"._-", 20},
	"glpat-":      {"._-", 20},
	"glptt-":      {"._-", 20},
	"glrt-":       {"._-", 20},
	"glsoat-":     {"._-", 20},
	"hf_":         {"", 34},
	"lin_api_":    {"", 40},
	"lin_oauth_":  {"", 40},
	"mat_":        {"_", 20},
	"mcr_":        {"_", 20},
	"mct_":        {"_", 20},
	"npm_":        {"", 36},
	"pypi-AgEI":   {"_-", 61},
	"rk_live_":    {"", 10},
	"rk_test_":    {"", 10},
	"shpat_":      {"", 32},
	"shpca_":      {"", 32},
	"shppa_":      {"", 32},
	"shprt_":      {"", 32},
	"shpss_":      {"", 32},
	"sk-":         {"", 32},
	"sk-admin-":   {"_-", 20},
	"sk-ant-":     {"_-", 20},
	"sk-proj-":    {"_-", 20},
	"sk-svcacct-": {"_-", 20},
	"sk_live_":    {"", 10},
	"sk_test_":    {"", 10},
	"syt_":        {"_", 20},
	"whsec_":      {"+=", 10},
	"xapp-":       {"-", 10},
	"xoxa-":       {"-", 10},
	"xoxb-":       {"-", 10},
	"xoxc-":       {"-", 10},
	"xoxd-":       {"-", 10},
	"xoxe-":       {"-", 10},
	"xoxo-":       {"-", 10},
	"xoxp-":       {"-", 10},
	"xoxr-":       {"-", 10},
	"xoxs-":       {"-", 10},
	"ya29.":       {"._-", 10},
}

// keyKinded is those of keyPrefixes after which a key says its kind and
// version, `api03-`, before what is counted. Without them, `sk-ant-` opens a
// slug.
var keyKinded = []string{"sk-ant-"}

const (
	// leastKind and mostKind are the fewest and the most letters of a key's
	// kind.
	leastKind = 2
	mostKind  = 8
	// versionLength is the digits of its version.
	versionLength = 2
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
		case isCapital(rune(b)):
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

// readsAsKey answers whether text reads as a key rather than as a name: it
// opens a word with what a vendor's keys open with, or a run of ASCII letters
// and digits in it, with `-`, `_`, `:`, `.`, `=` and `+` between them, is
// drawn at random, or all its runs together are. Another character, a `!` or
// an `é`, percent-encoded or not, ends a run, and hides none.
//
// afterACommitWord is whether forty hexadecimal digits in it are a commit's
// hash.
func readsAsKey(text string, afterACommitWord bool) bool {
	// Most segments are a word or two, and are let go by their length.
	if len(text) < shortestKey {
		return false
	}
	text = parted(text)
	return opensAsAKey(text) || holdsADrawnRun(text, afterACommitWord)
}

// shortestKey is the fewest bytes of a text that reads as a key: those of the
// shortest of keyPrefixes with what follows it, or of a run drawn at random.
var shortestKey = func() int {
	shortest := KeyLength
	for prefix, body := range keyPrefixes {
		shortest = min(shortest, len(prefix)+body.least)
	}
	return shortest
}()

// prefixesByLetter is the keyPrefixes that open with each letter.
var prefixesByLetter = func() map[byte][]string {
	letters := map[byte][]string{}
	for prefix := range keyPrefixes {
		letters[prefix[0]] = append(letters[prefix[0]], prefix)
	}
	return letters
}()

// holdsADrawnRun answers whether a run of text is drawn at random, or all its
// runs together are.
func holdsADrawnRun(text string, afterACommitWord bool) bool {
	// Of one kind of characters, each piece is a word or a number.
	if !isMixed(text) {
		return false
	}
	runs := strings.FieldsFunc(text, func(r rune) bool {
		return r > unicode.MaxASCII || !asciiAlphanumeric(byte(r)) && !joinsPieces(byte(r))
	})
	drawn := func(run string) bool { return isDrawn(run, afterACommitWord) }
	return slices.ContainsFunc(runs, drawn) || len(runs) > 1 && drawn(strings.Join(runs, "_"))
}

// isMixed answers whether text holds two kinds of characters or three, of
// digits, capitals and small letters.
func isMixed(text string) bool {
	digit := strings.ContainsAny(text, "0123456789")
	capital := strings.ContainsFunc(text, func(r rune) bool { return 'A' <= r && r <= 'Z' })
	small := strings.ContainsFunc(text, func(r rune) bool { return 'a' <= r && r <= 'z' })
	return digit && (capital || small) || capital && small
}

// isACommit answers whether text is, whole, written as a commit's hash is.
func isACommit(text string) bool {
	return len(text) == commitLength && holdsOnly(text, isSmallHex)
}

// isSmallHex answers whether b is a hexadecimal digit as a digest is written in.
func isSmallHex(b byte) bool {
	return isHex(b) && !isCapital(rune(b))
}

// opensAsAKey answers whether a word of text opens with one of keyPrefixes,
// and goes on for as long as its keys do.
func opensAsAKey(text string) bool {
	for at := range len(text) {
		if at > 0 && asciiAlphanumeric(text[at-1]) {
			continue
		}
		for _, prefix := range prefixesByLetter[text[at]] {
			body := keyPrefixes[prefix]
			holds := func(b byte) bool { return asciiAlphanumeric(b) || strings.IndexByte(body.joints, b) >= 0 }
			after, ok := strings.CutPrefix(text[at:], prefix)
			if ok && slices.Contains(keyKinded, prefix) {
				after, ok = afterAKind(after)
			}
			if ok && len(after) >= body.least && holdsOnly(after[:body.least], holds) {
				return true
			}
		}
	}
	return false
}

// afterAKind is what follows the kind and the version of a key that text
// opens with, and whether it opens with one.
func afterAKind(text string) (string, bool) {
	letters := 0
	for letters < min(len(text), mostKind) && 'a' <= text[letters] && text[letters] <= 'z' {
		letters++
	}
	rest := text[letters:]
	if letters < leastKind || len(rest) <= versionLength || !holdsOnly(rest[:versionLength], isDigit) || rest[versionLength] != '-' {
		return "", false
	}
	return rest[versionLength+1:], true
}

// isDrawn answers whether run is long, and holds a piece that is long on its
// own and mixes letters with digits or capitals with small letters, or a
// capital, a small letter and a digit, in what is no word. A digest after the
// name of its hash, `sha256:…`, is a name.
func isDrawn(run string, afterACommitWord bool) bool {
	if len(run) < KeyLength {
		return false
	}
	var held kinds
	worded, keyed := false, false
	before := ""
	for _, piece := range pieces(run) {
		commit := afterACommitWord && len(piece) == commitLength
		hash := (commit || namesAHash(before)) && holdsOnly(piece, isSmallHex)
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

// namesAHash answers whether piece is the name of a hash, after which its
// digest stands.
func namesAHash(piece string) bool {
	bits, sha := strings.CutPrefix(upper(piece), "SHA")
	return sha && bits != "" && allDigits(bits) || upper(piece) == "MD5"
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
