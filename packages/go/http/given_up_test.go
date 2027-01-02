package http_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/http"
)

// A call given up is unanswered, and no refusal of a field or of a part.
func TestACallGivenUpIsNoRefusalOfARange(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	_, errWritten := http.WriteRange(ctx, []http.ByteRange{http.From(1)})
	_, errRead := http.ReadRange(ctx, "bytes=1-")
	_, errContent := http.ReadContentRange(ctx, "bytes 0-1/2")
	_, errAnswered := http.AnswerRange(ctx, "GET", nil, 2)
	_, errReceived := http.ReceivedRange(ctx, nil, 200, nil)
	for name, err := range map[string]error{
		"a Range written": errWritten, "a Range": errRead, "a Content-Range": errContent, "an answer": errAnswered, "a part": errReceived,
	} {
		var field *http.RangeError
		var part *http.PartError
		if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || errors.As(err, &field) || errors.As(err, &part) {
			t.Errorf("%s given up answers %v", name, err)
		}
	}
}
