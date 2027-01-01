package redact

import (
	"context"
	"math"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// The defaults of [Learned].
const (
	// Margin is how long a value is held past its expiry, by default.
	Margin = 10 * time.Minute
	// Retained is how long a value that was only sent is held, by default.
	Retained = 24 * time.Hour
	// Crowded is how many values are many, by default.
	Crowded = 4096
)

// Learned is values learned while the process runs, such as a token minted
// at run time, each held until it can no longer be valid and none let go
// before its time, however many there are; removed by the redactor and
// looked for by the gate it hands out. Each value shorter than its
// shortest is left alone. The rules are the redactor's, as [New] takes
// them.
//
// Every method that sets something answers with the same values, holding
// what was set, so calls chain; what each holds, its clock included, is
// shared by all of them. How the values are held is set before the first is
// learned, and refused after that.
type Learned struct {
	handle *native.Handle
	told   *native.Handle
	clock  *clock
}

// clock is the clock values are let go of by, shared by every [Learned]
// made of one: none where they are held for good.
type clock struct {
	read func() time.Time
}

// NewLearned is no values yet, each shorter than shortest characters left
// alone, for a redactor of options, each let go of by the system's clock
// once it can no longer be valid, as in every language: [Learned.Timed]
// gives another clock, and [Learned.ForGood] none.
func NewLearned(ctx context.Context, shortest uint32, options ...Option) (*Learned, error) {
	rules, secrets := written(options)
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_learned_new", f.JSON(rules), f.U32(shortest), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_learned_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	made := &Learned{handle: handle, clock: &clock{}}
	return made.Timed(ctx, time.Now)
}

// Close frees this handle of the values now, rather than when it is no
// longer reached.
func (l *Learned) Close() { l.handle.Close() }

// millis is moment as milliseconds since the Unix epoch, as the engine
// reads an instant.
func millis(moment time.Time) float64 {
	return float64(moment.UnixMicro()) / 1000
}

// run runs work with the values' clock told the time first: the clock is
// read before the engine is taken, so a clock that calls the engine itself
// is read as any other. Values held for good are told no time, which the
// engine reads as the first instant there is, at which none is let go.
func (l *Learned) run(ctx context.Context, work func(f *native.Frame) error) error {
	now := math.NaN()
	if l.clock.read != nil {
		now = millis(l.clock.read())
	}
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		if l.told != nil {
			if _, err := f.Call("lunarlight_told_set", f.Handle(l.told), f.F64(now)); err != nil {
				return struct{}{}, err
			}
		}
		return struct{}{}, work(f)
	})
	return raised(err)
}

// derived is the same values the call name answers, with the clock of
// these.
func (l *Learned) derived(ctx context.Context, name string, args func(f *native.Frame) []native.Arg) (*Learned, error) {
	var handle *native.Handle
	err := l.run(ctx, func(f *native.Frame) error {
		given := append([]native.Arg{f.Handle(l.handle)}, args(f)...)
		if _, err := f.Call(name, append(given, f.OutHandle())...); err != nil {
			return err
		}
		var err error
		handle, err = f.TakeHandle("lunarlight_learned_free")
		return err
	})
	if err != nil {
		return nil, err
	}
	return &Learned{handle: handle, told: l.told, clock: l.clock}, nil
}

// Timed is the same, letting go of a value by read, which is read before
// each call that may let one go. A read that is nil is [Learned.ForGood].
func (l *Learned) Timed(ctx context.Context, read func() time.Time) (*Learned, error) {
	if l.told != nil {
		// The engine says whether that may still be set.
		timed, err := l.toldBy(ctx, l.told)
		if err != nil {
			return nil, err
		}
		l.clock.read = read
		return timed, nil
	}
	told, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_told_new", f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_told_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	l.clock.read = read
	timed := &Learned{handle: l.handle, told: told, clock: l.clock}
	return timed.toldBy(ctx, told)
}

// toldBy is the same, told the time by told.
func (l *Learned) toldBy(ctx context.Context, told *native.Handle) (*Learned, error) {
	return l.derived(ctx, "lunarlight_learned_told", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Handle(told)}
	})
}

// ForGood is the same without a clock, so no value is let go, whenever it
// expires.
func (l *Learned) ForGood(ctx context.Context) (*Learned, error) {
	return l.Timed(ctx, nil)
}

// Margin is the same, holding a value margin past its expiry.
func (l *Learned) Margin(ctx context.Context, margin time.Duration) (*Learned, error) {
	return l.derived(ctx, "lunarlight_learned_margin", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.F64(margin.Seconds())}
	})
}

// Retained is the same, holding a value that was only sent for retained.
func (l *Learned) Retained(ctx context.Context, retained time.Duration) (*Learned, error) {
	return l.derived(ctx, "lunarlight_learned_retained", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.F64(retained.Seconds())}
	})
}

// CrowdedPast is the same, taking many values for many.
func (l *Learned) CrowdedPast(ctx context.Context, many uint32) (*Learned, error) {
	return l.derived(ctx, "lunarlight_learned_crowded_past", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.U32(many)}
	})
}

// Spelled is the same, removing each value in every spelling as well.
func (l *Learned) Spelled(ctx context.Context) (*Learned, error) {
	return l.derived(ctx, "lunarlight_learned_spelled", func(*native.Frame) []native.Arg { return nil })
}

// Keep holds held for as long as the process runs, or until it can no
// longer be valid where it carries when it expires.
func (l *Learned) Keep(ctx context.Context, held secret.Secret) error {
	return l.run(ctx, func(f *native.Frame) error {
		_, err := f.Call("lunarlight_learned_keep", f.Handle(l.handle), lend.Secret(f, held))
		return err
	})
}

// KeepUntil holds held, which expires at expires, until it can no longer
// be valid.
func (l *Learned) KeepUntil(ctx context.Context, held secret.Secret, expires time.Time) error {
	return l.run(ctx, func(f *native.Frame) error {
		_, err := f.Call("lunarlight_learned_keep_until", f.Handle(l.handle), lend.Secret(f, held), f.F64(millis(expires)))
		return err
	})
}

// Sent holds every secret of text until it can no longer be valid: one
// that carries when it expires [Margin] past it, however often it is sent,
// and any other for [Retained] after it was last sent.
func (l *Learned) Sent(ctx context.Context, text secret.Text) error {
	var secrets []secret.Secret
	pieces := lend.Pieces(text, &secrets)
	return l.run(ctx, func(f *native.Frame) error {
		_, err := f.Call("lunarlight_learned_sent", f.Handle(l.handle), f.JSON(pieces), lend.Secrets(f, secrets))
		return err
	})
}

// Many is how many values are many: CrowdedPast's count, or 4096, for a
// caller to warn as it nears it, before Crowded says it is past.
func (l *Learned) Many(ctx context.Context) (int, error) {
	var many uint32
	err := l.run(ctx, func(f *native.Frame) error {
		if _, err := f.Call("lunarlight_learned_many", f.Handle(l.handle), f.OutSize()); err != nil {
			return err
		}
		var err error
		many, err = f.ReadSize()
		return err
	})
	return int(many), err
}

// Crowded is how many values are held, and true, where more are held than
// are many, told once each time it becomes so.
func (l *Learned) Crowded(ctx context.Context) (int, bool, error) {
	var count uint32
	var crowded bool
	err := l.run(ctx, func(f *native.Frame) error {
		if _, err := f.Call("lunarlight_learned_crowded", f.Handle(l.handle), f.OutBool(), f.OutSize()); err != nil {
			return err
		}
		var err error
		if crowded, err = f.ReadBool(); err != nil || !crowded {
			return err
		}
		count, err = f.ReadSize()
		return err
	})
	return int(count), crowded, err
}

// Redactor is a redactor of the rules and of every value held now.
func (l *Learned) Redactor(ctx context.Context) (*Redactor, error) {
	var handle *native.Handle
	err := l.run(ctx, func(f *native.Frame) error {
		if _, err := f.Call("lunarlight_learned_redactor", f.Handle(l.handle), f.OutHandle()); err != nil {
			return err
		}
		var err error
		handle, err = f.TakeHandle("lunarlight_redactor_free")
		return err
	})
	if err != nil {
		return nil, err
	}
	return &Redactor{handle: handle}, nil
}

// Gate is a gate of every value held now of at least the shortest length.
func (l *Learned) Gate(ctx context.Context) (*Gate, error) {
	var handle *native.Handle
	err := l.run(ctx, func(f *native.Frame) error {
		if _, err := f.Call("lunarlight_learned_gate", f.Handle(l.handle), f.OutHandle()); err != nil {
			return err
		}
		var err error
		handle, err = f.TakeHandle("lunarlight_gate_free")
		return err
	})
	if err != nil {
		return nil, err
	}
	return &Gate{handle: handle}, nil
}
