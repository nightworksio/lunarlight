package secret_test

import (
	"strings"
	"testing"
	"unicode/utf8"

	"github.com/nightworksio/lunarlight-go/secret"
)

// A credential's name, whole and in small letters, is a setting whatever
// follows it; capitalised, or a longer word, it opens a sentence.
func TestAPassphraseUnderACredentialsNameInSmallLettersIsWithheldWhole(t *testing.T) {
	for line, shown := range map[string]string{
		"password: correct horse battery staple": "password: " + secret.Redacted,
		"passphrase=correct horse battery":       "passphrase= " + secret.Redacted,
		"tokens: two words":                      "tokens: " + secret.Redacted,
	} {
		if got := secret.Withheld(line); got != shown {
			t.Errorf("%q is shown as %q, not %q", line, got, shown)
		}
	}
	for _, line := range []string{
		"Password: the account is locked until tomorrow",
		"Secret: the vault answered nothing",
		"session: the cookie had expired",
		"passwordless: the link was sent",
	} {
		if got := secret.Withheld(line); got != line {
			t.Errorf("a sentence lost its words: %q is shown as %q", line, got)
		}
	}
}

// A JWT is known by the `.` after its claims, which is past what an excerpt
// reads, so the word that runs past it is the marker.
func TestAWordThatRunsPastWhatIsReadIsWithheldWhereTheExcerptReachesIt(t *testing.T) {
	token := "eyJhbGciOiJIUzI1NiJ9.eyJ" + strings.Repeat("x", 1100) + ".c2lnbmF0dXJl"
	worded, _ := secret.NewWithholder("(set, not shown)")
	for _, c := range []struct {
		said  string
		most  uint
		shown string
		by    *secret.Withholder
	}{
		{"refused " + token, 256, "refused " + secret.Redacted, nil},
		{"refused " + token, 5, "refus", nil},
		{strings.Repeat("z", 2000), 300, secret.Redacted, nil},
		{strings.Repeat("z", 2000), 300, "(set, not shown)", worded},
	} {
		if got := c.by.Excerpt(c.said, c.most); got != c.shown {
			t.Errorf("an excerpt of %d of %q is %q, not %q", c.most, c.said[:16], got, c.shown)
		}
	}
}

// What is read ends in white space, of one byte or of several, or is all
// there is: its last word is whole.
func TestATextWhoseReadEndsInWhiteSpaceOrThatEndsThereKeepsItsLastWord(t *testing.T) {
	for _, space := range []string{" ", "\u3000"} {
		read := "refused https://ana:" + strings.Repeat("x", 986) + "@host.example and" + space
		if utf8.RuneCountInString(read) != 1024 {
			t.Fatalf("what is read is %d characters", utf8.RuneCountInString(read))
		}
		// A line with a credential in it is written again without the
		// space at its end.
		shown := "refused https://" + secret.Redacted + "@host.example and"
		if got := secret.Excerpt(read+"tail", 256); got != shown {
			t.Errorf("an excerpt is %q, not %q", got, shown)
		}
	}
	ended := "refused https://ana:" + strings.Repeat("x", 900) + "@host.example tail"
	if got := secret.Excerpt(ended, 256); got != "refused https://"+secret.Redacted+"@host.example tail" {
		t.Errorf("a text read whole lost its last word: %q", got)
	}
}

func TestAStrictReadingWithholdsWhatOnlyMayBeACredential(t *testing.T) {
	plain, _ := secret.NewWithholder(secret.Redacted)
	strict := plain.Strict()
	if plain.IsStrict() || !strict.IsStrict() || !strict.Strict().IsStrict() {
		t.Error("a withholder does not say how it reads")
	}
	if got := plain.PathWithoutCredentials("/rsskey/x"); got != "/rsskey/x" {
		t.Errorf("the rules alone show %q", got)
	}
	if got := strict.PathWithoutCredentials("/rsskey/x"); got != "/rsskey/"+secret.Redacted {
		t.Errorf("a strict reading shows %q", got)
	}
}

// Every segment that the rules withhold, a strict reading withholds too,
// whatever stands in front of it.
func TestWhatTheRulesWithholdAStrictReadingWithholdsToo(t *testing.T) {
	parts := []string{"monkey", "deploy-token", "token", "x", "commit", "", "auth", "4f3c2b1a4f3c2b1a4f3c", strings.Repeat("0123456789", 4)}
	plain, _ := secret.NewWithholder(secret.Redacted)
	strict := plain.Strict()
	for at := range len(parts) * len(parts) * len(parts) * len(parts) {
		path := ""
		for rest, count := at, 0; count < 4; rest, count = rest/len(parts), count+1 {
			path += "/" + parts[rest%len(parts)]
		}
		shown := strings.Split(plain.PathWithoutCredentials(path), "/")
		more := strings.Split(strict.PathWithoutCredentials(path), "/")
		if len(shown) != len(more) {
			t.Fatalf("%q has other segments: %q, %q", path, shown, more)
		}
		for place, part := range more {
			if part != shown[place] && part != secret.Redacted {
				t.Errorf("%q shows %q strictly and %q otherwise", path, part, shown[place])
			}
		}
	}
}

// A project words its own marker, and a front of one is a password somebody
// has.
func TestAFrontOfAProjectsOwnMarkerIsAValue(t *testing.T) {
	hidden, _ := secret.NewWithholder("hidden")
	for line, shown := range map[string]string{
		"password: hid":      "password: hidden",
		"refused: api_key=h": "refused: api_key=hidden",
		"password: hidden":   "password: hidden",
	} {
		if got := hidden.Withheld(line); got != shown {
			t.Errorf("%q is shown as %q, not %q", line, got, shown)
		}
	}
}
