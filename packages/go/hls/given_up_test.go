package hls_test

import (
	"context"
	"errors"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/hls"
)

func TestAValueAskedOfACallGivenUpIsUnanswered(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	value, held, err := hls.Value(ctx, "1")
	if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || value != nil || held {
		t.Fatalf("a call given up answers %v, %v: %v", value, held, err)
	}
}
