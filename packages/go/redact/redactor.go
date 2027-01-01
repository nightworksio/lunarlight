package redact

import (
	"context"
	"encoding/json"

	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Redactor is a redactor, made once from its rules and asked of every text,
// value and stream. It may be used from several goroutines at once.
//
// Anything left out of its rules is what ships: the marker [Marker], the
// keys of [Credentials] and [PrivateContent], and [Standard]. Forgetting a
// rule must not be how a token is logged.
type Redactor struct {
	handle *native.Handle
}

// A package of the module that takes a redactor, such as trace, lends its
// handle to the engine's calls through this.
func init() {
	native.Redactor = func(given any) *native.Handle {
		if redactor, ok := given.(*Redactor); ok && redactor != nil {
			return redactor.handle
		}
		return nil
	}
}

// New is the redactor of options.
func New(ctx context.Context, options ...Option) (*Redactor, error) {
	rules, secrets := written(options)
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call("lunarlight_redactor_new", f.JSON(rules), lend.Secrets(f, secrets), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_redactor_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Redactor{handle: handle}, nil
}

// Close frees the redactor now, rather than when it is no longer reached.
func (r *Redactor) Close() { r.handle.Close() }

// LeftOut is the name of each known value the redactor looks for nowhere, as
// it is shorter than [WithShortestKnown] says: nil for one without a name, and
// never a value. Each is shown wherever it is written, so a caller that finds
// any here warns of it, or refuses to go on.
func (r *Redactor) LeftOut(ctx context.Context) ([]*string, error) {
	names, err := native.Run(ctx, component, func(f *native.Frame) ([]*string, error) {
		if _, err := f.Call("lunarlight_redactor_left_out", f.Handle(r.handle), f.OutBuffer()); err != nil {
			return nil, err
		}
		names := []*string{}
		err := f.TakeJSON(&names)
		return names, err
	})
	return names, raised(err)
}

// answer is one text's answer, as the engine writes it.
type answer struct {
	Text   string         `json:"text"`
	Report map[string]int `json:"report"`
}

// Text is text without what the rules match, with what each rule took
// counted into report, which may be nil.
func (r *Redactor) Text(ctx context.Context, text string, report Report) (string, error) {
	said, err := native.Run(ctx, component, func(f *native.Frame) (answer, error) {
		var said answer
		if _, err := f.Call("lunarlight_redactor_text", f.Handle(r.handle), f.Text(text), f.OutBuffer()); err != nil {
			return said, err
		}
		return said, f.TakeJSON(&said)
	})
	if err != nil {
		return "", raised(err)
	}
	counted(report, said.Report)
	return said.Text, nil
}

// Texts is each of texts as [Redactor.Text] answers it, with one crossing
// into the engine for all of them.
func (r *Redactor) Texts(ctx context.Context, texts []string, report Report) ([]string, error) {
	listed := append([]string{}, texts...)
	said, err := native.Run(ctx, component, func(f *native.Frame) ([]answer, error) {
		var said []answer
		if _, err := f.Call("lunarlight_redactor_texts", f.Handle(r.handle), f.JSON(listed), f.OutBuffer()); err != nil {
			return nil, err
		}
		return said, f.TakeJSON(&said)
	})
	if err != nil {
		return nil, raised(err)
	}
	if len(said) != len(texts) {
		return nil, native.Fault("the engine answered another number of texts than it was handed")
	}
	redacted := make([]string, 0, len(said))
	for _, one := range said {
		counted(report, one.Report)
		redacted = append(redacted, one.Text)
	}
	return redacted, nil
}

// Taken is what [Redactor.Text] takes out of text: what each marker it
// writes stands for, in their order, each held as a secret.
func (r *Redactor) Taken(ctx context.Context, text string) ([]secret.Secret, error) {
	values, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_redactor_taken", f.Handle(r.handle), f.Text(text), f.OutHandle()); err != nil {
			return nil, err
		}
		return lend.Taken(f)
	})
	if err != nil {
		return nil, raised(err)
	}
	taken := make([]secret.Secret, 0, len(values))
	for _, value := range values {
		taken = append(taken, secret.New(value))
	}
	return taken, nil
}

// Sighting is a secret found in a text: the rule that found it and where it
// starts, and nothing of the secret, neither a part of it nor how long it
// is. It may be printed and logged.
type Sighting struct {
	// Rule is the rule, as a [Report] names it: known:SMTP_PASSWORD by the
	// name the secret was given, or shape:jwt.
	Rule string `json:"rule"`
	// Offset is the byte of the text it starts at.
	Offset int `json:"offset"`
	// Line is the line that is on, from 1, as an editor counts lines.
	Line int `json:"line"`
}

// Scan is every secret the rules find in text, in the order they stand:
// what [Redactor.Taken] takes, told without a part of it, so a check that
// refuses a recording or a log says what leaked and may be read by anyone.
// A marker already in text is no secret.
func (r *Redactor) Scan(ctx context.Context, text string) ([]Sighting, error) {
	found, err := native.Run(ctx, component, func(f *native.Frame) ([]Sighting, error) {
		var found []Sighting
		if _, err := f.Call("lunarlight_redactor_scan", f.Handle(r.handle), f.Text(text), f.OutBuffer()); err != nil {
			return nil, err
		}
		return found, f.TakeJSON(&found)
	})
	if err != nil {
		return nil, raised(err)
	}
	return found, nil
}

// valued is one value's answer, as the engine writes it.
type valued struct {
	Value  json.RawMessage `json:"value"`
	Report map[string]int  `json:"report"`
}

// ValueJSON is the JSON value written in value without what the rules
// match, written as JSON, with what each rule took counted into report.
//
// It refuses with [ErrTooMany] a value that holds more than [MostValues]
// values.
func (r *Redactor) ValueJSON(ctx context.Context, value []byte, report Report) ([]byte, error) {
	said, err := native.Run(ctx, component, func(f *native.Frame) (valued, error) {
		var said valued
		if _, err := f.Call("lunarlight_redactor_value", f.Handle(r.handle), f.Bytes(value), f.OutBuffer()); err != nil {
			return said, err
		}
		return said, f.TakeJSON(&said)
	})
	if err != nil {
		return nil, raised(err)
	}
	counted(report, said.Report)
	return said.Value, nil
}

// Value is value, as encoding/json writes it, without what the rules
// match, read back as encoding/json reads a value into an any, with each
// number a json.Number so that none loses a digit.
func (r *Redactor) Value(ctx context.Context, value any, report Report) (any, error) {
	given, err := native.Marshal(value)
	if err != nil {
		return nil, err
	}
	redacted, err := r.ValueJSON(ctx, given, report)
	if err != nil {
		return nil, err
	}
	var read any
	if err := native.Unmarshal(redacted, &read); err != nil {
		return nil, err
	}
	return read, nil
}

// Stream is a stream, which answers as [Redactor.Text] does wherever its
// input is cut, reading lines of up to [LongestLine] bytes whole.
func (r *Redactor) Stream(ctx context.Context) (*Stream, error) {
	return r.stream(ctx, nil)
}

// StreamWithLongestLine is a stream that reads lines of up to longest
// bytes whole.
func (r *Redactor) StreamWithLongestLine(ctx context.Context, longest uint32) (*Stream, error) {
	return r.stream(ctx, &longest)
}

// stream is a stream reading lines of up to longest bytes whole, or as
// many as the engine does where it is nil.
func (r *Redactor) stream(ctx context.Context, longest *uint32) (*Stream, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		limit := f.Null()
		if longest != nil {
			limit = f.Size(*longest)
		}
		if _, err := f.Call("lunarlight_redactor_stream", f.Handle(r.handle), limit, f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_stream_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &Stream{handle: handle}, nil
}

// Stream is a chunked scrubber of bytes. One goroutine pushes to it at a
// time.
//
// It answers as [Redactor.Text] does, but for one answer. What still has
// something in it after eight readings goes with its whole line, and beside a
// known value that spans lines a stream takes out the side it is on alone.
type Stream struct {
	handle *native.Handle
}

// Close frees the stream now, rather than when it is no longer reached.
func (s *Stream) Close() { s.handle.Close() }

// bytesOf is what the call name answers of the stream, lent piece where
// it takes one.
func (s *Stream) bytesOf(ctx context.Context, name string, piece []byte, lends bool) ([]byte, error) {
	out, err := native.Run(ctx, component, func(f *native.Frame) ([]byte, error) {
		args := []native.Arg{f.Handle(s.handle)}
		if lends {
			args = append(args, f.Bytes(piece))
		}
		if _, err := f.Call(name, append(args, f.OutBuffer())...); err != nil {
			return nil, err
		}
		return f.TakeWhole()
	})
	if err != nil {
		return nil, raised(err)
	}
	return out, nil
}

// Push is the redacted bytes of piece and those before it that no later
// piece can change.
func (s *Stream) Push(ctx context.Context, piece []byte) ([]byte, error) {
	return s.bytesOf(ctx, "lunarlight_stream_push", piece, true)
}

// Finish is the rest of the redacted bytes.
func (s *Stream) Finish(ctx context.Context) ([]byte, error) {
	return s.bytesOf(ctx, "lunarlight_stream_finish", nil, false)
}

// Report is what was removed so far, by rule.
func (s *Stream) Report(ctx context.Context) (Report, error) {
	report, err := native.Run(ctx, component, func(f *native.Frame) (Report, error) {
		report := Report{}
		if _, err := f.Call("lunarlight_stream_report", f.Handle(s.handle), f.OutBuffer()); err != nil {
			return nil, err
		}
		return report, f.TakeJSON(&report)
	})
	if err != nil {
		return nil, raised(err)
	}
	return report, nil
}
