package schedule

import (
	"context"
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "schedule"

// Error is an expression, a window or an interval that is none, by the
// crate's kind, such as `out_of_bounds` or `window`, and the field of the
// expression it is about, where it is about one.
type Error struct {
	said *lunarlight.Error
}

// Kind is why the engine refused, in every language.
func (e *Error) Kind() string { return e.said.Kind() }

// Field is the field of the expression the refusal is about, and false
// where it is about none.
func (e *Error) Field() (string, bool) {
	field, ok := e.said.Detail()["field"].(string)
	return field, ok
}

// Error is the message, which quotes nothing of the text.
func (e *Error) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *Error) Unwrap() error { return e.said }

// raised is a refusal of the crate's as an [*Error]; a request that could
// not be read, or a fault, as every package answers one.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return err
	default:
		return &Error{said: said}
	}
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
		var read Cron
		if _, err := f.Call("lunarlight_schedule_cron", f.Text(text), f.OutBuffer()); err != nil {
			return read, err
		}
		err := f.TakeJSON(&read)
		return read, err
	})
	return read, raised(err)
}

// Interval is the first count instants an interval of minutes fires at
// after the instant after, which no zone has a say in. It refuses one of
// no minute or of more than a year of them with an [*Error] of kind
// `interval`.
func Interval(ctx context.Context, minutes int64, after string, count int64) ([]string, error) {
	request := map[string]any{"minutes": minutes, "after": after, "count": count}
	fired, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		var fired []string
		if _, err := f.Call("lunarlight_schedule_interval", f.JSON(request), f.OutBuffer()); err != nil {
			return nil, err
		}
		err := f.TakeJSON(&fired)
		return fired, err
	})
	return fired, raised(err)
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
		if _, err := f.Call(name, f.Bytes(given), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_zone_free")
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

// asked is what the engine's function name answers request of the zone,
// read into v.
func (z *Zone) asked(ctx context.Context, name string, request map[string]any, v any) error {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		if _, err := f.Call(name, f.Handle(z.handle), f.JSON(request), f.OutBuffer()); err != nil {
			return struct{}{}, err
		}
		return struct{}{}, f.TakeJSON(v)
	})
	return raised(err)
}

// Fires is the first count instants expression fires at after the instant
// after, on the zone's wall clock: at most 1000, or fewer where there are no
// more before the end of the year 9999. It refuses an expression that is
// none with an [*Error].
func (z *Zone) Fires(ctx context.Context, expression, after string, count int64) ([]string, error) {
	var fired []string
	err := z.asked(ctx, "lunarlight_schedule_fires", map[string]any{"cron": expression, "after": after, "count": count}, &fired)
	return fired, err
}

// Stretch is the stretch of a window an instant is in or comes before:
// whether the instant is in it, and the first instant in it and the first
// after it, both nil where there is no stretch to come.
type Stretch struct {
	Holds bool    `json:"holds"`
	Start *string `json:"start"`
	End   *string `json:"end"`
}

// Quiet is the stretch of window, of every day, such as `22:00-07:00`,
// each instant of at is in or comes before. It refuses a window that is
// none with an [*Error].
func (z *Zone) Quiet(ctx context.Context, window string, at []string) ([]Stretch, error) {
	var stretches []Stretch
	err := z.asked(ctx, "lunarlight_schedule_quiet", map[string]any{"window": window, "at": instants(at)}, &stretches)
	return stretches, err
}

// Weekly is a window of chosen days as every language writes it, and the
// stretch each instant asked about is in or comes before.
type Weekly struct {
	Written   string    `json:"written"`
	Stretches []Stretch `json:"stretches"`
}

// Weekly is the same as [Zone.Quiet] of a window of chosen days of the
// week, written as `Mon-Fri 22:00-07:00; Sat-Sun`.
func (z *Zone) Weekly(ctx context.Context, window string, at []string) (Weekly, error) {
	var weekly Weekly
	err := z.asked(ctx, "lunarlight_schedule_weekly", map[string]any{"window": window, "at": instants(at)}, &weekly)
	return weekly, err
}

// instants is at as a list, empty where there are none.
func instants(at []string) []string {
	if at == nil {
		return []string{}
	}
	return at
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
// for, and false past the last instant there is. It refuses a wall that is
// no such time with an error of kind [lunarlight.Request].
func (z *Zone) Instant(ctx context.Context, wall string, gap Gap) (string, bool, error) {
	request := map[string]any{"wall": wall, "gap": gap}
	type placed struct {
		instant string
		there   bool
	}
	found, err := native.Run(ctx, component, func(f *native.Frame) (placed, error) {
		if _, err := f.Call("lunarlight_schedule_instant", f.Handle(z.handle), f.JSON(request), f.OutBuffer()); err != nil {
			return placed{}, err
		}
		instant, there, err := f.TakeOptional()
		return placed{instant: instant, there: there}, err
	})
	return found.instant, found.there, raised(err)
}
