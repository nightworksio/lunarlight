package messageformat_test

import (
	"context"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/messageformat"
)

// Every vector of vectors/messageformat/ a binding answers, through this
// package as the bridge's own runner answers it, and the constants of the
// crate's tables.json. The functions of the conformance suite, which its
// README describes, are the application's own: this test answers them as
// an application's MessageFunction does.

// each is what answer gives for each entry of an object, under its name.
func each(asked any, answer func(name string, one any) (any, error)) (any, error) {
	answers := map[string]any{}
	for name, one := range vectors.Object(asked) {
		answered, err := answer(name, one)
		if err != nil {
			return nil, fmt.Errorf("%q: %w", name, err)
		}
		answers[name] = answered
	}
	return answers, nil
}

// underTexts is what answer gives for each of the texts, under the text.
func underTexts(given any, answer func(text string) (any, error)) (any, error) {
	held, ok := vectors.Texts(given)
	if !ok {
		return nil, fmt.Errorf("%v is no list of texts", given)
	}
	answers := map[string]any{}
	for _, text := range held {
		answered, err := answer(text)
		if err != nil {
			return nil, fmt.Errorf("%q: %w", text, err)
		}
		answers[text] = answered
	}
	return answers, nil
}

// problems is each problem as a vector lists it.
func problems(found []messageformat.Problem) []any {
	listed := []any{}
	for _, one := range found {
		listed = append(listed, []any{one.Kind, one.Line, one.Start, one.End})
	}
	return listed
}

// findings is each finding as a vector lists it: the category a slip of a
// key meant follows the place, where there is one.
func findings(found []messageformat.Finding, err error) (any, error) {
	listed := []any{}
	for _, one := range found {
		row := []any{one.Kind, one.Name, one.Start, one.End}
		if one.Meant != "" {
			row = append(row, one.Meant)
		}
		listed = append(listed, row)
	}
	return listed, err
}

// parse is true where text is read, and its problems where it is not.
func parse(text string, syntax messageformat.Syntax) (any, error) {
	_, err := messageformat.Parse(context.Background(), text, syntax)
	var refused *messageformat.UnreadableError
	if errors.As(err, &refused) {
		return problems(refused.Problems), nil
	}
	return true, err
}

// arguments is the arguments of text, as a vector lists them.
func arguments(text string, syntax messageformat.Syntax) (any, error) {
	message, err := messageformat.Parse(context.Background(), text, syntax)
	if err != nil {
		return nil, err
	}
	found, err := message.Arguments(context.Background())
	listed := map[string]any{}
	for name, one := range found {
		listed[name] = []any{one.Kinds, one.Start, one.End}
	}
	return listed, err
}

// plural is the category of each number, by locale.
func plural(asked any, made func(context.Context, string) (*messageformat.PluralRules, error)) (any, error) {
	return each(asked, func(locale string, numbers any) (any, error) {
		rules, err := made(context.Background(), locale)
		if err != nil {
			return nil, err
		}
		return underTexts(numbers, func(number string) (any, error) { return rules.Category(context.Background(), number) })
	})
}

// pluralSamples is CLDR's samples, by kind and locale.
func pluralSamples(asked any) (any, error) {
	kinds := map[string]func(context.Context, string) (*messageformat.PluralRules, error){
		"cardinal": messageformat.Cardinal,
		"ordinal":  messageformat.Ordinal,
	}
	return each(asked, func(kind string, locales any) (any, error) {
		made, ok := kinds[kind]
		listed, okListed := vectors.Texts(locales)
		if !ok || !okListed {
			return nil, fmt.Errorf("%s of %v is nothing to ask", kind, locales)
		}
		samples := map[string]any{}
		for _, locale := range listed {
			rules, err := made(context.Background(), locale)
			if err != nil {
				return nil, err
			}
			if samples[locale], err = rules.Samples(context.Background()); err != nil {
				return nil, err
			}
		}
		return samples, nil
	})
}

// pluralForms is the field read written back, its first problem, or
// nothing where there is none.
func pluralForms(forms *messageformat.PluralForms, err error) (any, error) {
	var refused *messageformat.UnreadableError
	if errors.As(err, &refused) {
		return problems(refused.Problems)[0], nil
	}
	if err != nil || forms == nil {
		return nil, err
	}
	return forms.String(), nil
}

// pluralEvaluate is the value and the form of each count, by field.
func pluralEvaluate(asked any) (any, error) {
	return each(asked, func(value string, counts any) (any, error) {
		forms, err := messageformat.ParsePluralForms(context.Background(), value)
		if err != nil {
			return nil, err
		}
		return underTexts(counts, func(count string) (any, error) {
			form, err := forms.FormText(context.Background(), count)
			if errors.Is(err, lunarlight.ErrRequest) {
				return err.Error(), nil
			}
			if err != nil {
				return nil, err
			}
			var value any
			evaluated, err := forms.EvaluateText(context.Background(), count)
			var unevaluable *messageformat.UnevaluableError
			switch {
			case errors.As(err, &unevaluable):
				value = unevaluable.Kind()
			case err != nil:
				return nil, err
			default:
				value = fmt.Sprint(evaluated)
			}
			return []any{value, form}, nil
		})
	})
}

// fields is the fields of each kind of finding, in the order a vector
// lists them.
var fields = map[string][]string{
	"unevaluable":    {"kind", "count", "error"},
	"out_of_range":   {"kind", "count", "value"},
	"unused_form":    {"kind", "form"},
	"shared_form":    {"kind", "form", "categories"},
	"split_category": {"kind", "category", "forms"},
}

// pluralCategories is how each field's forms go with a locale's
// categories.
func pluralCategories(asked any) (any, error) {
	return each(asked, func(locale string, values any) (any, error) {
		return underTexts(values, func(value string) (any, error) {
			forms, err := messageformat.ParsePluralForms(context.Background(), value)
			if err != nil {
				return nil, err
			}
			mapping, err := forms.Categories(context.Background(), locale)
			if err != nil {
				return nil, err
			}
			found, _ := mapping["findings"].([]any)
			listed := []any{}
			for _, one := range found {
				finding := vectors.Object(one)
				kind, _ := finding["kind"].(string)
				row := []any{}
				for _, field := range fields[kind] {
					row = append(row, finding[field])
				}
				listed = append(listed, row)
			}
			return map[string]any{"forms": mapping["forms"], "names": mapping["names"], "findings": listed}, nil
		})
	})
}

// refuse is the refusal of kind.
func refuse(kind string) error {
	refused, err := messageformat.NewFunctionError(kind)
	if err != nil {
		return err
	}
	return refused
}

// conformance is a function of the conformance suite: `test:function`
// writes and selects, `test:format` only writes, and `test:select` only
// selects.
type conformance struct{ writes, selects bool }

// Format is what the function resolves call to: its operand to the
// decimal places its options ask, failing as its `fails` option says.
func (c conformance) Format(call messageformat.Call) (messageformat.Resolved, error) {
	if call.Operand == nil {
		return messageformat.Resolved{}, refuse("bad_operand")
	}
	number, err := operandNumber(call.Operand.Value)
	if err != nil {
		return messageformat.Resolved{}, err
	}
	options := map[string]messageformat.Input{}
	for name, one := range call.Operand.Options {
		options[name] = one
	}
	for name, one := range call.Options {
		options[name] = one
	}
	whole, fraction, _ := strings.Cut(number.String(), ".")
	if fraction == "" {
		fraction = "0"
	}
	var text string
	switch option(options, "decimalPlaces") {
	case "", "0":
		text = whole
	case "1":
		text = whole + "." + fraction[:1]
	default:
		return messageformat.Resolved{}, refuse("bad_option")
	}
	fails := option(options, "fails")
	resolved := messageformat.Resolved{Value: number, Text: text, Options: options, Selects: c.selects, Errors: []string{}}
	if !slices.Contains([]string{"", "never", "select", "format", "always"}, fails) {
		resolved.Errors = append(resolved.Errors, "bad_option")
	}
	if !c.writes || fails == "format" || fails == "always" {
		resolved.Stopped = "bad_option"
	}
	return resolved, nil
}

// Select is the keys value matches, 1 alone and 1.0 before it where it is
// written to one decimal place, and the keys that are no number.
func (c conformance) Select(value messageformat.Input, keys []string, _ string) (messageformat.Selection, error) {
	if fails := option(value.Options, "fails"); fails == "select" || fails == "always" {
		return messageformat.Selection{}, refuse("bad_selector")
	}
	number, err := operandNumber(value.Value)
	if err != nil {
		return messageformat.Selection{}, err
	}
	best := []string{"1"}
	if option(value.Options, "decimalPlaces") == "1" {
		best = []string{"1.0", "1"}
	}
	selection := messageformat.Selection{Matches: []string{}, Bad: []string{}}
	for _, key := range best {
		if number.String() == "1" && slices.Contains(keys, key) {
			selection.Matches = append(selection.Matches, key)
		}
	}
	for _, key := range keys {
		if _, err := messageformat.ParseNumber(context.Background(), key); errors.Is(err, lunarlight.ErrRequest) {
			selection.Bad = append(selection.Bad, key)
		} else if err != nil {
			return messageformat.Selection{}, err
		}
	}
	return selection, nil
}

// localed is `:test:locale`, which selects by the locale it is given: it
// writes the text or number it is given as it is, and matches the key that
// is the locale.
type localed struct{}

// Format is the text or number call is given, which selects.
func (localed) Format(call messageformat.Call) (messageformat.Resolved, error) {
	if call.Operand == nil {
		return messageformat.Resolved{}, refuse("bad_operand")
	}
	switch held := call.Operand.Value.(type) {
	case string:
		return messageformat.Resolved{Value: held, Text: held, Selects: true}, nil
	case messageformat.Number:
		return messageformat.Resolved{Value: held, Text: held.String(), Selects: true}, nil
	default:
		return messageformat.Resolved{}, refuse("bad_operand")
	}
}

// Select is the key that is locale, where the variants have it.
func (localed) Select(_ messageformat.Input, keys []string, locale string) (messageformat.Selection, error) {
	selection := messageformat.Selection{Matches: []string{}}
	if slices.Contains(keys, locale) {
		selection.Matches = append(selection.Matches, locale)
	}
	return selection, nil
}

// answering is `:test:answer`, which answers what a message holds: its
// answer when it is asked to format, and its selection when it is asked to
// select.
type answering struct {
	resolved  messageformat.Resolved
	selection messageformat.Selection
}

// Format is the answer the message holds.
func (a answering) Format(messageformat.Call) (messageformat.Resolved, error) {
	return a.resolved, nil
}

// Select is the selection the message holds.
func (a answering) Select(messageformat.Input, []string, string) (messageformat.Selection, error) {
	return a.selection, nil
}

// heldValue is a value an answer holds, a list a []string, and false where
// it is null, which a value of Go's is not.
func heldValue(given any) (any, bool) {
	if list, ok := vectors.Texts(given); ok && given != nil {
		return list, true
	}
	return given, given != nil
}

// heldInput is an option an answer holds, as an Input, and false where an
// Input cannot hold it.
func heldInput(given any) (messageformat.Input, bool) {
	object, ok := given.(map[string]any)
	if !ok {
		return messageformat.Input{}, false
	}
	var input messageformat.Input
	for name, field := range object {
		held := false
		switch name {
		case "value":
			input.Value, held = heldValue(field)
		case "options":
			input.Options, held = heldOptions(field)
		}
		if !held {
			return messageformat.Input{}, false
		}
	}
	return input, input.Value != nil
}

// heldOptions is the options an answer holds, and false where they cannot
// be held.
func heldOptions(given any) (map[string]messageformat.Input, bool) {
	object, ok := given.(map[string]any)
	if !ok {
		return nil, false
	}
	options := map[string]messageformat.Input{}
	for name, field := range object {
		option, ok := heldInput(field)
		if !ok {
			return nil, false
		}
		options[name] = option
	}
	return options, true
}

// heldResolved is an answer a message holds as a Resolved, and false where
// a Resolved cannot hold it: where it is neither text nor an object, or has
// a null, a field of another name or of another type than its own, or no
// text.
func heldResolved(given any) (messageformat.Resolved, bool) {
	if text, ok := given.(string); ok {
		return messageformat.Resolved{Text: text}, true
	}
	object, ok := given.(map[string]any)
	if !ok {
		return messageformat.Resolved{}, false
	}
	var resolved messageformat.Resolved
	for name, field := range object {
		held := false
		switch name {
		case "value":
			resolved.Value, held = heldValue(field)
		case "text":
			resolved.Text, held = field.(string)
			if stopped, ok := field.(map[string]any); ok && len(stopped) == 1 {
				resolved.Stopped, held = stopped["error"].(string)
			}
		case "options":
			resolved.Options, held = heldOptions(field)
		case "direction":
			resolved.Direction, held = field.(string)
		case "selects":
			resolved.Selects, held = field.(bool)
		case "errors":
			resolved.Errors, held = vectors.Texts(field)
			held = held && field != nil
		}
		if !held {
			return messageformat.Resolved{}, false
		}
	}
	_, written := object["text"]
	return resolved, written
}

// heldSelection is a selection a message holds as a Selection, and false
// where a Selection cannot hold it: where it is no object, or has a null, a
// field of another name or of another type than its own, or no matches.
func heldSelection(given any) (messageformat.Selection, bool) {
	object, ok := given.(map[string]any)
	if !ok {
		return messageformat.Selection{}, false
	}
	var selection messageformat.Selection
	for name, field := range object {
		keys, ok := vectors.Texts(field)
		if !ok || field == nil {
			return messageformat.Selection{}, false
		}
		switch name {
		case "matches":
			selection.Matches = keys
		case "bad":
			selection.Bad = keys
		default:
			return messageformat.Selection{}, false
		}
	}
	_, matched := object["matches"]
	return selection, matched
}

// misanswering is what this package refuses an answer of a function's
// with where it has no shape an answer has, each of which the bridge
// refuses as a `request`.
var misanswering = regexp.MustCompile(`^(a function resolves to a value` +
	`|.+ is no kind of error a function gives` +
	`|.+ is no direction; it is ltr or rtl` +
	`|a message takes a text, a list of texts or a number, not .+)$`)

// misanswered is whether err is this package's refusal of an answer in no
// shape an answer has. A refusal said otherwise, such as of a number no
// message is given, which is a Request error here too, is of another kind,
// and fails the vector.
func misanswered(err error) bool {
	var said *lunarlight.Error
	return errors.As(err, &said) && said.Kind() == lunarlight.Request && misanswering.MatchString(said.Error())
}

// operandNumber is the number a conformance function is called on, and a
// bad operand where the value is none.
func operandNumber(value any) (messageformat.Number, error) {
	switch held := value.(type) {
	case messageformat.Number:
		return held, nil
	case string:
		number, err := messageformat.ParseNumber(context.Background(), held)
		if errors.Is(err, lunarlight.ErrRequest) {
			return messageformat.Number{}, refuse("bad_operand")
		}
		return number, err
	default:
		return messageformat.Number{}, refuse("bad_operand")
	}
}

// option is the text of an option: empty where it is not there, and `[]`
// where it is a list, which is none of the values an option of theirs
// takes.
func option(options map[string]messageformat.Input, name string) string {
	given, ok := options[name]
	if !ok {
		return ""
	}
	switch held := given.Value.(type) {
	case string:
		return held
	case messageformat.Number:
		return held.String()
	default:
		return "[]"
	}
}

// variables are the values a vector names for a message's variables: a
// number written as an object, a list of texts, or the value as it is.
func variables(asked map[string]any) (map[string]any, error) {
	values := map[string]any{}
	for name, one := range vectors.Object(asked["arguments"]) {
		if held, ok := one.(map[string]any); ok {
			text, _ := held["number"].(string)
			number, err := messageformat.ParseNumber(context.Background(), text)
			if err != nil {
				return nil, err
			}
			values[name] = number
			continue
		}
		if list, ok := vectors.Texts(one); ok && one != nil {
			values[name] = list
			continue
		}
		values[name] = one
	}
	return values, nil
}

// outcome is what formatting text comes to: what was written, the
// problems of a message that cannot be read, or a refusal as a request
// where a function answered in no shape an answer has.
func outcome(formatter *messageformat.Formatter, text string, syntax messageformat.Syntax, values map[string]any) (messageformat.Formatted, any, error) {
	answer := messageformat.Formatted{Parts: []any{}}
	message, err := messageformat.Parse(context.Background(), text, syntax)
	var refused *messageformat.UnreadableError
	if errors.As(err, &refused) {
		answer.Problems = refused.Problems
		return answer, nil, nil
	}
	if err != nil {
		return answer, nil, err
	}
	written, err := formatter.Format(context.Background(), message, values)
	switch {
	case misanswered(err):
		return answer, lunarlight.Request, nil
	case err != nil:
		return answer, nil, err
	default:
		return written, nil, nil
	}
}

// formatted is what is asked of a message that is written: all that
// expected has.
func formatted(asked map[string]any, syntax messageformat.Syntax, expected map[string]any) (any, error) {
	values, err := variables(asked)
	if err != nil {
		return nil, err
	}
	locale, ok := asked["locale"].(string)
	if !ok {
		locale = "en"
	}
	// An answer or a selection the types of Go cannot hold is passed over.
	var answered answering
	if given, ok := asked["answer"]; ok {
		if answered.resolved, ok = heldResolved(given); !ok {
			return expected, nil
		}
	}
	if given, ok := asked["selection"]; ok {
		if answered.selection, ok = heldSelection(given); !ok {
			return expected, nil
		}
	}
	formatter := messageformat.NewFormatter(locale).
		WithFunction("test:function", conformance{writes: true, selects: true}).
		WithFunction("test:format", conformance{writes: true}).
		WithFunction("test:select", conformance{selects: true}).
		WithFunction("test:locale", localed{}).
		WithFunction("test:answer", answered)
	if isolate, ok := asked["isolate"].(bool); ok {
		formatter = formatter.WithIsolate(isolate)
	}
	text, _ := asked["message"].(string)
	answer, refusal, err := outcome(formatter, text, syntax, values)
	if err != nil {
		return nil, err
	}
	kinds := []string{}
	for _, one := range answer.Problems {
		kinds = append(kinds, one.Kind)
	}
	return each(expected, func(question string, wanted any) (any, error) {
		switch question {
		case "text":
			return answer.Text, nil
		case "parts":
			return answer.Parts, nil
		case "errors":
			return problems(answer.Problems), nil
		case "refused":
			return refusal, nil
		case "an_error":
			listed, _ := vectors.Texts(wanted)
			if slices.ContainsFunc(listed, func(kind string) bool { return slices.Contains(kinds, kind) }) {
				return wanted, nil
			}
			return kinds, nil
		default:
			return nil, fmt.Errorf("%s is nothing to ask", question)
		}
	})
}

// answer is what this package answers for given, whose expectation is
// expected.
func answer(given map[string]any, expected any) (any, error) {
	syntax := messageformat.MF2
	if written, ok := given["syntax"].(string); ok {
		syntax = messageformat.Syntax(written)
	}
	var asked []string
	for key := range given {
		if key != "syntax" {
			asked = append(asked, key)
		}
	}
	if len(asked) != 1 {
		return nil, fmt.Errorf("%v asks other than one thing", asked)
	}
	question, held := asked[0], given[asked[0]]
	read := func(text string) (*messageformat.Message, error) {
		return messageformat.Parse(context.Background(), text, syntax)
	}
	switch question {
	case "parse":
		return underTexts(held, func(text string) (any, error) { return parse(text, syntax) })
	case "arguments":
		return underTexts(held, func(text string) (any, error) { return arguments(text, syntax) })
	case "pseudo":
		return pseudo(held, syntax)
	case "pseudo_laravel":
		return pseudo(held, laravel)
	case "pseudo_keeping":
		return pseudoKeeping(held, "")
	case "pseudo_write_keeping":
		return pseudoKeeping(held, syntax)
	case "pseudo_laravel_keeping":
		return pseudoKeeping(held, laravel)
	case "check":
		return each(held, func(locale string, messages any) (any, error) {
			return underTexts(messages, func(text string) (any, error) {
				message, err := read(text)
				if err != nil {
					return nil, err
				}
				return findings(message.Check(context.Background(), locale))
			})
		})
	case "compare":
		return each(held, func(source string, messages any) (any, error) {
			from, err := read(source)
			if err != nil {
				return nil, err
			}
			return underTexts(messages, func(text string) (any, error) {
				message, err := read(text)
				if err != nil {
					return nil, err
				}
				return findings(message.Compare(context.Background(), from))
			})
		})
	case "format":
		listed, _ := held.([]any)
		wanted, _ := expected.([]any)
		if len(listed) != len(wanted) {
			return nil, fmt.Errorf("%d messages to write, and %d expectations", len(listed), len(wanted))
		}
		answers := make([]any, 0, len(listed))
		for at, one := range listed {
			written, err := formatted(vectors.Object(one), syntax, vectors.Object(wanted[at]))
			if err != nil {
				return nil, err
			}
			answers = append(answers, written)
		}
		return answers, nil
	case "cardinal":
		return plural(held, messageformat.Cardinal)
	case "ordinal":
		return plural(held, messageformat.Ordinal)
	case "plural_forms":
		return underTexts(held, func(text string) (any, error) {
			return pluralForms(messageformat.ParsePluralForms(context.Background(), text))
		})
	case "plural_header":
		return underTexts(held, func(text string) (any, error) {
			forms, _, err := messageformat.PluralFormsFromHeader(context.Background(), text)
			return pluralForms(forms, err)
		})
	case "plural_evaluate":
		return pluralEvaluate(held)
	case "plural_categories":
		return pluralCategories(held)
	case "plural_samples":
		return pluralSamples(held)
	default:
		return nil, fmt.Errorf("%s is nothing to ask", question)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Shared(t, "messageformat"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "messageformat", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(given, vectors.Object(expected)["ok"])
		return expected, map[string]any{"ok": answered}, err
	})
}

func TestTheConstantsAreTheCrates(t *testing.T) {
	tables, ok := vectors.Texts(vectors.Tables(t, "messageformat")["FUNCTION_ERROR_KINDS"])
	if !ok || !slices.Equal(tables, messageformat.FunctionErrorKinds()) {
		t.Fatalf("the kinds are %v, and the crate's %v", messageformat.FunctionErrorKinds(), tables)
	}
	for _, kind := range messageformat.FunctionErrorKinds() {
		if is, err := messageformat.IsFunctionError(t.Context(), kind); err != nil || !is {
			t.Fatalf("%s is not a function's error to the engine: %v", kind, err)
		}
	}
	if is, err := messageformat.IsFunctionError(t.Context(), "no_such_kind"); err != nil || is {
		t.Fatalf("a kind there is not is a function's error to the engine: %v", err)
	}
	if _, err := messageformat.NewFunctionError("no_such_kind"); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("a refusal of a kind there is not is made: %v", err)
	}
}
