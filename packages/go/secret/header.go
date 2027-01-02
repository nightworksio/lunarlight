package secret

import (
	"encoding/json"
	"fmt"
	"log/slog"
)

// Header is a header of a request, whose Value may carry a credential.
type Header struct {
	Name  string
	Value Text
}

// String names the header by its name alone: what was given as plain text
// may be a credential too, as an Authorization is.
func (h Header) String() string { return "Header(" + h.Name + ")" }

// GoString is as String.
func (h Header) GoString() string { return h.String() }

// Format writes String, for every verb.
func (h Header) Format(state fmt.State, _ rune) { shown(state, h.String()) }

// MarshalJSON writes String, as a JSON string.
func (h Header) MarshalJSON() ([]byte, error) { return json.Marshal(h.String()) }

// LogValue is String.
func (h Header) LogValue() slog.Value { return slog.StringValue(h.String()) }
