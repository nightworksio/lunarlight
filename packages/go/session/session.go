package session

import (
	"context"
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "session"

// Error is what the engine refuses, by its kind: `cross_origin` or
// `form_token` for a request that was not sent by the application's own
// pages, `bad_origin` for an origin of the application's that is none,
// `bad_key` for a kept key that is not written as one, and `unrandom` for
// fewer random bytes than an id is drawn from.
type Error struct {
	said *lunarlight.Error
}

// Kind is why the engine refused, in every language.
func (e *Error) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *Error) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *Error) Unwrap() error { return e.said }

// raised is a refusal of the engine's as an [*Error]; a request that could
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

// Drawn is a new session: its id, the cookie's value, and the key the
// store keeps it under.
type Drawn struct {
	ID  secret.Secret
	Key string
}

// place is a secret the engine names by its place among those it hands
// over.
type place struct {
	Secret int `json:"secret"`
}

// drawnRead is a draw as the engine writes it.
type drawnRead struct {
	ID  place  `json:"id"`
	Key string `json:"key"`
}

// Draw is a new session's id, drawn from 32 of random, and its key. It
// refuses fewer with an [*Error] of kind `unrandom`.
func Draw(ctx context.Context, random []byte) (Drawn, error) {
	drawn, err := native.Run(ctx, component, func(f *native.Frame) (Drawn, error) {
		if _, err := f.Call("lunarlight_session_draw", f.Bytes(random), f.OutBuffer(), f.OutHandle()); err != nil {
			return Drawn{}, err
		}
		// The answer is read before the secrets, whose reading writes over
		// the buffer it is handed in.
		var read drawnRead
		if err := f.TakeJSON(&read); err != nil {
			return Drawn{}, err
		}
		made, err := lend.Taken(f)
		if err != nil {
			return Drawn{}, err
		}
		if read.ID.Secret < 0 || read.ID.Secret >= len(made) {
			return Drawn{}, native.Fault("the engine named an id it did not hand over")
		}
		return Drawn{ID: secret.New(made[read.ID.Secret]), Key: read.Key}, nil
	})
	return drawn, raised(err)
}

// keyed is the key the engine answers request with, each of secrets lent
// by its place.
func keyed(ctx context.Context, request map[string]any, secrets []secret.Secret) (string, error) {
	key, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_session_key", f.JSON(request), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return "", err
		}
		var read struct {
			Key string `json:"key"`
		}
		err := f.TakeJSON(&read)
		return read.Key, err
	})
	return key, raised(err)
}

// Key is the key the store keeps the session of id under, whatever the
// cookie presented: one the store does not hold is found missing.
func Key(ctx context.Context, id secret.Secret) (string, error) {
	var secrets []secret.Secret
	return keyed(ctx, map[string]any{"presented": map[string]any{"secret": lend.Place(id, &secrets)}}, secrets)
}

// ReadKey is the key written, read back only as it is written. It refuses
// one that is not with an [*Error] of kind `bad_key`.
func ReadKey(ctx context.Context, written string) (string, error) {
	return keyed(ctx, map[string]any{"written": written}, nil)
}

// Stands is where a session stands against its limits.
type Stands string

// Where a session may stand.
const (
	// Live is a session that holds, its last use written lately.
	Live Stands = "live"
	// Touch is a session that holds, its last use written again now.
	Touch Stands = "touch"
	// Idle is a session left unused for its idle time, which is ended.
	Idle Stands = "idle"
	// Expired is a session older than its absolute lifetime, which is
	// ended.
	Expired Stands = "expired"
)

// Standing is where a session stands, and the seconds its cookie is kept
// for, its Max-Age.
type Standing struct {
	Stands Stands
	Left   uint64
}

// Limits is a session's idle time and absolute lifetime, in seconds, each
// the engine's own where it is 0.
type Limits struct {
	Idle, Absolute uint64
}

// StandingOf is where a session signed in to at created and last written
// as used at seen stands at now, each in whole seconds since the Unix
// epoch, against limits.
func StandingOf(ctx context.Context, created, seen, now int64, limits Limits) (Standing, error) {
	request := map[string]any{"created": created, "seen": seen, "now": now}
	if limits.Idle != 0 {
		request["idle"] = limits.Idle
	}
	if limits.Absolute != 0 {
		request["absolute"] = limits.Absolute
	}
	standing, err := native.Run(ctx, component, func(f *native.Frame) (Standing, error) {
		if _, err := f.Call("lunarlight_session_standing", f.JSON(request), f.OutBuffer()); err != nil {
			return Standing{}, err
		}
		var read struct {
			Standing Stands `json:"standing"`
			Left     uint64 `json:"left"`
		}
		err := f.TakeJSON(&read)
		return Standing{Stands: read.Standing, Left: read.Left}, err
	})
	return standing, raised(err)
}

// Sent is where a request was sent from, as the browser says.
type Sent string

// Where a request may be sent from.
const (
	// Own is from the application's own pages, by a person's own hand, or
	// by a method that changes nothing.
	Own Sent = "own"
	// Elsewhere is from another site's page.
	Elsewhere Sent = "elsewhere"
	// Unsaid is where the browser says neither, so the session's form
	// token decides.
	Unsaid Sent = "unsaid"
)

// Header is a header the check reads: none where the request carries
// none, one value where it carries one, and each where it carries more.
type Header []string

// written is the header as the engine reads it: null, a text or a list.
func (h Header) written() any {
	switch len(h) {
	case 0:
		return nil
	case 1:
		return h[0]
	default:
		return []string(h)
	}
}

// Form is the session's form token, and the one the request carried back,
// nil where it carried none.
type Form struct {
	Expected  secret.Secret
	Presented *secret.Secret
}

// Request is what the check reads of a request: its method, its
// Sec-Fetch-Site and its Origin, and where it says neither, its form's
// tokens, nil where the session keeps none.
type Request struct {
	Method string
	Site   Header
	Origin Header
	Form   *Form
}

// Check is whether request may change something, against the
// application's own origins. It refuses a request that was not sent by the
// application's own pages with an [*Error] of kind `cross_origin` or
// `form_token`, and an origin that is none with one of kind `bad_origin`.
func Check(ctx context.Context, origins []string, request Request) (Sent, error) {
	var secrets []secret.Secret
	asked := map[string]any{
		"origins": origins, "method": request.Method,
		"site": request.Site.written(), "origin": request.Origin.written(),
	}
	if origins == nil {
		asked["origins"] = []string{}
	}
	if request.Form != nil {
		form := map[string]any{"expected": map[string]any{"secret": lend.Place(request.Form.Expected, &secrets)}, "presented": nil}
		if request.Form.Presented != nil {
			form["presented"] = map[string]any{"secret": lend.Place(*request.Form.Presented, &secrets)}
		}
		asked["form"] = form
	}
	sent, err := native.Run(ctx, component, func(f *native.Frame) (Sent, error) {
		if _, err := f.Call("lunarlight_session_check", f.JSON(asked), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return "", err
		}
		var read struct {
			Sent Sent `json:"sent"`
		}
		err := f.TakeJSON(&read)
		return read.Sent, err
	})
	return sent, raised(err)
}
