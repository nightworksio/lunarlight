package cassette

import (
	"context"
	"errors"
	"time"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Client sends a request as the caller's own client sends it, in the
// context of the [Recorder.Send] it is asked by: the response, with a body
// that is not Kept where it was longer than the client keeps, or an
// [*UnansweredError] with the way it went unanswered. Any other error gives
// the send up, and is what [Recorder.Send] answers. It may call this
// package itself.
type Client func(context.Context, Request) (Response, error)

// Recording is what a recorder records: the Scrub of what it hands over;
// whether it keeps how long each answer took, Timing, which is another
// time in every recording; and whether it writes the name of each secret
// in a URL or a header, `[REDACTED:API_TOKEN]`, Naming, so a replay tells
// one token from another.
type Recording struct {
	Scrub  Scrub
	Timing bool
	Naming bool
}

// Recorder records each request it sends through the caller's client,
// with its answer, and hands what it recorded over scrubbed.
type Recorder struct {
	handle *native.Handle
	told   *native.Handle
	client Client
	clock  func() time.Time
}

// millis is the time clock tells, as milliseconds since the Unix epoch, as
// the engine reads an instant.
func millis(clock func() time.Time) float64 {
	return float64(clock().UnixMicro()) / 1000
}

// NewRecorder is a recorder of recording, sending through client, with
// the time read from clock, [time.Now] where it is nil. It refuses a scrub
// as [Cassette.Scrubbed] does.
func NewRecorder(ctx context.Context, recording Recording, client Client, clock func() time.Time) (*Recorder, error) {
	if clock == nil {
		clock = time.Now
	}
	var secrets []secret.Secret
	written := map[string]any{"scrub": recording.Scrub.written(&secrets), "timing": recording.Timing, "naming": recording.Naming}
	told, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_told_new", f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_told_free")
	})
	if err != nil {
		return nil, err
	}
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_recorder_new", f.JSON(written), lend.Secrets(f, secrets), f.Handle(told), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_recorder_free")
	})
	if err != nil {
		told.Close()
		return nil, err
	}
	return &Recorder{handle: handle, told: told, client: client, clock: clock}, nil
}

// Close frees the recorder, and what it recorded, now, rather than when
// it is no longer reached.
func (r *Recorder) Close() {
	r.handle.Close()
	r.told.Close()
}

// tell tells the recorder's clock the time, inside the frame f.
func (r *Recorder) tell(f *native.Frame, now float64) error {
	_, err := f.Call("lunarlight_told_set", f.Handle(r.told), f.F64(now))
	return err
}

// Send sends request through the caller's client in ctx, and records it
// with its answer: the response, or an [*UnansweredError] with the way it
// went unanswered, where the client answers one or the request is one no
// client sends.
func (r *Recorder) Send(ctx context.Context, request Request) (Response, error) {
	var secrets []secret.Secret
	written := request.written(&secrets)
	var gaveUp error
	ask := func(question []byte) ([]byte, error) {
		var asked struct {
			Port string `json:"port"`
			Call string `json:"call"`
		}
		if err := native.Unmarshal(question, &asked); err != nil {
			return nil, err
		}
		if asked.Port != "http" || asked.Call != "send" {
			return nil, native.Fault("the engine asked the client what it does not answer")
		}
		answer, err := r.answer(ctx, request)
		if err != nil {
			gaveUp = err
			return nil, err
		}
		now := millis(r.clock)
		if _, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
			return struct{}{}, r.tell(f, now)
		}); err != nil {
			return nil, err
		}
		return native.Marshal(answer)
	}
	now := millis(r.clock)
	answered, err := native.Run(ctx, component, func(f *native.Frame) (response, error) {
		if err := r.tell(f, now); err != nil {
			return response{}, err
		}
		status, err := f.Call("lunarlight_recorder_send", f.Handle(r.handle), f.JSON(written), lend.Secrets(f, secrets), f.OutBuffer(), f.OutTask())
		if err != nil {
			return response{}, err
		}
		if _, err := f.Asked(status, f.OutBuffer(), ask); err != nil {
			return response{}, err
		}
		var answered response
		return answered, f.TakeJSON(&answered)
	})
	if gaveUp != nil && errors.Is(err, gaveUp) {
		return Response{}, gaveUp
	}
	if err != nil {
		return Response{}, unanswered(err)
	}
	return answered.read()
}

// answer is what the client answers request in ctx, as the engine reads
// it.
func (r *Recorder) answer(ctx context.Context, request Request) (map[string]any, error) {
	if r.client == nil {
		return map[string]any{"error": "unconnected"}, nil
	}
	response, err := r.client(ctx, request)
	var went *UnansweredError
	if errors.As(err, &went) {
		return map[string]any{"error": went.Kind()}, nil
	}
	if err != nil {
		return nil, err
	}
	return map[string]any{"ok": response.written()}, nil
}

// Cassette is what was recorded, scrubbed: what a test writes to its file
// with [Cassette.Written]. It refuses one a credential is still in with a
// [*LeakError].
func (r *Recorder) Cassette(ctx context.Context) (*Cassette, error) {
	now := millis(r.clock)
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if err := r.tell(f, now); err != nil {
			return nil, err
		}
		if _, err := f.Call("lunarlight_recorder_cassette", f.Handle(r.handle), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_cassette_free")
	})
	if err != nil {
		return nil, leaked(err)
	}
	return &Cassette{handle: handle}, nil
}
