package http_test

import (
	"context"
	"encoding/json"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/http"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

func TestARangeIsWrittenAsARangeWritesIt(t *testing.T) {
	for _, each := range []struct {
		asked   http.ByteRange
		written string
	}{
		{http.Span(0, 99), "0-99"},
		{http.From(100), "100-"},
		{http.Suffix(500), "-500"},
		{http.ByteRange{}, "0-0"},
	} {
		if got := each.asked.String(); got != each.written {
			t.Errorf("%#v is written %q, not %q", each.asked, got, each.written)
		}
	}
	written, err := http.WriteRange(context.Background(), []http.ByteRange{http.Span(0, 99), http.From(200)})
	if err != nil || written != "bytes=0-99, 200-" {
		t.Fatalf("two ranges are written %q: %v", written, err)
	}
}

func TestWhatAsksForNothingIsRefusedAsARequest(t *testing.T) {
	for _, asked := range [][]http.ByteRange{nil, {http.Suffix(0)}, {http.Span(2, 1)}} {
		_, err := http.WriteRange(context.Background(), asked)
		if !errors.Is(err, lunarlight.ErrRequest) {
			t.Errorf("%v is refused with %v", asked, err)
		}
	}
	if _, err := http.ReceivedRange(context.Background(), &[]http.ByteRange{http.Span(2, 1)}[0], 206, nil); !errors.Is(err, lunarlight.ErrRequest) {
		t.Errorf("a range that ends before it starts is refused with %v", err)
	}
}

func TestAnErrorSaysItsKindAndTheEnginesFailure(t *testing.T) {
	_, err := http.ReadRange(context.Background(), "items=0-1")
	var unread *http.RangeError
	if !errors.As(err, &unread) || unread.Kind() != "unit" || unread.Error() == "" || unread.Unwrap() == nil {
		t.Fatalf("a range of another unit is refused with %v", err)
	}
	_, err = http.ReceivedRange(context.Background(), nil, 206, []lunarlight.Header{{Name: "Content-Range", Value: "bytes 0-1/2"}})
	var wrong *http.PartError
	if !errors.As(err, &wrong) || wrong.Kind() == "" || wrong.Error() == "" || wrong.Unwrap() == nil {
		t.Fatalf("a part where the whole was asked for is refused with %v", err)
	}
}

func TestTheMostRangesAreTheCrates(t *testing.T) {
	tables := vectors.Tables(t, "http")
	most, _ := vectors.Object(tables["RANGE"])["MOST_RANGES"].(json.Number)
	if most.String() != "100" || http.MostRanges != 100 {
		t.Fatalf("the crate's most ranges are %v, and this package's %d", most, http.MostRanges)
	}
}
