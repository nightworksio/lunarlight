package messageformat_test

import (
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/messageformat"
)

func TestAMessageThatCannotBeReadSaysEachOfItsProblems(t *testing.T) {
	_, err := messageformat.Parse(t.Context(), "{", messageformat.MF2)
	var refused *messageformat.UnreadableError
	var said *lunarlight.Error
	if !errors.As(err, &refused) || len(refused.Problems) == 0 || refused.Kind() != refused.Problems[0].Kind ||
		refused.Error() == "" || !errors.As(refused.Unwrap(), &said) {
		t.Fatalf("a message that cannot be read is answered %v", err)
	}
}

func TestAFunctionFailsByAKindThereIs(t *testing.T) {
	for _, kind := range messageformat.FunctionErrorKinds() {
		failed, err := messageformat.NewFunctionError(kind)
		if err != nil || failed.Kind() != kind || failed.Error() != kind {
			t.Errorf("a function fails by %s as %v: %v", kind, failed, err)
		}
		if is, err := messageformat.IsFunctionError(t.Context(), kind); err != nil || !is {
			t.Errorf("%s is no kind a function fails by: %v", kind, err)
		}
	}
}

func TestAFunctionThatOnlyFormatsSelectsNothing(t *testing.T) {
	formats := messageformat.FormatFunction(func(messageformat.Call) (messageformat.Resolved, error) {
		return messageformat.Resolved{}, nil
	})
	if _, err := formats.Select(messageformat.Input{}, nil, "en"); !errors.Is(err, lunarlight.ErrRequest) {
		t.Errorf("a function that only formats selects with %v", err)
	}
}

func TestAMessageTakesNoArgumentThatIsNoValueAndNoneOnceClosed(t *testing.T) {
	message, err := messageformat.Parse(t.Context(), "{$x}", messageformat.MF2)
	if err != nil {
		t.Fatal(err)
	}
	formatter := messageformat.NewFormatter("en").WithIsolate(false)
	if written, err := formatter.Format(t.Context(), message, map[string]any{"x": struct{}{}}); !errors.Is(err, lunarlight.ErrRequest) || written.Text != "" {
		t.Errorf("an argument that is no value is written %q: %v", written.Text, err)
	}
	message.Close()
	if written, err := formatter.Format(t.Context(), message, map[string]any{"x": "y"}); !errors.Is(err, lunarlight.ErrRequest) || written.Text != "" {
		t.Errorf("a message that is closed is written %q: %v", written.Text, err)
	}
}
