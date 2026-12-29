package secret_test

import (
	"testing"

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
