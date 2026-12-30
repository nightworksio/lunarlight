package redact

import (
	"context"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Checked is a text a [Gate] checked and found no secret in. Only a gate
// makes one, so a function that takes a Checked takes only a text that was
// checked.
type Checked struct {
	text string
}

// Text is the text.
func (c Checked) Text() string { return c.text }

// String is the text.
func (c Checked) String() string { return c.text }

// Gate looks for known secrets in a text before it is written, however the
// text writes them: as it is, and as JSON, URLs, forms, XML, Base64 and
// hexadecimal write one. It shares no code with the redactor, so a fault in
// one is not hidden by the other. A blank secret is left out: it is in every
// text.
type Gate struct {
	handle *native.Handle
}

// NewGate is the gate of secrets. It refuses with a [*RuleError] of kind
// [KindKnown] secrets too many, or too long, to be looked for at once.
func NewGate(ctx context.Context, secrets []secret.Secret) (*Gate, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_gate_new", lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_gate_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Gate{handle: handle}, nil
}

// Close frees the gate now, rather than when it is no longer reached.
func (g *Gate) Close() { g.handle.Close() }

// Finds answers whether text holds a secret, however it is written in it.
func (g *Gate) Finds(ctx context.Context, text []byte) (bool, error) {
	found, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_gate_finds", f.Handle(g.handle), f.Bytes(text), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
	return found, raised(err)
}

// checkedBy is the text the call name answers, as a Checked.
func checkedBy(ctx context.Context, work func(f *native.Frame) (string, error)) (Checked, error) {
	text, err := native.Run(ctx, component, work)
	if err != nil {
		return Checked{}, raised(err)
	}
	return Checked{text: text}, nil
}

// Check is text, where it holds no secret. It refuses with [ErrLeak] one
// that holds one.
func (g *Gate) Check(ctx context.Context, text string) (Checked, error) {
	return checkedBy(ctx, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_gate_check", f.Handle(g.handle), f.Text(text), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
}

// Redacted is text redacted by redactor, where what is left holds no
// secret. It refuses with [ErrLeak] one that holds one all the same.
func (g *Gate) Redacted(ctx context.Context, redactor *Redactor, text string) (Checked, error) {
	return checkedBy(ctx, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_gate_redacted", f.Handle(g.handle), f.Handle(redactor.handle), f.Text(text), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
}

// Fresh is which values a service makes afresh on every run, and an
// [Alike] holds to their shape alone: a UUID where UUIDs, a text of each
// number of hexadecimal digits in Hex, and an RFC 3339 moment where
// Moments.
type Fresh struct {
	UUIDs   bool
	Hex     []uint32
	Moments bool
}

// StandardFresh is the values held to their shape unless others are named:
// UUIDs, texts of 32 hexadecimal digits, and moments.
func StandardFresh() Fresh {
	return Fresh{UUIDs: true, Hex: []uint32{32}, Moments: true}
}

// Alike answers whether a recorded value holds what is taken again, where
// a service makes some values afresh on every run. Every value but those
// its [Fresh] names is held to itself.
type Alike struct {
	handle *native.Handle
}

// NewAlike is the comparison that holds the values fresh names to their
// shape.
func NewAlike(ctx context.Context, fresh Fresh) (*Alike, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_alike_new", f.Bool(fresh.UUIDs), f.Numbers(fresh.Hex), f.Bool(fresh.Moments), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_alike_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Alike{handle: handle}, nil
}

// Close frees the comparison now, rather than when it is no longer
// reached.
func (a *Alike) Close() { a.handle.Close() }

// Difference is the JSON Pointers of the first difference of taken from
// held, each as encoding/json writes it, or nil where they are alike.
func (a *Alike) Difference(ctx context.Context, held, taken any) ([]string, error) {
	heldJSON, err := native.Marshal(held)
	if err != nil {
		return nil, err
	}
	takenJSON, err := native.Marshal(taken)
	if err != nil {
		return nil, err
	}
	return a.DifferenceJSON(ctx, heldJSON, takenJSON)
}

// DifferenceJSON is [Alike.Difference] of two values written as JSON.
func (a *Alike) DifferenceJSON(ctx context.Context, held, taken []byte) ([]string, error) {
	pointers, err := native.Run(ctx, component, func(f *native.Frame) (*[]string, error) {
		if _, err := f.Call("lunarlight_alike_difference", f.Handle(a.handle), f.Bytes(held), f.Bytes(taken), f.OutBuffer()); err != nil {
			return nil, err
		}
		var pointers *[]string
		err := f.TakeJSON(&pointers)
		return pointers, err
	})
	if err != nil || pointers == nil {
		return nil, raised(err)
	}
	return *pointers, nil
}

// Spelled is value in the spelling named spelling: written, base64 and the
// other Base64 alphabets the engine knows. It refuses a spelling there is not,
// naming the one it most likely meant.
func Spelled(ctx context.Context, value, spelling string) (string, error) {
	text, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		// The value is lent as a secret, and its spelling handed back as one.
		if _, err := f.Call("lunarlight_redact_spelled", f.Text(spelling), lend.Secret(f, secret.New(value)), f.OutHandle()); err != nil {
			return "", err
		}
		return lend.One(f)
	})
	if err != nil {
		return "", raised(err)
	}
	return text, nil
}

// spelledAll is held in every spelling, and in either case where
// eitherCase, each made from held: of its name, bound to its hosts and
// expiring when it does, so a spelling goes nowhere held may not.
func spelledAll(ctx context.Context, held secret.Secret, eitherCase bool) ([]secret.Secret, error) {
	values, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_redact_spellings", lend.Secret(f, held), f.Bool(eitherCase), f.OutHandle()); err != nil {
			return nil, err
		}
		return lend.Taken(f)
	})
	if err != nil {
		return nil, raised(err)
	}
	expires, timed := held.Expires()
	spelled := make([]secret.Secret, 0, len(values))
	for _, value := range values {
		made := held.Derived(value)
		if timed {
			made = made.WithExpires(expires)
		}
		spelled = append(spelled, made)
	}
	return spelled, nil
}

// Spellings is held in every spelling, each text once, each a secret made
// from held to hand a redactor: of the same name, bound to the same hosts
// and expiring when it does. A blank value has none.
func Spellings(ctx context.Context, held secret.Secret) ([]secret.Secret, error) {
	return spelledAll(ctx, held, false)
}

// SpellingsInEitherCase is [Spellings], each also in lower case and in
// upper case.
func SpellingsInEitherCase(ctx context.Context, held secret.Secret) ([]secret.Secret, error) {
	return spelledAll(ctx, held, true)
}
