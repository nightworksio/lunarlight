package messageformat

import (
	"context"
	"errors"
	"slices"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "messageformat"

// functionErrorKinds is the kinds of error an application's function
// fails by, MF2's five, in the crate's order.
var functionErrorKinds = []string{
	"bad_selector",
	"bad_operand",
	"bad_option",
	"bad_variant_key",
	"unsupported_operation",
}

// FunctionErrorKinds is the kinds of error an application's function
// fails by.
func FunctionErrorKinds() []string { return slices.Clone(functionErrorKinds) }

// Problem is something wrong with a message, by its kind and its place: the
// line its first byte is on, from 1, and its bytes of UTF-8 from Start to
// End. A message's lines end at \n, \r\n and a lone \r, and a Plural-Forms
// header's at \n and \r\n, as gettext splits it.
type Problem struct {
	Kind  string `json:"kind"`
	Line  int    `json:"line"`
	Start int    `json:"start"`
	End   int    `json:"end"`
}

// Finding is what someone should look at in a message: its kind, the name
// it is about, its place, and for a slip of a key the category it meant,
// which is empty otherwise.
type Finding struct {
	Kind  string `json:"kind"`
	Name  string `json:"name"`
	Start int    `json:"start"`
	End   int    `json:"end"`
	Meant string `json:"meant,omitempty"`
}

// Argument is an argument of a message: the kinds of value it is taken
// for, and the first place it stands.
type Argument struct {
	Kinds []string `json:"kinds"`
	Start int      `json:"start"`
	End   int      `json:"end"`
}

// UnreadableError is a message or a Plural-Forms field that cannot be
// read, with every problem found in it; its kind is the first's.
type UnreadableError struct {
	said *lunarlight.Error
	// Problems is every problem found, in their order.
	Problems []Problem
}

// Kind is the first problem's kind.
func (e *UnreadableError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *UnreadableError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *UnreadableError) Unwrap() error { return e.said }

// UnevaluableError is a Plural-Forms expression that has no value for a
// count: `division_by_zero` or `too_deep`.
type UnevaluableError struct {
	said *lunarlight.Error
}

// Kind is `division_by_zero` or `too_deep`.
func (e *UnevaluableError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *UnevaluableError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *UnevaluableError) Unwrap() error { return e.said }

// FunctionError is what an application's function answers where it cannot
// answer, by one of [FunctionErrorKinds], such as `bad_operand`: the message
// is written with the error, as it is for a function of the engine's own.
type FunctionError struct {
	kind string
}

// NewFunctionError is the refusal of kind, which is one of
// [FunctionErrorKinds].
func NewFunctionError(kind string) (*FunctionError, error) {
	if !slices.Contains(functionErrorKinds, kind) {
		return nil, lunarlight.NewError(lunarlight.Request, kind+" is no kind of error a function gives", nil)
	}
	return &FunctionError{kind: kind}, nil
}

// Kind is the kind of error.
func (e *FunctionError) Kind() string { return e.kind }

// Error is the kind of error.
func (e *FunctionError) Error() string { return e.kind }

// problems is the problems a failure's detail lists under `errors`.
func problems(detail map[string]any) []Problem {
	listed, _ := detail["errors"].([]any)
	found := make([]Problem, 0, len(listed))
	for _, one := range listed {
		held, _ := one.(map[string]any)
		kind, _ := held["kind"].(string)
		found = append(found, Problem{
			Kind:  kind,
			Line:  number(held["line"]),
			Start: number(held["start"]),
			End:   number(held["end"]),
		})
	}
	return found
}

// number is a whole number a failure's detail writes.
func number(value any) int {
	written, ok := value.(interface{ Int64() (int64, error) })
	if !ok {
		return 0
	}
	whole, _ := written.Int64()
	return int(whole)
}

// isEngines answers whether said is of a kind every package answers.
func isEngines(said *lunarlight.Error) bool {
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return true
	default:
		return false
	}
}

// unreadable is a refusal to read as an [*UnreadableError].
func unreadable(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) || isEngines(said) {
		return err
	}
	return &UnreadableError{said: said, Problems: problems(said.Detail())}
}

// The kinds the engine refuses a number or a count that is none with:
// what was handed over cannot be read, which is a request, refused in the
// words the engine says it in.
const (
	notANumber = "not_a_number"
	notACount  = "not_a_count"
)

// raised is a refusal to evaluate as an [*UnevaluableError], a number or a
// count that is none as an error of kind [lunarlight.Request], and any
// other failure as it is.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case "division_by_zero", "too_deep":
		return &UnevaluableError{said: said}
	case notANumber, notACount:
		return lunarlight.NewError(lunarlight.Request, said.Error(), said.Detail())
	default:
		return err
	}
}

// IsFunctionError answers whether kind names an error an application's
// function may answer with.
func IsFunctionError(ctx context.Context, kind string) (bool, error) {
	is, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_messageformat_is_function_error", f.Text(kind), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
	return is, raised(err)
}

// Number is a number as MF2 writes one, held as its text, so that `1.0`
// stays `1.0`: `1e3` is `1000`.
type Number struct {
	text string
}

// ParseNumber is the number text writes. It refuses, with an error of kind
// [lunarlight.Request], a text that writes no number, or one with more
// digits than a message takes.
func ParseNumber(ctx context.Context, text string) (Number, error) {
	written, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_messageformat_number", f.Text(text), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
	if err != nil {
		return Number{}, raised(err)
	}
	return Number{text: written}, nil
}

// String is the number, as MF2 writes it.
func (n Number) String() string { return n.text }

// Syntax is the syntax a message is written in.
type Syntax string

// The syntaxes.
const (
	// MF1 is ICU MessageFormat.
	MF1 Syntax = "mf1"
	// MF2 is MessageFormat 2.
	MF2 Syntax = "mf2"
)

// Message is a message that was read, and has nothing wrong with it.
type Message struct {
	handle *native.Handle
}

// Parse is the message text writes, in syntax. It refuses a message that
// has something wrong with it with an [*UnreadableError] that lists every
// problem, and another syntax with an error of kind [lunarlight.Request].
func Parse(ctx context.Context, text string, syntax Syntax) (*Message, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_message_parse", f.Text(text), f.Text(string(syntax)), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_message_free")
	})
	if err != nil {
		return nil, unreadable(err)
	}
	return &Message{handle: handle}, nil
}

// Close frees the message now, rather than when it is no longer reached.
func (m *Message) Close() { m.handle.Close() }

// Arguments is its arguments, by name.
func (m *Message) Arguments(ctx context.Context) (map[string]Argument, error) {
	arguments, err := native.Run(ctx, component, func(f *native.Frame) (map[string]Argument, error) {
		if _, err := f.Call("lunarlight_message_arguments", f.Handle(m.handle), f.OutBuffer()); err != nil {
			return nil, err
		}
		arguments := map[string]Argument{}
		return arguments, f.TakeJSON(&arguments)
	})
	return arguments, raised(err)
}

// findings is the findings the call that wrote OutBuffer answers.
func findings(f *native.Frame) ([]Finding, error) {
	found := []Finding{}
	return found, f.TakeJSON(&found)
}

// Check is what someone should look at in it, written for locale. It
// refuses a locale that is no language tag with an error of kind
// [lunarlight.Request].
func (m *Message) Check(ctx context.Context, locale string) ([]Finding, error) {
	found, err := native.Run(ctx, component, func(f *native.Frame) ([]Finding, error) {
		if _, err := f.Call("lunarlight_message_check", f.Handle(m.handle), f.Text(locale), f.OutBuffer()); err != nil {
			return nil, err
		}
		return findings(f)
	})
	return found, raised(err)
}

// Compare is what someone should look at in it, as a translation of
// source.
func (m *Message) Compare(ctx context.Context, source *Message) ([]Finding, error) {
	found, err := native.Run(ctx, component, func(f *native.Frame) ([]Finding, error) {
		if _, err := f.Call("lunarlight_message_compare", f.Handle(m.handle), f.Handle(source.handle), f.OutBuffer()); err != nil {
			return nil, err
		}
		return findings(f)
	})
	return found, raised(err)
}
