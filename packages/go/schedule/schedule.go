package schedule

import (
	"context"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "schedule"

// refusal is the engine's failure an error of this package is read from.
type refusal = native.Refusal

// Error is an expression, a window or an interval that is none, by the
// crate's kind, such as `out_of_bounds` or `window`, and the field of the
// expression it is about, where it is about one.
type Error struct {
	refusal
	field   string
	isField bool
}

// Field is the field of the expression the refusal is about, and false
// where it is about none.
func (e *Error) Field() (string, bool) {
	return e.field, e.isField
}

// raised is a refusal of the crate's as an [*Error]; a request that could
// not be read, or a fault, as every package answers one.
func raised(err error) error {
	said, own := native.Own(err)
	if !own {
		return err
	}
	field, isField := said.Detail()["field"].(string)
	return &Error{refusal: native.Refused(said), field: field, isField: isField}
}

// Cron is a cron expression read: the values of each field from the least,
// Sunday as 0, and whether a day either of its two day fields names is
// enough.
type Cron struct {
	Minute    []int `json:"minute"`
	Hour      []int `json:"hour"`
	Day       []int `json:"day"`
	Month     []int `json:"month"`
	Weekday   []int `json:"weekday"`
	EitherDay bool  `json:"either_day"`
}

// ReadCron is the cron expression text, read. It refuses a text that is no
// expression with an [*Error].
func ReadCron(ctx context.Context, text string) (Cron, error) {
	read, err := native.Run(ctx, component, func(f *native.Frame) (Cron, error) {
		return native.JSONOf[Cron](f, "lunarlight_schedule_cron", f.Text(text))
	})
	return read, raised(err)
}

// fired is each instant an expression or an interval fires at, in UTC.
func fired(fires []native.Instant, err error) ([]time.Time, error) {
	if err != nil {
		return nil, err
	}
	moments := make([]time.Time, 0, len(fires))
	for _, fire := range fires {
		moments = append(moments, fire.Time())
	}
	return moments, nil
}

// Interval is the first count instants an interval of minutes fires at
// after the instant after, which no zone has a say in. It refuses one of
// no minute or of more than a year of them with an [*Error] of kind
// `interval`.
func Interval(ctx context.Context, minutes int64, after time.Time, count int64) ([]time.Time, error) {
	request := map[string]any{"minutes": minutes, "after": native.InstantAt(after), "count": count}
	fires, err := native.Run(ctx, component, func(f *native.Frame) ([]native.Instant, error) {
		return native.JSONOf[[]native.Instant](f, "lunarlight_schedule_interval", f.JSON(request))
	})
	return fired(fires, raised(err))
}

// Zone is a time zone, as the engine reads a wall clock in it. It is freed
// by its Close, or once it is no longer reached.
type Zone struct {
	handle *native.Handle
	name   string
}

// zone is the zone the engine's function name reads from given.
func zone(ctx context.Context, name string, given []byte, called string) (*Zone, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		return f.Made(name, "lunarlight_zone_free", f.Bytes(given))
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Zone{handle: handle, name: called}, nil
}

// NamedZone is the zone the time zone database names name, such as
// `Europe/Amsterdam`, in any case. It refuses a name of no zone with an
// error of kind [lunarlight.Request].
func NamedZone(ctx context.Context, name string) (*Zone, error) {
	return zone(ctx, "lunarlight_zone_named", []byte(name), name)
}

// ZoneFromTZif is the zone whose file in the time zone database, in the
// format of RFC 9636, is data. It refuses what is no such file with an
// error of kind [lunarlight.Request].
func ZoneFromTZif(ctx context.Context, data []byte) (*Zone, error) {
	return zone(ctx, "lunarlight_zone_tzif", data, "")
}

// Close frees the zone now, rather than when it is no longer reached.
func (z *Zone) Close() { z.handle.Close() }

// String is the zone by its name, or as read from its file.
func (z *Zone) String() string {
	if z.name == "" {
		return "Zone(tzif)"
	}
	return "Zone(" + z.name + ")"
}

// asked is what the engine's function name answers request of zone, read
// into a T.
func asked[T any](ctx context.Context, zone *Zone, name string, request map[string]any) (T, error) {
	read, err := native.Run(ctx, component, func(f *native.Frame) (T, error) {
		return native.JSONOf[T](f, name, f.Handle(zone.handle), f.JSON(request))
	})
	return read, raised(err)
}

// Fires is the first count instants expression fires at after the instant
// after, on the zone's wall clock: at most 1000, or fewer where there are no
// more before the end of the year 9999. It refuses an expression that is
// none with an [*Error].
func (z *Zone) Fires(ctx context.Context, expression string, after time.Time, count int64) ([]time.Time, error) {
	request := map[string]any{"cron": expression, "after": native.InstantAt(after), "count": count}
	return fired(asked[[]native.Instant](ctx, z, "lunarlight_schedule_fires", request))
}

// Stretch is the stretch of a window an instant is in or comes before:
// whether the instant is in it, and the first instant in it and the first
// after it, in UTC, both nil where there is no stretch to come.
type Stretch struct {
	Holds bool       `json:"holds"`
	Start *time.Time `json:"start"`
	End   *time.Time `json:"end"`
}

// stretch is a stretch as the engine writes it.
type stretch struct {
	Holds bool            `json:"holds"`
	Start *native.Instant `json:"start"`
	End   *native.Instant `json:"end"`
}

// stretches is each of read, its instants in UTC.
func stretches(read []stretch) []Stretch {
	held := make([]Stretch, 0, len(read))
	for _, one := range read {
		held = append(held, Stretch{Holds: one.Holds, Start: native.TimeOf(one.Start), End: native.TimeOf(one.End)})
	}
	return held
}

// Quiet is the stretch of window, of every day, such as `22:00-07:00`,
// each instant of at is in or comes before. It refuses a window that is
// none with an [*Error].
func (z *Zone) Quiet(ctx context.Context, window string, at []time.Time) ([]Stretch, error) {
	read, err := asked[[]stretch](ctx, z, "lunarlight_schedule_quiet", map[string]any{"window": window, "at": instants(at)})
	if err != nil {
		return nil, err
	}
	return stretches(read), nil
}

// Weekly is a window of chosen days as every language writes it, and the
// stretch each instant asked about is in or comes before.
type Weekly struct {
	Written   string    `json:"written"`
	Stretches []Stretch `json:"stretches"`
}

// Weekly is the same as [Zone.Quiet] of a window of chosen days of the
// week, written as `Mon-Fri 22:00-07:00; Sat-Sun`.
func (z *Zone) Weekly(ctx context.Context, window string, at []time.Time) (Weekly, error) {
	type weekly struct {
		Written   string    `json:"written"`
		Stretches []stretch `json:"stretches"`
	}
	read, err := asked[weekly](ctx, z, "lunarlight_schedule_weekly", map[string]any{"window": window, "at": instants(at)})
	if err != nil {
		return Weekly{}, err
	}
	return Weekly{Written: read.Written, Stretches: stretches(read.Stretches)}, nil
}

// instants is at as the engine reads it: a list, empty where there are none.
func instants(at []time.Time) []native.Instant {
	listed := make([]native.Instant, 0, len(at))
	for _, moment := range at {
		listed = append(listed, native.InstantAt(moment))
	}
	return listed
}

// Gap is what a time on a wall clock stands for where the clocks skip it.
type Gap string

// What a skipped time may stand for.
const (
	// Jump is the instant the clocks jump over it, as a schedule reads it.
	Jump Gap = "jump"
	// Shift is as far past the jump as it is past the start of the gap, as
	// a calendar's events are placed.
	Shift Gap = "shift"
)

// Instant is the instant the time wall on the zone's wall clock stands
// for, in UTC, and false past the last instant there is. It refuses a wall that is
// no such time with an error of kind [lunarlight.Request].
func (z *Zone) Instant(ctx context.Context, wall string, gap Gap) (time.Time, bool, error) {
	request := map[string]any{"wall": wall, "gap": gap}
	found, err := native.Run(ctx, component, func(f *native.Frame) (*native.Instant, error) {
		written, there, err := f.OptionalOf("lunarlight_schedule_instant", f.Handle(z.handle), f.JSON(request))
		if err != nil || !there {
			return nil, err
		}
		var placed native.Instant
		return &placed, native.Unmarshal([]byte(written), &placed)
	})
	if err != nil || found == nil {
		return time.Time{}, false, raised(err)
	}
	return found.Time(), true, nil
}
