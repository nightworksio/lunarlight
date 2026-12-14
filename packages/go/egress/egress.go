package egress

import (
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "egress"

// Outward is where a connection may lead.
type Outward string

// The ways a policy judges where a connection leads.
const (
	// Only refuses a host that stands for any internal address.
	Only Outward = "only"
	// NamesUnchecked judges only what the host is written as, for a host
	// that looks names up itself.
	NamesUnchecked Outward = "names_unchecked"
	// InternalAllowed lets a connection lead inward.
	InternalAllowed Outward = "internal_allowed"
)

// SpecialUse is whether a special-use name, such as `printer.local`, is
// refused unasked or looked up.
type SpecialUse string

// The ways a policy takes a special-use name.
const (
	Refused  SpecialUse = "refused"
	LookedUp SpecialUse = "looked_up"
)

// Policy is where a connection may be made: where it may lead, Outward,
// [Only] where it is empty; the only Hosts a connection may lead to, any
// where they are nil; whether a special-use name is refused unasked,
// [Refused] where it is empty; and this host's Own addresses, which no
// connection leads back to however the rest is judged.
type Policy struct {
	Outward    Outward
	Hosts      []string
	SpecialUse SpecialUse
	Own        []string
}

// RefusedError is a connection the policy does not let be made, by its
// kind.
type RefusedError struct {
	said  *lunarlight.Error
	cause error
}

// Kind is why, by the name every language shares.
func (e *RefusedError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *RefusedError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from, and what the
// resolver said where a name could not be looked up.
func (e *RefusedError) Unwrap() []error {
	if e.cause == nil {
		return []error{e.said}
	}
	return []error{e.said, e.cause}
}

// refused is a refusal of the policy's as a [*RefusedError].
func refused(err, cause error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return err
	default:
		return &RefusedError{said: said, cause: cause}
	}
}

// Egress is a policy of where a connection may be made.
type Egress struct {
	handle *native.Handle
}

// New is the policy, as the engine holds it. It refuses, with an error of
// kind [lunarlight.Request], an address of Own that is no address.
func New(policy Policy) (*Egress, error) {
	written := map[string]any{"hosts": policy.Hosts, "own": append([]string{}, policy.Own...)}
	if policy.Outward != "" {
		written["outward"] = string(policy.Outward)
	}
	if policy.SpecialUse != "" {
		written["special_use"] = string(policy.SpecialUse)
	}
	handle, err := native.Run(component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_egress_new", f.JSON(written), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_egress_free")
	})
	if err != nil {
		return nil, refused(err, nil)
	}
	return &Egress{handle: handle}, nil
}

// Close frees the policy now, rather than when it is no longer reached.
func (e *Egress) Close() { e.handle.Close() }

// Resolver answers every address host stands for, none where it stands for
// nothing, or an error where it could not be looked up, which refuses the
// connection as `unresolved`. It may call this package itself.
type Resolver func(host string) ([]string, error)

// Passed is a connection the policy lets be made: the Host or the URL as
// the connection is made to it, so every client reads the same host in it,
// and the Addresses it may be made to and nothing else, nil where the
// policy holds it to none.
type Passed struct {
	Host      string   `json:"host"`
	URL       string   `json:"url"`
	Addresses []string `json:"addresses"`
}

// Dial is a connection to Host at Port, over TLS where TLS, held to the
// addresses Held already, or to none where it is nil.
type Dial struct {
	Host string
	Port uint16
	TLS  bool
	Held []string
}

// Header is a header of a handshake, whose Value may carry a credential.
type Header struct {
	Name  string
	Value secret.Text
}

// Handshake is a WebSocket's handshake to URL, with Headers, which may be
// made in the clear where Cleartext, held to the addresses Held already,
// or to none where it is nil.
type Handshake struct {
	URL       string
	Headers   []Header
	Cleartext bool
	Held      []string
}

// lookedUp is what the call name comes to, with every name it looks up
// answered by resolve.
func (e *Egress) lookedUp(name string, request any, secrets []secret.Secret, resolve Resolver) (Passed, error) {
	var failed error
	ask := func(question []byte) ([]byte, error) {
		var asked struct {
			Port string `json:"port"`
			Call string `json:"call"`
			Host string `json:"host"`
		}
		if err := native.Unmarshal(question, &asked); err != nil {
			return nil, err
		}
		if asked.Port != "resolver" || asked.Call != "addresses" {
			return nil, native.Fault("the engine asked the resolver what it does not answer")
		}
		if resolve == nil {
			return native.Marshal(map[string][]string{"ok": {}})
		}
		addresses, err := resolve(asked.Host)
		if err != nil {
			failed = err
			return native.Marshal(map[string]string{"error": "unresolved"})
		}
		return native.Marshal(map[string][]string{"ok": append([]string{}, addresses...)})
	}
	task := native.Task{
		Question: "lunarlight_lookup_task_question",
		Answer:   "lunarlight_lookup_task_answer",
		Free:     "lunarlight_lookup_task_free",
	}
	passed, err := native.Run(component, func(f *native.Frame) (Passed, error) {
		args := []native.Arg{f.Handle(e.handle), f.JSON(request)}
		if secrets != nil {
			args = append(args, f.Secrets(secrets))
		}
		status, err := f.Call(name, append(args, f.OutBuffer(), f.OutTask())...)
		if err != nil {
			return Passed{}, err
		}
		if _, err := f.Asked(status, task, f.OutBuffer(), ask); err != nil {
			return Passed{}, err
		}
		var passed Passed
		return passed, f.TakeJSON(&passed)
	})
	if err != nil {
		return Passed{}, refused(err, failed)
	}
	return passed, nil
}

// Dialing is the dial, as the policy lets it be made, with every name it
// looks up answered by resolve. It refuses one the policy does not let be
// made with a [*RefusedError].
func (e *Egress) Dialing(dial Dial, resolve Resolver) (Passed, error) {
	request := map[string]any{"host": dial.Host, "port": dial.Port, "tls": dial.TLS, "held": dial.Held}
	return e.lookedUp("lunarlight_egress_dialing", request, nil, resolve)
}

// Opening is the handshake, as the policy lets it be sent, with every name
// it looks up answered by resolve. It refuses one the policy does not let
// be sent with a [*RefusedError].
func (e *Egress) Opening(handshake Handshake, resolve Resolver) (Passed, error) {
	secrets := []secret.Secret{}
	headers := make([][2]any, 0, len(handshake.Headers))
	for _, header := range handshake.Headers {
		segments := header.Value.Segments()
		pieces := make([]map[string]any, 0, len(segments))
		for _, segment := range segments {
			if held, ok := segment.Secret(); ok {
				pieces = append(pieces, map[string]any{"secret": len(secrets)})
				secrets = append(secrets, held)
			} else {
				plain, _ := segment.Plain()
				pieces = append(pieces, map[string]any{"plain": plain})
			}
		}
		headers = append(headers, [2]any{header.Name, pieces})
	}
	request := map[string]any{"url": handshake.URL, "headers": headers, "cleartext": handshake.Cleartext, "held": handshake.Held}
	return e.lookedUp("lunarlight_egress_opening", request, secrets, resolve)
}
