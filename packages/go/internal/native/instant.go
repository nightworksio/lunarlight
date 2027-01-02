package native

import "time"

// Instant is an instant as it crosses to the engine and back: whole
// milliseconds since the Unix epoch, an object in JSON, so that a count of
// another unit is never read as one.
//
// A time.Time is finer. What something is asked at is cut down to the
// millisecond, by [InstantAt], and what something is kept until is cut up to
// it, by [InstantUntil], so that nothing is forgotten, or let in again, a part
// of one early.
type Instant struct {
	Milliseconds int64 `json:"milliseconds"`
}

// The first and the last instant the engine reads, in the years -9999 and
// 9999.
const (
	firstInstant = -377_705_023_201_000
	lastInstant  = 253_402_207_200_999
)

// within is moment in milliseconds, cut down, and no less than least or more
// than most: the milliseconds of a moment far past either may be past what 64
// bits hold, so it is compared before they are counted.
func within(moment time.Time, least, most int64) Instant {
	if moment.Before(time.UnixMilli(least)) {
		return Instant{Milliseconds: least}
	}
	if moment.After(time.UnixMilli(most)) {
		return Instant{Milliseconds: most}
	}
	return Instant{Milliseconds: moment.UnixMilli()}
}

// InstantAt is moment as something is asked at it, cut down to the
// millisecond. One past either end is the millisecond past that end, which
// the engine refuses.
func InstantAt(moment time.Time) Instant {
	return within(moment, firstInstant-1, lastInstant+1)
}

// InstantTold is the instant clock tells, as [InstantAt] has it, and the one
// the host's clock tells where clock is nil. Every check calls it once, so
// that one check judges every time it holds by one instant.
func InstantTold(clock func() time.Time) Instant {
	if clock == nil {
		clock = time.Now
	}
	return InstantAt(clock())
}

// InstantUntil is moment as something is kept until it, cut up to the
// millisecond. One past either end is that end, as a caller's own last date
// means for ever.
func InstantUntil(moment time.Time) Instant {
	return within(moment.Add(time.Millisecond-time.Nanosecond), firstInstant, lastInstant)
}

// Time is the instant as a time.Time, in UTC.
func (i Instant) Time() time.Time { return time.UnixMilli(i.Milliseconds).UTC() }

// TimeOf is the time.Time of at, and nil where at is.
func TimeOf(at *Instant) *time.Time {
	if at == nil {
		return nil
	}
	moment := at.Time()
	return &moment
}

// Seconds is length in whole seconds, as the engine reads a length of time: a
// part of one is cut up to a whole one, and a length below none is a request
// that cannot be handed over.
func Seconds(length time.Duration) (uint64, error) {
	if length < 0 {
		return 0, request("a length of time is below none")
	}
	whole := uint64(length / time.Second)
	if length%time.Second > 0 {
		whole++
	}
	return whole, nil
}

// Instant is an instant, as its milliseconds.
func (f *Frame) Instant(at Instant) Arg { return Arg{uint64(at.Milliseconds)} }

// U64 is a number of 64 bits.
func (f *Frame) U64(n uint64) Arg { return Arg{n} }

// OutInstant is where the milliseconds of an instant are written.
func (f *Frame) OutInstant() Arg { return Arg{uint64(f.inst.scratch + slotInstant)} }

// InstantOf is the instant the call answers, in UTC.
func (f *Frame) InstantOf(name string, args ...Arg) (time.Time, error) {
	if _, err := f.Call(name, append(args, f.OutInstant())...); err != nil {
		return time.Time{}, err
	}
	// The page is there for as long as its instance is.
	milliseconds, _ := f.inst.memory.ReadUint64Le(f.inst.scratch + slotInstant)
	return Instant{Milliseconds: int64(milliseconds)}.Time(), nil
}
