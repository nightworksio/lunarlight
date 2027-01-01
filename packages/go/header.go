package lunarlight

import (
	"fmt"
	"io"
	"log/slog"
	"strconv"
)

// Header is one header of a request or of an answer, as it is sent: its
// Name, in any case, and its Value. A list of them keeps their order, and
// may hold one name more than once. A header whose value is made of a
// secret is a [github.com/nightworksio/lunarlight-go/secret.Header].
type Header struct {
	Name  string
	Value string
}

// String names the header by its name and the length of its value, which
// may be a signature, a cookie or a token. Its JSON is the two as they are,
// for whoever keeps a request to read it later.
func (h Header) String() string {
	return "Header(" + h.Name + ", " + strconv.Itoa(len(h.Value)) + " bytes)"
}

// GoString is as String.
func (h Header) GoString() string { return h.String() }

// Format writes String, whatever the verb.
func (h Header) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, h.String()) }

// LogValue is String.
func (h Header) LogValue() slog.Value { return slog.StringValue(h.String()) }
