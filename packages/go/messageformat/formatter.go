package messageformat

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"slices"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// Input is a value as a function is given it: the Value, a string, a
// []string or a [Number], and the Options the function that resolved it
// gives the next with it, each an input itself. A function answers its
// options as inputs too, whose Value is any value a message takes.
type Input struct {
	Value   any
	Options map[string]Input
}

// Call is a call of an application's function, as the engine asks it: the
// Locale, the Operand or nil, the Options by name, each resolved as an
// operand is, and the names of those whose value is a variable's.
type Call struct {
	Locale   string
	Operand  *Input
	Options  map[string]Input
	Variable []string
}

// Resolved is what an application's function resolves a call to: the Value
// another function is given, how it is written as Text, or Stopped, the
// kind of the error that stops it where it cannot be written, the Options
// another function is given with it, its Direction, `ltr` or `rtl`, whether
// a variant is chosen by it (Selects), and the kinds of the Errors wrong
// with it though there is an answer. One with no Value is its Text alone,
// which is written as itself and selects nothing, and has nothing else.
type Resolved struct {
	Value     any
	Text      string
	Stopped   string
	Options   map[string]Input
	Direction string
	Selects   bool
	Errors    []string
}

// Selection is what a function answers of a value it said it selects by:
// the keys it Matches, best first, and those it finds Bad, each a
// `bad_variant_key` error at every variant that has it.
type Selection struct {
	Matches []string
	Bad     []string
}

// MessageFunction is an application's function: Format resolves a call,
// and Select is asked of a value it resolved and said it selects by, with
// the keys the variants have for it, each once, in the message's order, and
// the locale the message is written for, by whose rules a key such as a
// plural category is matched.
// Each answers a [*FunctionError] where it cannot answer; any other error
// gives the writing of the message up, and is what [Formatter.Format]
// answers.
//
// It may be called from the goroutine that formats while the engine is let
// go of, and may call this package itself.
type MessageFunction interface {
	Format(call Call) (Resolved, error)
	Select(value Input, keys []string, locale string) (Selection, error)
}

// FormatFunction is an application's function that only formats, as a
// [MessageFunction] whose Select is never asked: a value it says it
// selects by gives the writing of the message up.
type FormatFunction func(call Call) (Resolved, error)

// Format is what the function resolves call to.
func (f FormatFunction) Format(call Call) (Resolved, error) { return f(call) }

// Select refuses, as a function that selects is a MessageFunction.
func (FormatFunction) Select(Input, []string, string) (Selection, error) {
	return Selection{}, lunarlight.NewError(lunarlight.Request, "a function that selects is a MessageFunction", nil)
}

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
// Functions are the application's own, by their names. A function is asked
// again with the same call each time the message is written, so it answers
// the same.
type Formatter struct {
	locale    string
	isolate   *bool
	functions map[string]MessageFunction
}

// NewFormatter is what writes messages for locale, with none of the
// application's functions.
func NewFormatter(locale string) *Formatter {
	return &Formatter{locale: locale, functions: map[string]MessageFunction{}}
}

// WithIsolate is the same, writing the characters that keep a value's
// direction where isolate, and not where it is false.
func (f *Formatter) WithIsolate(isolate bool) *Formatter {
	made := *f
	made.isolate = &isolate
	return &made
}

// WithFunction is the same, with function as the application's function
// of name: a [MessageFunction], or a [FormatFunction] that only formats.
func (f *Formatter) WithFunction(name string, function MessageFunction) *Formatter {
	made := *f
	made.functions = maps.Clone(f.functions)
	if made.functions == nil {
		made.functions = map[string]MessageFunction{}
	}
	made.functions[name] = function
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
func (f *Formatter) Format(ctx context.Context, message *Message, arguments map[string]any) (Formatted, error) {
	values := map[string]any{}
	for name, given := range arguments {
		held, err := value(given)
		if err != nil {
			return Formatted{}, err
		}
		values[name] = held
	}
	named := slices.Sorted(maps.Keys(f.functions))
	if named == nil {
		named = []string{}
	}
	request := map[string]any{"locale": f.locale, "arguments": values, "functions": named}
	if f.isolate != nil {
		request["isolate"] = *f.isolate
	}
	formatted, err := native.Run(ctx, component, func(frame *native.Frame) (Formatted, error) {
		var formatted Formatted
		status, err := frame.Call("lunarlight_message_format", frame.Handle(message.handle), frame.JSON(request), frame.OutBuffer(), frame.OutTask())
		if err != nil {
			return formatted, err
		}
		if _, err := frame.Asked(status, frame.OutBuffer(), f.answer); err != nil {
			return formatted, err
		}
		return formatted, frame.TakeJSON(&formatted)
	})
	return formatted, raised(err)
}

// asked is a question of the engine's about a call of a function: to
// format, with the Locale, the Operand, the Options and the names of those
// a Variable set, or to select, with the Value, the Keys and the Locale.
type asked struct {
	Call     string            `json:"call"`
	Name     string            `json:"name"`
	Locale   string            `json:"locale"`
	Operand  json.RawMessage   `json:"operand,omitempty"`
	Options  map[string]handed `json:"options,omitempty"`
	Variable []string          `json:"variable,omitempty"`
	Value    *handed           `json:"value,omitempty"`
	Keys     []string          `json:"keys,omitempty"`
}

// formatting is the call to format, whose operand is null, and never left
// out, where the message gives the function none.
func (a asked) formatting() (Call, error) {
	if a.Call != "format" || a.Operand == nil || a.Options == nil || a.Variable == nil {
		return Call{}, native.Fault("the engine asked a function what none answers")
	}
	var operand *handed
	if err := native.Unmarshal(a.Operand, &operand); err != nil {
		return Call{}, err
	}
	call := Call{Locale: a.Locale, Options: map[string]Input{}, Variable: a.Variable}
	if operand != nil {
		given := operand.input()
		call.Operand = &given
	}
	for name, one := range a.Options {
		call.Options[name] = one.input()
	}
	return call, nil
}

// handed is an input as the engine hands one out: a number is
// `{"number": …}`.
type handed struct {
	Value   any               `json:"value"`
	Options map[string]handed `json:"options"`
}

// input is the input the engine handed out, a number a [Number].
func (g handed) input() Input {
	options := make(map[string]Input, len(g.Options))
	for name, one := range g.Options {
		options[name] = one.input()
	}
	switch held := g.Value.(type) {
	case map[string]any:
		text, _ := held["number"].(string)
		return Input{Value: Number{text: text}, Options: options}
	case []any:
		texts := make([]string, 0, len(held))
		for _, one := range held {
			text, _ := one.(string)
			texts = append(texts, text)
		}
		return Input{Value: texts, Options: options}
	default:
		return Input{Value: held, Options: options}
	}
}

// sent is an input a function answered, as the engine reads one, its
// value read last.
func sent(answered Input) (map[string]any, error) {
	options, err := sentOptions(answered.Options)
	if err != nil {
		return nil, err
	}
	held, err := value(answered.Value)
	if err != nil {
		return nil, err
	}
	return map[string]any{"value": held, "options": options}, nil
}

// sentOptions is the options a function answered, each as the engine reads
// one.
func sentOptions(answered map[string]Input) (map[string]any, error) {
	options := make(map[string]any, len(answered))
	for name, one := range answered {
		option, err := sent(one)
		if err != nil {
			return nil, err
		}
		options[name] = option
	}
	return options, nil
}

// textAlone is what a function resolved a call to that answers no value: its
// text, and nothing besides.
func textAlone(answered Resolved) (any, error) {
	more := answered.Stopped != "" || len(answered.Options) > 0 || answered.Direction != "" ||
		answered.Selects || len(answered.Errors) > 0
	if more {
		return nil, lunarlight.NewError(lunarlight.Request, "a function resolves to a value", nil)
	}
	return answered.Text, nil
}

// known refuses what of kinds is no kind of an error a function has.
func known(kinds []string) error {
	for _, kind := range kinds {
		if _, err := NewFunctionError(kind); err != nil {
			return err
		}
	}
	return nil
}

// resolved is what a function resolved a call to, as the engine reads it:
// its text alone, or its value with its text or the error that stops it,
// and what it has besides. One with no Value but more than its Text is
// refused, as an answer with no value is in every language. The value is
// read last, as everywhere, so that of an answer with two faults the other
// is the one refused.
func resolved(answered Resolved) (any, error) {
	if answered.Value == nil {
		return textAlone(answered)
	}
	read := map[string]any{"text": answered.Text}
	options, err := sentOptions(answered.Options)
	if err != nil {
		return nil, err
	}
	if len(options) > 0 {
		read["options"] = options
	}
	if answered.Stopped != "" {
		if _, err := NewFunctionError(answered.Stopped); err != nil {
			return nil, err
		}
		read["text"] = map[string]string{"error": answered.Stopped}
	}
	if answered.Direction != "" {
		if answered.Direction != "ltr" && answered.Direction != "rtl" {
			return nil, lunarlight.NewError(lunarlight.Request, answered.Direction+" is no direction; it is ltr or rtl", nil)
		}
		read["direction"] = answered.Direction
	}
	if answered.Selects {
		read["selects"] = true
	}
	if err := known(answered.Errors); err != nil {
		return nil, err
	}
	if len(answered.Errors) > 0 {
		read["errors"] = answered.Errors
	}
	held, err := value(answered.Value)
	if err != nil {
		return nil, err
	}
	read["value"] = held
	return read, nil
}

// listed is keys, and an empty list for none.
func listed(keys []string) []string {
	if keys == nil {
		return []string{}
	}
	return keys
}

// answer is the answer to the engine's question about a call of a
// function: `{"ok": …}`, or `{"error": kind}` where the function answers a
// [*FunctionError].
func (f *Formatter) answer(question []byte) ([]byte, error) {
	var call asked
	if err := native.Unmarshal(question, &call); err != nil {
		return nil, err
	}
	function, ok := f.functions[call.Name]
	if !ok {
		return nil, lunarlight.NewError(lunarlight.Request, "a function was asked for by a name none was given by", nil)
	}
	var answer any
	var err error
	if call.Call == "select" {
		if call.Value == nil || call.Keys == nil {
			return nil, native.Fault("the engine asked a function to select by nothing")
		}
		var selection Selection
		selection, err = function.Select(call.Value.input(), call.Keys, call.Locale)
		answer = map[string]any{"matches": listed(selection.Matches), "bad": listed(selection.Bad)}
	} else {
		formatted, unread := call.formatting()
		if unread != nil {
			return nil, unread
		}
		var got Resolved
		got, err = function.Format(formatted)
		if err == nil {
			answer, err = resolved(got)
		}
	}
	var refused *FunctionError
	if errors.As(err, &refused) {
		return native.Marshal(map[string]string{"error": refused.kind})
	}
	if err != nil {
		return nil, err
	}
	answered, err := native.Marshal(map[string]any{"ok": answer})
	if err != nil {
		return nil, lunarlight.NewError(lunarlight.Request, "what the function answered cannot be written as JSON: "+err.Error(), nil)
	}
	return answered, nil
}
