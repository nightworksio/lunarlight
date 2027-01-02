package problem_test

import (
	"context"
	"errors"
	"math"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/problem"
)

func TestAWaitIsTheLongestThereIsWhereItIsLonger(t *testing.T) {
	const most = uint64(math.MaxInt64 / int64(time.Millisecond))
	for millis, want := range map[uint64]time.Duration{
		0:              0,
		1500:           1500 * time.Millisecond,
		most:           time.Duration(most) * time.Millisecond,
		most + 1:       math.MaxInt64,
		math.MaxUint64: math.MaxInt64,
	} {
		if waited := (problem.Wait{Again: true, Millis: millis}).Duration(); waited != want {
			t.Errorf("a wait of %d ms is %v, and not %v", millis, waited, want)
		}
	}
}

func TestProblemsFoldedByACallGivenUpAreNone(t *testing.T) {
	ctx, cancel := context.WithCancel(t.Context())
	cancel()
	said, err := problem.Folded(ctx, nil)
	if !errors.Is(err, lunarlight.ErrUnanswered) || !errors.Is(err, context.Canceled) || said != nil {
		t.Fatalf("a call given up answers %v: %v", said, err)
	}
}
