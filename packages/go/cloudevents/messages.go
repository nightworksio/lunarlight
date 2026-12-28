// Code generated from `messages/en.toml` by `lunarlight-check messages --write`. DO NOT EDIT.

package cloudevents

// What this package says to a person, each message a function of its arguments
// that answers its English, a private argument in it too. A test fails where
// the crate's catalog says another thing.

// kindCharacters: An attribute is a name with a value that says something of an event.
func kindCharacters() string {
	return "the attribute holds a character none may hold"
}

// kindData: The data is that of an event. A media type says what kind of data something is, such as text/plain.
func kindData() string {
	return "the data is not of its media type"
}

// partAttribute: What is one of the messages under `kind`. The attribute is the name of the one it is about.
func partAttribute(attribute, what string) string {
	return attribute + ": " + what
}
