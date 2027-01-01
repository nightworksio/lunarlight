package native

import (
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// Refusal is the engine's failure a package's own error is read from, which
// the error embeds: its kind, its message and the failure it unwraps to are
// the engine's, in every package.
type Refusal struct {
	said *lunarlight.Error
}

// Refused is the refusal of said.
func Refused(said *lunarlight.Error) Refusal { return Refusal{said: said} }

// Kind is why the engine refused, by the name every language shares.
func (r *Refusal) Kind() string { return r.said.Kind() }

// Error is the engine's message.
func (r *Refusal) Error() string { return r.said.Error() }

// Unwrap is the engine's failure.
func (r *Refusal) Unwrap() error { return r.said }

// Own is the engine's failure err is, where a component names it as its
// own. Neither a request that could not be read, nor one nobody answered,
// nor a fault is: every package answers those as they are.
func Own(err error) (*lunarlight.Error, bool) {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return nil, false
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return nil, false
	default:
		return said, true
	}
}
