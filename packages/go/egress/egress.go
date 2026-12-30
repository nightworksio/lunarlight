package egress

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"strings"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "egress"

// Outward is where a connection may lead: one setting, a policy's
// Outward, with one of the values below, the crate's names for them.
type Outward string

// The ways a policy judges where a connection leads.
const (
	// Only refuses a host that stands for any internal address. It is the
	// standard, and the one for a place anybody else may choose.
	Only Outward = "only"
	// NamesUnchecked judges only what the host is written as, for a host
	// that looks names up itself: a name that leads inward is not caught.
	NamesUnchecked Outward = "names_unchecked"
	// InternalAllowed lets a connection lead inward, for a stack that calls
	// its own services. A place anybody else may choose must not be judged
	// by it.
	InternalAllowed Outward = "internal_allowed"
)

// SpecialUse is whether a special-use name, such as `printer.local`, is
// refused unasked or looked up: one setting, a policy's SpecialUse, with
// one of the values below, the crate's names for them.
type SpecialUse string

// The ways a policy takes a special-use name.
const (
	// Refused refuses a special-use name as it is written, before anyone
	// is asked what it stands for. It is the standard.
	Refused SpecialUse = "refused"
	// LookedUp looks a special-use name up as any other name is, and
	// judges it by the addresses it stands for.
	LookedUp SpecialUse = "looked_up"
)

// Hosts is the hosts a connection may lead to: any, as it is made, or those
// [OnlyTo] names.
type Hosts struct{ only []string }

// OnlyTo is the hosts named and no other. Of a list that is empty or nil, as
// one a configuration has lost, it is none, and never any.
func OnlyTo(hosts ...string) Hosts {
	return Hosts{only: append([]string{}, hosts...)}
}

// Policy is where a connection may be made: where it may lead, Outward,
// [Only] where it is empty; the Hosts a connection may lead to, any where
// none are named by [OnlyTo]; whether a special-use name is refused unasked,
// [Refused] where it is empty; the hosts of OneLabel, such as `db`, a
// connection may lead to wherever they are, each other one being refused
// unasked; and this host's Own addresses, which no connection leads back
// to however the rest is judged.
type Policy struct {
	Outward    Outward
	Hosts      Hosts
	SpecialUse SpecialUse
	OneLabel   []string
	Own        []string
}

// RefusedError is a connection the policy does not let be made, by its
// kind. One of kind `misdirected` would take a secret bound to other hosts
// there: the detail of the [*lunarlight.Error] it unwraps to is the `reason`,
// which is a [secret.MisdirectedKind], the name of the `secret` and the
// `host`, and never the value.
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
func New(ctx context.Context, policy Policy) (*Egress, error) {
	written := map[string]any{
		"one_label": append([]string{}, policy.OneLabel...),
		"own":       append([]string{}, policy.Own...),
	}
	if policy.Hosts.only != nil {
		written["hosts"] = policy.Hosts.only
	}
	if policy.Outward != "" {
		written["outward"] = string(policy.Outward)
	}
	if policy.SpecialUse != "" {
		written["special_use"] = string(policy.SpecialUse)
	}
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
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

// InternalRanges is the ranges a policy refuses as internal, each in CIDR
// notation, in the order of their addresses, for a firewall's rules or a
// list you show. An address is judged by [Egress.Dialing] and not by this
// list, as an IPv6 address that carries an IPv4 one is judged by the IPv4
// one.
func InternalRanges(ctx context.Context) ([]string, error) {
	return native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_egress_ranges", f.OutBuffer()); err != nil {
			return nil, err
		}
		var ranges []string
		if err := f.TakeJSON(&ranges); err != nil {
			return nil, err
		}
		return ranges, nil
	})
}

// Close frees the policy now, rather than when it is no longer reached.
func (e *Egress) Close() { e.handle.Close() }

// Resolver answers every address host stands for, none where it stands for
// nothing, or an error where it could not be looked up, which refuses the
// connection as `unresolved`. It is handed the context of the call that
// asks, for its deadline, and may call this package itself.
type Resolver func(ctx context.Context, host string) ([]string, error)

// Passed is a connection the policy lets be made: the Host or the URL as
// the connection is made to it, so every client reads the same host in it,
// and the Addresses it may be made to and nothing else, nil where the
// policy holds it to none. The URL holds each secret the handshake's did.
type Passed struct {
	Host      string
	URL       secret.Text
	Addresses []string
}

// String names the connection by the host or by the URL without its
// credentials, as [secret.Text.WithoutCredentials] shows it, and by the
// addresses it may be made to.
func (p Passed) String() string {
	place := p.Host
	if place == "" {
		place = p.URL.WithoutCredentials()
	}
	return "Passed(" + strings.Join(append([]string{place}, p.Addresses...), ", ") + ")"
}

// GoString is as String.
func (p Passed) GoString() string { return p.String() }

// Format writes String, whatever the verb.
func (p Passed) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, p.String()) }

// MarshalJSON writes String.
func (p Passed) MarshalJSON() ([]byte, error) { return json.Marshal(p.String()) }

// LogValue is String.
func (p Passed) LogValue() slog.Value { return slog.StringValue(p.String()) }

// passedOf is what passed as the engine answers it, the URL plain or in
// pieces, each secret by its place among secrets.
func passedOf(f *native.Frame, secrets []secret.Secret) (Passed, error) {
	var said passed
	if err := f.TakeJSON(&said); err != nil {
		return Passed{}, err
	}
	return said.read(secrets)
}

// passed is what passed as the engine writes it: a dial's host or a
// handshake's URL, and the addresses, which are null, and never left out,
// where the policy holds it to none.
type passed struct {
	Host      string          `json:"host,omitempty"`
	URL       json.RawMessage `json:"url,omitempty"`
	Addresses *[]string       `json:"addresses"`
}

// read is what passed as the caller is handed it.
func (said passed) read(secrets []secret.Secret) (Passed, error) {
	passed := Passed{Host: said.Host}
	if said.Addresses != nil {
		passed.Addresses = *said.Addresses
	}
	if said.URL == nil {
		if said.Host == "" {
			return Passed{}, native.Fault("the engine passed a connection to nothing")
		}
		return passed, nil
	}
	var plain string
	if native.Unmarshal(said.URL, &plain) == nil {
		passed.URL = secret.TextOf(secret.Plain(plain))
		return passed, nil
	}
	var pieces []struct {
		Plain  *string `json:"plain,omitempty"`
		Secret *int    `json:"secret,omitempty"`
	}
	if err := native.Unmarshal(said.URL, &pieces); err != nil {
		return Passed{}, err
	}
	segments := make([]secret.Segment, 0, len(pieces))
	for _, piece := range pieces {
		switch {
		case piece.Plain != nil:
			segments = append(segments, secret.Plain(*piece.Plain))
		case piece.Secret != nil && *piece.Secret >= 0 && *piece.Secret < len(secrets):
			segments = append(segments, secret.Of(secrets[*piece.Secret]))
		default:
			return Passed{}, native.Fault("the engine answered a URL with a secret it was not handed")
		}
	}
	passed.URL = secret.TextOf(segments...)
	return passed, nil
}

// Dial is a connection to Host at Port, over TLS where TLS, held to the
// addresses Held already, or to none where it is nil.
//
// Writes is every secret written over it once it is open, each held to the
// hosts it is bound to. A connection that opens plain writes them once it is
// secured, unless Cleartext says that it writes them before. One written
// before TLS starts without Cleartext is not caught: refusing every plain
// dial would refuse STARTTLS with it.
type Dial struct {
	Host      string
	Port      uint16
	TLS       bool
	Cleartext bool
	Writes    []secret.Secret
	Held      []string
}

// Header is a header of a handshake, whose Value may carry a credential.
type Header struct {
	Name  string
	Value secret.Text
}

// Handshake is a WebSocket's handshake to URL, with Headers, which may be
// made in the clear where Cleartext, held to the addresses Held already,
// or to none where it is nil. The URL and each header may carry a
// credential, such as the `?token=` of a URL.
type Handshake struct {
	URL       secret.Text
	Headers   []Header
	Cleartext bool
	Held      []string
}

// String names the handshake by its URL without the URL's credentials, as
// [secret.Text.WithoutCredentials] shows it: a `?token=` given as plain
// text is not shown either.
func (h Handshake) String() string {
	return "Handshake(" + h.URL.WithoutCredentials() + ")"
}

// GoString is as String.
func (h Handshake) GoString() string { return h.String() }

// Format writes String, whatever the verb.
func (h Handshake) Format(state fmt.State, _ rune) { _, _ = io.WriteString(state, h.String()) }

// MarshalJSON writes String.
func (h Handshake) MarshalJSON() ([]byte, error) { return json.Marshal(h.String()) }

// LogValue is String.
func (h Handshake) LogValue() slog.Value { return slog.StringValue(h.String()) }

// lookedUp is what the call name comes to in ctx, with every name it looks
// up answered by resolve in ctx.
func (e *Egress) lookedUp(ctx context.Context, name string, request any, secrets []secret.Secret, resolve Resolver) (Passed, error) {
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
		addresses, err := resolve(ctx, asked.Host)
		if err != nil {
			failed = err
			return native.Marshal(map[string]string{"error": "unresolved"})
		}
		return native.Marshal(map[string][]string{"ok": append([]string{}, addresses...)})
	}
	passed, err := native.Run(ctx, component, func(f *native.Frame) (Passed, error) {
		status, err := f.Call(name, f.Handle(e.handle), f.JSON(request), lend.Secrets(f, secrets), f.OutBuffer(), f.OutTask())
		if err != nil {
			return Passed{}, err
		}
		if _, err := f.Asked(status, f.OutBuffer(), ask); err != nil {
			return Passed{}, err
		}
		return passedOf(f, secrets)
	})
	if err != nil {
		return Passed{}, refused(err, failed)
	}
	return passed, nil
}

// Dialing is the dial, as the policy lets it be made in ctx, with every
// name it looks up answered by resolve, which is handed ctx. It refuses one the policy does not let be
// made, and one that would take a secret it writes where the secret is not
// bound to, with a [*RefusedError].
func (e *Egress) Dialing(ctx context.Context, dial Dial, resolve Resolver) (Passed, error) {
	request := map[string]any{"host": dial.Host, "port": dial.Port, "tls": dial.TLS, "cleartext": dial.Cleartext}
	if dial.Held != nil {
		request["held"] = dial.Held
	}
	return e.lookedUp(ctx, "lunarlight_egress_dialing", request, dial.Writes, resolve)
}

// Opening is the handshake, as the policy lets it be sent in ctx, with
// every name it looks up answered by resolve, which is handed ctx. It refuses one the policy does not let
// be sent, and one that carries a secret bound to other hosts, with a
// [*RefusedError].
func (e *Egress) Opening(ctx context.Context, handshake Handshake, resolve Resolver) (Passed, error) {
	secrets := []secret.Secret{}
	headers := make([][2]any, 0, len(handshake.Headers))
	for _, header := range handshake.Headers {
		headers = append(headers, [2]any{header.Name, lend.Pieces(header.Value, &secrets)})
	}
	url := lend.Pieces(handshake.URL, &secrets)
	request := map[string]any{"url": url, "headers": headers, "cleartext": handshake.Cleartext}
	if handshake.Held != nil {
		request["held"] = handshake.Held
	}
	return e.lookedUp(ctx, "lunarlight_egress_opening", request, secrets, resolve)
}
