package webauthn

import (
	"context"
	"errors"
	"time"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "webauthn"

// Error is what the engine refuses, by its kind: a setting of the
// configuration, a record or a ceremony that is not one, or the first
// check of a ceremony that fails.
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

// millis is moment as the engine reads it: its milliseconds since the Unix
// epoch.
func millis(moment time.Time) int64 {
	return moment.UnixMilli()
}

// bytesOf is b as the engine reads bytes in JSON: a list of numbers.
func bytesOf(b []byte) []int {
	listed := make([]int, 0, len(b))
	for _, one := range b {
		listed = append(listed, int(one))
	}
	return listed
}

// texts is records as a list, empty where there are none.
func texts(records []string) []string {
	if records == nil {
		return []string{}
	}
	return records
}

// User is a user a passkey is registered for: the handle the
// authenticator keeps, which names no person, and the names the browser
// shows.
type User struct {
	ID          []byte
	Name        string
	DisplayName string
}

// Begun is a ceremony begun: the options the browser is handed, as their
// JSON text, and the ceremony the caller keeps until it answers.
type Begun struct {
	Options  string `json:"options"`
	Ceremony string `json:"ceremony"`
}

// Registered is a passkey registered: the record the caller keeps, whether
// the user was verified, and the authenticator's extensions, as CBOR, nil
// where it sent none.
type Registered struct {
	Record       string
	UserVerified bool
	Extensions   []byte
}

// Authenticated is a person signed in with a passkey: its record brought
// up to date, for the caller to keep in its place, whether the user was
// verified, whether the authenticator's counter went back, which can tell
// of a cloned authenticator, and its extensions, as CBOR, nil where it
// sent none.
type Authenticated struct {
	Record           string
	UserVerified     bool
	CounterRegressed bool
	Extensions       []byte
}

// finished is a ceremony finished, as the engine writes it.
type finished struct {
	Record           string  `json:"record"`
	UserVerified     bool    `json:"user_verified"`
	CounterRegressed bool    `json:"counter_regressed,omitempty"`
	Extensions       *[]byte `json:"extensions"`
}

// extensions is listed, the extensions the engine wrote as a list of
// numbers, as bytes, nil where there are none.
func extensions(listed *[]byte) []byte {
	if listed == nil {
		return nil
	}
	return *listed
}

// RelyingParty is a relying party, read from the JSON text of its
// configuration.
type RelyingParty struct {
	configuration string
}

// NewRelyingParty is the relying party configuration describes. It refuses
// a setting that cannot hold with an [*Error] of its kind.
func NewRelyingParty(ctx context.Context, configuration string) (*RelyingParty, error) {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_webauthn_configuration", f.Text(configuration))
		return struct{}{}, err
	})
	if err != nil {
		return nil, raised(err)
	}
	return &RelyingParty{configuration: configuration}, nil
}

// String is the relying party as its configuration describes it.
func (p *RelyingParty) String() string {
	return "RelyingParty(" + p.configuration + ")"
}

// begun is the ceremony the engine's function name begins as request asks,
// its challenge drawn from random.
func begun(ctx context.Context, name string, request map[string]any, random []byte) (Begun, error) {
	made, err := native.Run(ctx, component, func(f *native.Frame) (Begun, error) {
		if _, err := f.Call(name, f.JSON(request), f.Bytes(random), f.OutBuffer()); err != nil {
			return Begun{}, err
		}
		var read Begun
		err := f.TakeJSON(&read)
		return read, err
	})
	return made, raised(err)
}

// BeginRegistration is a registration of a passkey for user begun at now,
// its challenge drawn from random, the records excluded named so that no
// authenticator registers twice.
func (p *RelyingParty) BeginRegistration(ctx context.Context, user User, now time.Time, random []byte, excluded []string) (Begun, error) {
	request := map[string]any{
		"configuration": p.configuration,
		"now":           millis(now),
		"user":          map[string]any{"id": bytesOf(user.ID), "name": user.Name, "display_name": user.DisplayName},
		"excluded":      texts(excluded),
	}
	return begun(ctx, "lunarlight_webauthn_begin_registration", request, random)
}

// BeginAuthentication is an authentication begun at now, its challenge
// drawn from random, with the passkeys of the records allowed, or any
// passkey the browser holds where it names none.
func (p *RelyingParty) BeginAuthentication(ctx context.Context, now time.Time, random []byte, allowed []string) (Begun, error) {
	request := map[string]any{"configuration": p.configuration, "now": millis(now), "allowed": texts(allowed)}
	return begun(ctx, "lunarlight_webauthn_begin_authentication", request, random)
}

// finish is the ceremony the engine's function name finishes as request
// asks.
func finish(ctx context.Context, name string, request map[string]any) (finished, error) {
	done, err := native.Run(ctx, component, func(f *native.Frame) (finished, error) {
		if _, err := f.Call(name, f.JSON(request), f.OutBuffer()); err != nil {
			return finished{}, err
		}
		var read finished
		err := f.TakeJSON(&read)
		return read, err
	})
	return done, raised(err)
}

// FinishRegistration is the browser's response to a registration, checked
// against the ceremony it answers at now.
func (p *RelyingParty) FinishRegistration(ctx context.Context, ceremony, response string, now time.Time) (Registered, error) {
	request := map[string]any{
		"configuration": p.configuration, "ceremony": ceremony, "response": response, "now": millis(now),
	}
	done, err := finish(ctx, "lunarlight_webauthn_finish_registration", request)
	if err != nil {
		return Registered{}, err
	}
	return Registered{Record: done.Record, UserVerified: done.UserVerified, Extensions: extensions(done.Extensions)}, nil
}

// FinishAuthentication is the browser's response to an authentication,
// checked against the ceremony it answers at now with the passkey of
// record.
func (p *RelyingParty) FinishAuthentication(ctx context.Context, ceremony, response, record string, now time.Time) (Authenticated, error) {
	request := map[string]any{
		"configuration": p.configuration, "ceremony": ceremony, "response": response,
		"record": record, "now": millis(now),
	}
	done, err := finish(ctx, "lunarlight_webauthn_finish_authentication", request)
	if err != nil {
		return Authenticated{}, err
	}
	return Authenticated{
		Record: done.Record, UserVerified: done.UserVerified, CounterRegressed: done.CounterRegressed,
		Extensions: extensions(done.Extensions),
	}, nil
}

// again is the JSON text written read by the engine's function name and
// written again as the crate writes it.
func again(ctx context.Context, name, written string) (string, error) {
	text, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call(name, f.Text(written), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
	return text, raised(err)
}

// Record is the credential record written, written again as the crate
// writes it. It refuses one that is not with an [*Error] of kind `record`.
func Record(ctx context.Context, written string) (string, error) {
	return again(ctx, "lunarlight_webauthn_record", written)
}

// Ceremony is the ceremony written, written again as the crate writes it.
// It refuses one that is not with an [*Error] of kind `ceremony`.
func Ceremony(ctx context.Context, written string) (string, error) {
	return again(ctx, "lunarlight_webauthn_ceremony", written)
}
