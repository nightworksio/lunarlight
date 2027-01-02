package lend_test

import (
	"math"
	"testing"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/lend"
)

// The last is so far that its microseconds are past what 64 bits hold.
func TestAnInstantIsItsMillisecondsAndOnePastTheYear9999IsPastEveryOne(t *testing.T) {
	for _, each := range []struct {
		moment time.Time
		want   float64
	}{
		{time.Unix(0, 1_500_999), 1.5},
		{time.Unix(-1, 0), -1000},
		{time.Date(9999, time.December, 31, 23, 59, 59, 0, time.UTC), 253_402_300_799_000},
		{time.Date(10_000, time.January, 1, 0, 0, 0, 0, time.UTC), math.Inf(1)},
		{time.Unix(1_000_000_000_000_000, 0), math.Inf(1)},
	} {
		if got := lend.Millis(each.moment); got != each.want {
			t.Errorf("%v is %v milliseconds, and %v was wanted", each.moment, got, each.want)
		}
	}
}
