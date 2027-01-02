package redact

import (
	"context"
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
	made := &Learned{clock: &clock{}}
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		var err error
		if made.told, err = f.Made("lunarlight_told_new", "lunarlight_told_free"); err == nil {
			made.handle, err = f.Made("lunarlight_learned_new", "lunarlight_learned_free", f.JSON(rules), f.U32(shortest), lend.Secrets(f, secrets))
		}
		return struct{}{}, err
	})
	if err != nil {
		return nil, raised(err)
	}
	return made.Timed(ctx, time.Now)
}

// Close frees this handle of the values now, rather than when it is no
// longer reached.
func (l *Learned) Close() { l.handle.Close() }

// run runs work with the values' clock told the time first: the clock is
// read before the engine is taken, so a clock that calls the engine itself
// is read as any other. Values held for good are told that there is no time
// to tell, at which none is let go.
func (l *Learned) run(ctx context.Context, work func(f *native.Frame) error) error {
	var now *native.Instant
	if l.clock.read != nil {
		read := native.InstantAt(l.clock.read())
		now = &read
	}
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		if now == nil {
			f.Do("lunarlight_told_set_none", f.Handle(l.told))
		} else {
			f.Do("lunarlight_told_set_ms", f.Handle(l.told), f.Instant(*now))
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
		var err error
		handle, err = f.Made(name, "lunarlight_learned_free", append([]native.Arg{f.Handle(l.handle)}, args(f)...)...)
		return err
	})
	if err != nil {
		return nil, err
	}
	return &Learned{handle: handle, told: l.told, clock: l.clock}, nil
}

// Timed is the same, letting go of a value by read, which is read before
// each call that may let one go. A read that is nil is [Learned.ForGood]. A
// time past the year 9999 is refused by that call, and lets no value go. The
// time is read to the millisecond, cut down.
func (l *Learned) Timed(ctx context.Context, read func() time.Time) (*Learned, error) {
	// The engine says whether that may still be set.
	timed, err := l.derived(ctx, "lunarlight_learned_told", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Handle(l.told)}
	})
	if err != nil {
		return nil, err
	}
	l.clock.read = read
	return timed, nil
}

// ForGood is the same without a clock, so no value is let go, whenever it
// expires.
func (l *Learned) ForGood(ctx context.Context) (*Learned, error) {
	return l.Timed(ctx, nil)
}

// lasting is the same values the call name answers, lent length in whole
// seconds.
func (l *Learned) lasting(ctx context.Context, name string, length time.Duration) (*Learned, error) {
	seconds, err := native.Seconds(length)
	if err != nil {
		return nil, err
	}
	return l.derived(ctx, name, func(f *native.Frame) []native.Arg { return []native.Arg{f.U64(seconds)} })
}

// Margin is the same, holding a value margin past its expiry, in whole
// seconds: a part of one is cut up to a whole one. One below none is refused.
func (l *Learned) Margin(ctx context.Context, margin time.Duration) (*Learned, error) {
	return l.lasting(ctx, "lunarlight_learned_margin_seconds", margin)
}

// Retained is the same, holding a value that was only sent for retained, in
// whole seconds, as [Learned.Margin] reads them. One below none is refused.
func (l *Learned) Retained(ctx context.Context, retained time.Duration) (*Learned, error) {
	return l.lasting(ctx, "lunarlight_learned_retained_seconds", retained)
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
// be valid. It is held to the end of the millisecond it expires in, and one
// that expires past the year 9999 until then.
func (l *Learned) KeepUntil(ctx context.Context, held secret.Secret, expires time.Time) error {
	return l.run(ctx, func(f *native.Frame) error {
		_, err := f.Call("lunarlight_learned_keep_until_ms", f.Handle(l.handle), lend.Secret(f, held), f.Instant(native.InstantUntil(expires)))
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
		var err error
		many, err = f.SizeOf("lunarlight_learned_many", f.Handle(l.handle))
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
		held, err := f.SizeOf("lunarlight_learned_crowded", f.Handle(l.handle), f.OutBool())
		if crowded = err == nil && f.Flag(); crowded {
			count = held
		}
		return err
	})
	return int(count), crowded, err
}

// Redactor is a redactor of the rules and of every value held now.
func (l *Learned) Redactor(ctx context.Context) (*Redactor, error) {
	var handle *native.Handle
	err := l.run(ctx, func(f *native.Frame) error {
		var err error
		handle, err = f.Made("lunarlight_learned_redactor", "lunarlight_redactor_free", f.Handle(l.handle))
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
		var err error
		handle, err = f.Made("lunarlight_learned_gate", "lunarlight_gate_free", f.Handle(l.handle))
		return err
	})
	if err != nil {
		return nil, err
	}
	return &Gate{handle: handle}, nil
}
