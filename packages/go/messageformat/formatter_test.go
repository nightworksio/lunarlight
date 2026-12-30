package messageformat_test

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/messageformat"
)

// An answer with no Value is its Text alone, and one with more than its
// Text is refused, whatever more it has, as an answer with no value is in
// every language.
func TestAnAnswerWithNoValueIsItsTextAlone(t *testing.T) {
	message, err := messageformat.Parse(t.Context(), "{|x| :own}", messageformat.MF2)
	if err != nil {
		t.Fatal(err)
	}
	format := func(answered messageformat.Resolved) (messageformat.Formatted, error) {
		own := messageformat.FormatFunction(func(messageformat.Call) (messageformat.Resolved, error) {
			return answered, nil
		})
		return messageformat.NewFormatter("en").WithIsolate(false).WithFunction("own", own).Format(t.Context(), message, nil)
	}
	written, err := format(messageformat.Resolved{Text: "y"})
	if err != nil || written.Text != "y" {
		t.Fatalf("text alone was written as %q: %v", written.Text, err)
	}
	for _, answered := range []messageformat.Resolved{
		{Stopped: "bad_operand"},
		{Text: "y", Options: map[string]messageformat.Input{"a": {Value: "b"}}},
		{Text: "y", Direction: "rtl"},
		{Text: "y", Selects: true},
		{Text: "y", Errors: []string{"bad_option"}},
	} {
		if _, err := format(answered); !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%+v was not refused: %v", answered, err)
		}
	}
}
