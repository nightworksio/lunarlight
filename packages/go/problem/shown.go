package problem

import (
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"regexp"
	"strconv"
	"strings"
)

// How each type is shown, by fmt whatever the verb and by slog. The texts of a
// problem are whatever the application put in: a detail quotes another service,
// and the value of a member is anything. A credential among them is withheld
// by the engine, as it writes the document, and not before. So a problem names
// its code here, and what it says leaves through its fields.

// memberName is the name of a member a document takes.
var memberName = regexp.MustCompile(`^[A-Za-z][A-Za-z0-9_]{0,63}$`)

// shownName is the name of a member, or a question mark where a document takes
// no such name: that may be a value handed over in its place.
func shownName(name string) string {
	if memberName.MatchString(name) {
		return name
	}
	return "?"
}

// String names the code alone.
func (d Declared) String() string { return "Declared(" + d.Code + ")" }

// GoString is as String.
func (d Declared) GoString() string { return d.String() }

// Format writes String, whatever the verb.
func (d Declared) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, d.String()) }

// LogValue is String.
func (d Declared) LogValue() slog.Value { return slog.StringValue(d.String()) }

// String names the member, and not its value.
func (m Member) String() string { return "Member(" + shownName(m.Name) + ")" }

// GoString is as String.
func (m Member) GoString() string { return m.String() }

// Format writes String, whatever the verb.
func (m Member) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, m.String()) }

// MarshalJSON writes String.
func (m Member) MarshalJSON() ([]byte, error) { return json.Marshal(m.String()) }

// LogValue is String.
func (m Member) LogValue() slog.Value { return slog.StringValue(m.String()) }

// String is whether there is a Place, and shows neither it nor the Action.
func (r Remedy) String() string {
	if r.Place != "" {
		return "Remedy(place)"
	}
	return "Remedy()"
}

// GoString is as String.
func (r Remedy) GoString() string { return r.String() }

// Format writes String, whatever the verb.
func (r Remedy) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, r.String()) }

// MarshalJSON writes String.
func (r Remedy) MarshalJSON() ([]byte, error) { return json.Marshal(r.String()) }

// LogValue is String.
func (r Remedy) LogValue() slog.Value { return slog.StringValue(r.String()) }

// String is what the step came to, or a question mark where that is no word of
// this package's, and shows neither its Name nor its Because.
func (s Step) String() string {
	switch s.Came {
	case Done, Skipped, Failed, NotReached:
		return "Step(" + string(s.Came) + ")"
	default:
		return "Step(?)"
	}
}

// GoString is as String.
func (s Step) GoString() string { return s.String() }

// Format writes String, whatever the verb.
func (s Step) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, s.String()) }

// MarshalJSON writes String.
func (s Step) MarshalJSON() ([]byte, error) { return json.Marshal(s.String()) }

// LogValue is String.
func (s Step) LogValue() slog.Value { return slog.StringValue(s.String()) }

// String names the code, whether there is a Detail and the Members by their
// names, and shows no text of any.
//
// A struct that keeps a problem in a field it does not export has it shown field
// by field, as fmt calls no method there: such a struct says itself how it is
// shown.
func (p Problem) String() string {
	shown := []string{p.Declared.Code}
	if p.Detail != "" {
		shown = append(shown, "detail")
	}
	if len(p.Members) > 0 {
		names := make([]string, 0, len(p.Members))
		for _, member := range p.Members {
			names = append(names, shownName(member.Name))
		}
		shown = append(shown, "members=["+strings.Join(names, ", ")+"]")
	}
	return "Problem(" + strings.Join(shown, ", ") + ")"
}

// GoString is as String.
func (p Problem) GoString() string { return p.String() }

// Format writes String, whatever the verb.
func (p Problem) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, p.String()) }

// MarshalJSON writes String: the JSON of a problem is its [Document], which
// leaves out what is not for whoever reads it.
func (p Problem) MarshalJSON() ([]byte, error) { return json.Marshal(p.String()) }

// LogValue is String.
func (p Problem) LogValue() slog.Value { return slog.StringValue(p.String()) }

// String is how long the document is, and the exit code.
func (d Documented) String() string {
	return "Documented(" + strconv.Itoa(len(d.Document)) + " bytes, exit=" + strconv.Itoa(d.Exit) + ")"
}

// GoString is as String.
func (d Documented) GoString() string { return d.String() }

// Format writes String, whatever the verb.
func (d Documented) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, d.String()) }

// LogValue is String.
func (d Documented) LogValue() slog.Value { return slog.StringValue(d.String()) }

// String names the code, and how many times it came.
func (s Said) String() string { return "Said(" + s.Code + ", times=" + strconv.Itoa(s.Times) + ")" }

// GoString is as String.
func (s Said) GoString() string { return s.String() }

// Format writes String, whatever the verb.
func (s Said) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, s.String()) }

// LogValue is String.
func (s Said) LogValue() slog.Value { return slog.StringValue(s.String()) }
