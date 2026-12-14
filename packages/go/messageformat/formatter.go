package messageformat

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"slices"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// Call is a call of an application's function, as the engine asks it: the
// function's Name, the Locale, the resolved Operand or nil, the Options by
// name, and the names of those whose value is a variable's.
type Call struct {
	Name     string         `json:"name"`
	Locale   string         `json:"locale"`
	Operand  map[string]any `json:"operand"`
	Options  map[string]any `json:"options"`
	Variable []string       `json:"variable"`
}

// Resolved is what an application's function resolves a call to: the Value
// another function is given, how it is written as Text, or TextError where
// it cannot be, the Options another function is given with it, the keys it
// Chooses best first (nil where it chooses none, and empty where none
// matches), its Direction, `ltr` or `rtl`, and the kinds of the Errors
// wrong with it though there is an answer. Only Value and Text or
// TextError are needed.
type Resolved struct {
	Value     any            `json:"value"`
	Text      *string        `json:"text,omitempty"`
	TextError string         `json:"text_error,omitempty"`
	Options   map[string]any `json:"options,omitempty"`
	Chooses   []string       `json:"chooses"`
	Direction string         `json:"direction,omitempty"`
	Errors    []string       `json:"errors,omitempty"`
}

// Function is an application's function: what it resolves a call to, nil
// where it has no function of that name, or a [*FunctionError] to refuse
// the call. Any other error gives the writing of the message up, and is
// what [Formatter.Format] answers.
//
// It may be called from the goroutine that formats while the engine is let
// go of, and may call this package itself.
type Function func(call Call) (*Resolved, error)

// Formatted is a message as it was written: its Text, its Parts, a text
// itself and every other an object of one of `value`, `isolate`,
// `fallback`, `open`, `close` and `standalone`, and the Problems found
// while writing it.
type Formatted struct {
	Text     string    `json:"text"`
	Parts    []any     `json:"parts"`
	Problems []Problem `json:"errors"`
}

// Formatter writes messages for a locale.
//
// Unless an isolate is set, the characters that keep the direction of a
// value from moving the text around it are written in MF2 and not in MF1.
// Functions are the application's own: one that answers every function the
// engine has not of its own, or each by its name. A function is asked again
// with the same call each time the message is written, so it answers the
// same.
type Formatter struct {
	locale   string
	isolate  *bool
	named    any
	function Function
}

// NewFormatter is what writes messages for locale, with none of the
// application's functions.
func NewFormatter(locale string) *Formatter {
	return &Formatter{locale: locale, named: []string{}}
}

// WithIsolate is the same, writing the characters that keep a value's
// direction where isolate, and not where it is false.
func (f *Formatter) WithIsolate(isolate bool) *Formatter {
	made := *f
	made.isolate = &isolate
	return &made
}

// WithFunction is the same, asking function of every function the engine
// has not of its own.
func (f *Formatter) WithFunction(function Function) *Formatter {
	made := *f
	made.named, made.function = true, function
	return &made
}

// WithFunctions is the same, asking each of functions by its name.
func (f *Formatter) WithFunctions(functions map[string]Function) *Formatter {
	table := maps.Clone(functions)
	made := *f
	made.named = slices.Sorted(maps.Keys(table))
	made.function = func(call Call) (*Resolved, error) {
		function, ok := table[call.Name]
		if !ok {
			return nil, nil
		}
		return function(call)
	}
	return &made
}

// value is a value of a message as the engine reads one: a text, a list of
// texts, or a number.
func value(given any) (any, error) {
	switch held := given.(type) {
	case string, []string, json.Number:
		return held, nil
	case Number:
		return map[string]any{"number": held.text}, nil
	case int, int8, int16, int32, int64, uint, uint8, uint16, uint32, uint64, float32, float64:
		return held, nil
	default:
		return nil, lunarlight.NewError(lunarlight.Request,
			fmt.Sprintf("a message takes a text, a list of texts or a number, not %T", given), nil)
	}
}

// Format is message written with arguments, by name: each a string, a
// []string, a [Number], or a number of Go's, which is written as
// encoding/json writes it, so that one whose spelling matters, such as
// `1.0`, is a Number. It refuses a locale that is no language tag with an
// error of kind [lunarlight.Request].
func (f *Formatter) Format(message *Message, arguments map[string]any) (Formatted, error) {
	values := map[string]any{}
	for name, given := range arguments {
		held, err := value(given)
		if err != nil {
			return Formatted{}, err
		}
		values[name] = held
	}
	request := map[string]any{"locale": f.locale, "arguments": values, "functions": f.named}
	if f.isolate != nil {
		request["isolate"] = *f.isolate
	}
	task := native.Task{
		Question: "lunarlight_message_task_question",
		Answer:   "lunarlight_message_task_answer",
		Free:     "lunarlight_message_task_free",
	}
	formatted, err := native.Run(component, func(frame *native.Frame) (Formatted, error) {
		var formatted Formatted
		status, err := frame.Call("lunarlight_message_format", frame.Handle(message.handle), frame.JSON(request), frame.OutBuffer(), frame.OutTask())
		if err != nil {
			return formatted, err
		}
		if _, err := frame.Asked(status, task, frame.OutBuffer(), f.answer); err != nil {
			return formatted, err
		}
		return formatted, frame.TakeJSON(&formatted)
	})
	return formatted, raised(err)
}

// answer is the answer to the engine's question about a call of a
// function: `{"ok": resolved}`, or `{"error": kind}` where the function
// refuses the call.
func (f *Formatter) answer(question []byte) ([]byte, error) {
	if f.function == nil {
		return []byte(`{"ok":null}`), nil
	}
	var call Call
	if err := native.Unmarshal(question, &call); err != nil {
		return nil, err
	}
	if call.Options == nil {
		call.Options = map[string]any{}
	}
	resolved, err := f.function(call)
	var refused *FunctionError
	if errors.As(err, &refused) {
		return native.Marshal(map[string]string{"error": refused.kind})
	}
	if err != nil {
		return nil, err
	}
	written, err := native.Marshal(map[string]any{"ok": resolved})
	if err != nil {
		return nil, lunarlight.NewError(lunarlight.Request, "what the function resolved to cannot be written as JSON: "+err.Error(), nil)
	}
	return written, nil
}
