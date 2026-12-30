package cassette

import (
	"context"
	"encoding/json"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Matching is when a request is the one that was recorded: its method, its
// URL and its body always, and beside them the Paths, templates such as
// `/notes/{id}` two paths are the same for; the Query keys it is compared
// by, all of it where Query is nil; and the Headers that are compared.
type Matching struct {
	Paths   []string
	Query   []string
	Headers []string
}

// Rules is how a replay plays a cassette back: when a request is the one
// that was recorded; whether the last exchange that matches answers again,
// Repeating; whether it holds to the order they were recorded in, InOrder;
// and whether a request the cassette holds no answer to passes at
// [Replay.Finish], StraysAnswered.
type Rules struct {
	Matching       Matching
	Repeating      bool
	InOrder        bool
	StraysAnswered bool
}

// written is the rules as the engine reads them.
func (r Rules) written() map[string]any {
	matching := map[string]any{
		"paths":   append([]string{}, r.Matching.Paths...),
		"headers": append([]string{}, r.Matching.Headers...),
	}
	if r.Matching.Query != nil {
		matching["query"] = append([]string{}, r.Matching.Query...)
	}
	return map[string]any{
		"matching": matching, "repeating": r.Repeating, "in_order": r.InOrder, "strays_answered": r.StraysAnswered,
	}
}

// Replay is a cassette played back: each request is answered with what
// was recorded for the request it matches.
type Replay struct {
	handle *native.Handle
}

// NewReplay is a replay of cassette by rules. The cassette is lent: it is
// still the caller's after. It refuses a path template that cannot be
// read with an error of the template's own kind, whose detail holds its
// place.
func NewReplay(ctx context.Context, cassette *Cassette, rules Rules) (*Replay, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_replay_new", f.Handle(cassette.handle), f.JSON(rules.written()), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_replay_free")
	})
	if err != nil {
		return nil, err
	}
	return &Replay{handle: handle}, nil
}

// Close frees the replay now, rather than when it is no longer reached.
func (r *Replay) Close() { r.handle.Close() }

// Send is the answer to request. A request the cassette holds no answer to
// is an [*UnansweredError] of kind `refused`, and one that was recorded as
// unanswered one of the way it was.
func (r *Replay) Send(ctx context.Context, request Request) (Response, error) {
	var secrets []secret.Secret
	written := request.written(&secrets)
	answered, err := native.Run(ctx, component, func(f *native.Frame) (response, error) {
		if _, err := f.Call("lunarlight_replay_send", f.Handle(r.handle), f.JSON(written), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return response{}, err
		}
		var answered response
		return answered, f.TakeJSON(&answered)
	})
	if err != nil {
		return Response{}, unanswered(err)
	}
	return answered.read()
}

// Unused is an exchange that had to be asked for and was not: its Place
// in the cassette and its Request, as [Cassette.Exchanges] writes one.
type Unused struct {
	Place   int             `json:"place"`
	Request json.RawMessage `json:"request"`
}

// StrayedError is a replay that strayed from its cassette: each request
// that was not one it holds, in a line without its credentials,
// Unmatched, and each exchange that had to be asked for and was not,
// Unused.
type StrayedError struct {
	said      *lunarlight.Error
	Unmatched []string `json:"unmatched"`
	Unused    []Unused `json:"unused"`
}

// Kind is `strayed`, the engine's name for the refusal.
func (e *StrayedError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *StrayedError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *StrayedError) Unwrap() error { return e.said }

// Finish is whether each request was one the cassette holds, and each
// exchange that had to be asked for was: nil where they were, and a
// [*StrayedError] where not.
func (r *Replay) Finish(ctx context.Context) error {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_replay_finish", f.Handle(r.handle))
		return struct{}{}, err
	})
	held, ok := said(err)
	if !ok || held.Kind() != "strayed" {
		return err
	}
	strayed := &StrayedError{said: held, Unmatched: []string{}, Unused: []Unused{}}
	written, marshalled := native.Marshal(held.Detail())
	if marshalled != nil {
		return marshalled
	}
	if unmarshalled := native.Unmarshal(written, strayed); unmarshalled != nil {
		return unmarshalled
	}
	return strayed
}
