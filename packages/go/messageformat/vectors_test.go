package messageformat_test

import (
	"errors"
	"fmt"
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
// an application's Function does.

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
		listed = append(listed, []any{one.Kind, one.Start, one.End})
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
	_, err := messageformat.Parse(text, syntax)
	var refused *messageformat.UnreadableError
	if errors.As(err, &refused) {
		return problems(refused.Problems), nil
	}
	return true, err
}

// arguments is the arguments of text, as a vector lists them.
func arguments(text string, syntax messageformat.Syntax) (any, error) {
	message, err := messageformat.Parse(text, syntax)
	if err != nil {
		return nil, err
	}
	found, err := message.Arguments()
	listed := map[string]any{}
	for name, one := range found {
		listed[name] = []any{one.Kinds, one.Start, one.End}
	}
	return listed, err
}

// plural is the category of each number, by locale.
func plural(asked any, made func(string) (*messageformat.PluralRules, error)) (any, error) {
	return each(asked, func(locale string, numbers any) (any, error) {
		rules, err := made(locale)
		if err != nil {
			return nil, err
		}
		return underTexts(numbers, func(number string) (any, error) { return rules.Category(number) })
	})
}

// pluralSamples is CLDR's samples, by kind and locale.
func pluralSamples(asked any) (any, error) {
	kinds := map[string]func(string) (*messageformat.PluralRules, error){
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
			rules, err := made(locale)
			if err != nil {
				return nil, err
			}
			if samples[locale], err = rules.Samples(); err != nil {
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
		forms, err := messageformat.ParsePluralForms(value)
		if err != nil {
			return nil, err
		}
		return underTexts(counts, func(count string) (any, error) {
			form, err := forms.FormText(count)
			if errors.Is(err, lunarlight.ErrRequest) {
				return err.Error(), nil
			}
			if err != nil {
				return nil, err
			}
			var value any
			evaluated, err := forms.EvaluateText(count)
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
			forms, err := messageformat.ParsePluralForms(value)
			if err != nil {
				return nil, err
			}
			mapping, err := forms.Categories(locale)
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

// tested is the functions of the conformance suite, as an application's
// Function answers a call of one.
func tested(call messageformat.Call) (*messageformat.Resolved, error) {
	kinds := map[string][2]bool{"test:function": {true, true}, "test:format": {true, false}, "test:select": {false, true}}
	kind, ok := kinds[call.Name]
	if !ok {
		return nil, nil
	}
	written, err := operandNumber(call.Operand)
	if err != nil {
		return nil, err
	}
	options := calledOptions(call)
	places, _ := options["decimalPlaces"].(string)
	text, keys, err := rounded(written, places)
	if err != nil {
		return nil, err
	}
	found := []string{}
	fails, _ := options["fails"].(string)
	able, known := failing[fails]
	if !known {
		able = [2]bool{true, true}
		found = append(found, "bad_option")
	}
	writes, chooses := kind[0] && able[0], kind[1] && able[1]
	resolved := &messageformat.Resolved{
		Value:   map[string]any{"number": written},
		Options: options,
		Errors:  found,
	}
	if chooses {
		resolved.Chooses = keys
	}
	if writes {
		resolved.Text = &text
	} else {
		resolved.TextError = "bad_option"
	}
	return resolved, nil
}

// failing is what the conformance functions' `fails` option leaves one
// able to do, by its value: write, and choose.
var failing = map[string][2]bool{
	"":       {true, true},
	"never":  {true, true},
	"format": {false, true},
	"select": {true, false},
	"always": {false, false},
}

// operandNumber is the number a conformance function is called on, as
// text, and a bad operand where the operand holds none.
func operandNumber(operand map[string]any) (string, error) {
	var written string
	switch held := operand["value"].(type) {
	case map[string]any:
		number, ok := held["number"].(string)
		if !ok {
			return "", refuse("bad_operand")
		}
		written = number
	case string:
		written = held
	default:
		return "", refuse("bad_operand")
	}
	// A text that is no number is a bad operand, as MF2 reads a number.
	rules, err := messageformat.Cardinal("en")
	if err != nil {
		return "", err
	}
	if _, err := rules.Category(written); errors.Is(err, lunarlight.ErrRequest) {
		return "", refuse("bad_operand")
	} else if err != nil {
		return "", err
	}
	return written, nil
}

// calledOptions is the options a conformance function is called with: the
// operand's own, where every one of them is a text, under the call's.
func calledOptions(call messageformat.Call) map[string]any {
	options := map[string]any{}
	if given, ok := call.Operand["options"].(map[string]any); ok && allTexts(given) {
		for name, one := range given {
			options[name] = one
		}
	}
	for name, one := range call.Options {
		options[name] = one
	}
	return options
}

// allTexts answers whether every value of given is a text.
func allTexts(given map[string]any) bool {
	for _, one := range given {
		if _, isText := one.(string); !isText {
			return false
		}
	}
	return true
}

// rounded is written as a conformance function writes it to places
// decimal places, and the keys it chooses for it, which only 1 has; a bad
// option where places is neither 0 nor 1.
func rounded(written, places string) (string, []string, error) {
	whole, fraction, _ := strings.Cut(written, ".")
	if fraction == "" {
		fraction = "0"
	}
	var text string
	var keys []string
	switch places {
	case "", "0":
		text, keys = whole, []string{"1"}
	case "1":
		text, keys = whole+"."+fraction[:1], []string{"1.0", "1"}
	default:
		return "", nil, refuse("bad_option")
	}
	if written != "1" {
		keys = []string{}
	}
	return text, keys, nil
}

// formatted is what is asked of a message that is written: all that
// expected has.
func formatted(asked map[string]any, syntax messageformat.Syntax, expected map[string]any) (any, error) {
	values := map[string]any{}
	for name, one := range vectors.Object(asked["arguments"]) {
		if held, ok := one.(map[string]any); ok {
			text, _ := held["number"].(string)
			number, err := messageformat.ParseNumber(text)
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
	locale, ok := asked["locale"].(string)
	if !ok {
		locale = "en"
	}
	formatter := messageformat.NewFormatter(locale).WithFunction(tested)
	if isolate, ok := asked["isolate"].(bool); ok {
		formatter = formatter.WithIsolate(isolate)
	}
	text, _ := asked["message"].(string)
	answer := messageformat.Formatted{Parts: []any{}}
	message, err := messageformat.Parse(text, syntax)
	var refused *messageformat.UnreadableError
	switch {
	case errors.As(err, &refused):
		answer.Problems = refused.Problems
	case err != nil:
		return nil, err
	default:
		if answer, err = formatter.Format(message, values); err != nil {
			return nil, err
		}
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
	read := func(text string) (*messageformat.Message, error) { return messageformat.Parse(text, syntax) }
	switch question {
	case "parse":
		return underTexts(held, func(text string) (any, error) { return parse(text, syntax) })
	case "arguments":
		return underTexts(held, func(text string) (any, error) { return arguments(text, syntax) })
	case "check":
		return each(held, func(locale string, messages any) (any, error) {
			return underTexts(messages, func(text string) (any, error) {
				message, err := read(text)
				if err != nil {
					return nil, err
				}
				return findings(message.Check(locale))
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
				return findings(message.Compare(from))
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
			return pluralForms(messageformat.ParsePluralForms(text))
		})
	case "plural_header":
		return underTexts(held, func(text string) (any, error) {
			forms, _, err := messageformat.PluralFormsFromHeader(text)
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
		if is, err := messageformat.IsFunctionError(kind); err != nil || !is {
			t.Fatalf("%s is not a function's error to the engine: %v", kind, err)
		}
	}
	if is, err := messageformat.IsFunctionError("no_such_kind"); err != nil || is {
		t.Fatalf("a kind there is not is a function's error to the engine: %v", err)
	}
	if _, err := messageformat.NewFunctionError("no_such_kind"); !errors.Is(err, lunarlight.ErrRequest) {
		t.Fatalf("a refusal of a kind there is not is made: %v", err)
	}
}
