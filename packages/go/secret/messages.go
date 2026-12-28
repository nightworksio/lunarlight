// Code generated from `messages/en.toml` by `lunarlight-check messages --write`. DO NOT EDIT.

package secret

// What this package says to a person, each message a function of its arguments
// that answers its English, a private argument in it too. A test fails where
// the crate's catalog says another thing.

// misdirectedHostless: A secret can be bound to hosts, the only ones it may be sent to.
func misdirectedHostless() string {
	return "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds"
}

// misdirectedUnlisted: The host is where the request was to go.
func misdirectedUnlisted(host string) string {
	return "a secret bound to hosts goes to no other, and " + host + " is not one of them"
}

// misdirectedPlain: The host is where the request was to go, unencrypted.
func misdirectedPlain(host string) string {
	return "a secret bound to hosts goes over https alone, and the request to " + host + " is plain http"
}

// misdirectedNamed: The refusal is one of the messages above, for a secret that has a name.
func misdirectedNamed(refusal string, name string) string {
	return refusal + ", in the secret " + name
}
