package native

import (
	"context"
	"math"
	"testing"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// The last two are so far that their milliseconds are past what 64 bits hold.
func TestAnInstantIsCutDownWhereItIsAskedAtAndUpWhereSomethingIsKeptUntilIt(t *testing.T) {
	first, last := time.UnixMilli(firstInstant), time.UnixMilli(lastInstant)
	for _, each := range []struct {
		moment    time.Time
		at, until int64
	}{
		{time.Unix(0, 0), 0, 0},
		{time.Unix(0, 1), 0, 1},
		{time.Unix(0, 999_999), 0, 1},
		{time.Unix(0, 1_000_000), 1, 1},
		{time.Unix(0, -1), -1, 0},
		{time.Unix(-1, 1), -1000, -999},
		{time.Date(2027, 1, 15, 9, 0, 0, 0, time.FixedZone("", 3600)), 1_800_000_000_000, 1_800_000_000_000},
		{first, firstInstant, firstInstant},
		{first.Add(-1), firstInstant - 1, firstInstant},
		{first.Add(-time.Hour), firstInstant - 1, firstInstant},
		{last, lastInstant, lastInstant},
		{last.Add(1), lastInstant, lastInstant},
		{last.Add(time.Hour), lastInstant + 1, lastInstant},
		{time.Unix(-1_000_000_000_000_000_000, 0), firstInstant - 1, firstInstant},
		{time.Unix(1_000_000_000_000_000_000, 0), lastInstant + 1, lastInstant},
	} {
		if at := InstantAt(each.moment); at.Milliseconds != each.at {
			t.Errorf("%v is asked at as %d, and %d was wanted", each.moment, at.Milliseconds, each.at)
		}
		if until := InstantUntil(each.moment); until.Milliseconds != each.until {
			t.Errorf("%v is kept until as %d, and %d was wanted", each.moment, until.Milliseconds, each.until)
		}
	}
}

func TestAClockIsTheOneHandedAndElseTheHosts(t *testing.T) {
	if told := InstantTold(func() time.Time { return time.Unix(0, 1_999_999) }); told.Milliseconds != 1 {
		t.Errorf("a clock handed tells %d", told.Milliseconds)
	}
	before := InstantAt(time.Now())
	told := InstantTold(nil)
	if after := InstantAt(time.Now()); told.Milliseconds < before.Milliseconds || told.Milliseconds > after.Milliseconds {
		t.Errorf("the host's clock tells %d, between %d and %d", told.Milliseconds, before.Milliseconds, after.Milliseconds)
	}
}

func TestAnInstantIsATimeInUTC(t *testing.T) {
	want := time.Date(1969, 12, 31, 23, 59, 59, 999_000_000, time.UTC)
	if moment := (Instant{Milliseconds: -1}).Time(); moment != want {
		t.Errorf("a millisecond before 1970 is %v", moment)
	}
	if moment := TimeOf(&Instant{Milliseconds: -1}); moment == nil || *moment != want {
		t.Errorf("a millisecond before 1970 that is there is %v", moment)
	}
	if none := TimeOf(nil); none != nil {
		t.Errorf("no instant is %v", none)
	}
}

func TestALengthIsCutUpToAWholeSecondAndRefusedBelowNone(t *testing.T) {
	for length, want := range map[time.Duration]uint64{
		0: 0, 1: 1, time.Second - 1: 1, time.Second: 1, time.Second + 1: 2, math.MaxInt64: 9_223_372_037,
	} {
		if seconds, err := Seconds(length); err != nil || seconds != want {
			t.Errorf("%v is %d seconds, and not %d: %v", length, seconds, want, err)
		}
	}
	_, err := Seconds(-1)
	said(t, err, lunarlight.Request, "a length of time is below none")
}

func TestAnInstantCrossesAsItsMilliseconds(t *testing.T) {
	if slotInstant%8 != 0 || slotInstant < slotNumber+word || slotInstant+8 > page {
		t.Errorf("the slot of an instant is at %d", slotInstant)
	}
	for _, milliseconds := range []int64{0, -1, firstInstant, lastInstant} {
		read, err := scripting("lunarlight_versions", "lunarlight_buffer_free",
			func(f *Frame, params []uint64) []uint64 {
				f.inst.memory.WriteUint64Le(uint32(params[0]), f.Instant(Instant{Milliseconds: milliseconds})[0])
				return []uint64{uint64(Done)}
			},
			func(f *Frame) (time.Time, error) { return f.InstantOf("lunarlight_versions") })
		if err != nil || !read.Equal(time.UnixMilli(milliseconds)) || read.Location() != time.UTC {
			t.Errorf("the instant %d is read as %v: %v", milliseconds, read, err)
		}
	}
	_, err := Run(context.Background(), "secret", func(f *Frame) (struct{}, error) {
		read, err := f.InstantOf("lunarlight_nothing")
		if !read.IsZero() {
			t.Errorf("a call that failed answers %v", read)
		}
		return struct{}{}, err
	})
	said(t, err, lunarlight.Fault, "the engine has no function lunarlight_nothing")
}
