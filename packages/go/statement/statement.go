package statement

import (
	"context"
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "statement"

// UnreadableError is a file that cannot be read as the format it was read
// as, by the reader's kind: `malformed`, `bad_amount`, `too_many_lines` and
// the others vectors/statement/ names. The message names a line or a limit
// and never content of the file.
type UnreadableError struct {
	said *lunarlight.Error
}

// Kind is the reader's name for why the file cannot be read.
func (e *UnreadableError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *UnreadableError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *UnreadableError) Unwrap() error { return e.said }

// raised is a reader's refusal as an [*UnreadableError], by its kind; a
// request that could not be read, or a fault, as every package answers
// one.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return err
	default:
		return &UnreadableError{said: said}
	}
}

// Detect is the format data is in, by its name, without reading the whole
// file, and false where it is in none.
func Detect(ctx context.Context, data []byte) (string, bool, error) {
	type detected struct {
		name  string
		found bool
	}
	found, err := native.Run(ctx, component, func(f *native.Frame) (detected, error) {
		if _, err := f.Call("lunarlight_statement_detect", f.Bytes(data), f.OutBuffer()); err != nil {
			return detected{}, err
		}
		name, ok, err := f.TakeOptional()
		return detected{name: name, found: ok}, err
	})
	return found.name, found.found, raised(err)
}

// Formats is the name of every format, in the order [Detect] tries them.
func Formats(ctx context.Context) ([]string, error) {
	names, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_statement_formats", f.OutBuffer()); err != nil {
			return nil, err
		}
		var names []string
		return names, f.TakeJSON(&names)
	})
	return names, raised(err)
}

// Format is the format name names, by the name it has in every language.
// It refuses a format there is not with an error of kind
// [lunarlight.Request], in the words the crate refuses it in.
func Format(ctx context.Context, name string) (string, error) {
	format, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_statement_format", f.Text(name), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
	return format, raised(err)
}

// Limits is the limits on a file that are lowered or raised, by their
// names: bytes, line, lines, field, entries and depth.
type Limits map[string]uint64

// Options is what a file is read with: the year it is read in, the limits
// that are lowered or raised, and the format it is read as, where it is not
// to be detected. They are checked when they are made. The zero Options is
// the year 0, the reader's limits, and the format detected.
type Options struct {
	written []byte
}

// NewOptions is the options of year, of limits, which may be nil, and of
// format, which is detected where it is empty. It refuses, with an error of
// kind [lunarlight.Request] in the words the crate refuses them in, a year
// no reader reads in and a limit or a format there is not.
func NewOptions(ctx context.Context, year int, limits Limits, format string) (Options, error) {
	written := map[string]any{"year": year}
	if limits != nil {
		written["limits"] = limits
	}
	if format != "" {
		written["format"] = format
	}
	given, err := native.Marshal(written)
	if err != nil {
		return Options{}, err
	}
	return OptionsFromJSON(ctx, given)
}

// OptionsFromJSON is the options written as JSON, as a configuration
// writes them: `{ "year", "limits", "format" }`. It refuses what
// [NewOptions] refuses, and a limit that is no whole number of zero or
// more.
func OptionsFromJSON(ctx context.Context, written []byte) (Options, error) {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_statement_check_options", f.Bytes(written))
		return struct{}{}, err
	})
	if err != nil {
		return Options{}, raised(err)
	}
	return Options{written: append([]byte{}, written...)}, nil
}

// String is the options as JSON.
func (o Options) String() string {
	return "Options(" + string(o.json()) + ")"
}

// json is the options as the engine reads them.
func (o Options) json() []byte {
	if o.written == nil {
		return []byte(`{"year":0}`)
	}
	return o.written
}

// Statements is every statement of a file, as JSON reads it, and the check
// of each: `"balanced"`, `{"unchecked": why}` or
// `{"unbalanced": {"difference": {"minor", "currency"}}}`. Each number is a
// json.Number, so none loses a digit.
type Statements struct {
	Format     string           `json:"format"`
	Statements []map[string]any `json:"statements"`
	Checks     []any            `json:"checks"`
}

// Read is every statement of data, read as the format options names or as
// the one it is detected to be. It refuses a file that cannot be read with
// an [*UnreadableError].
func Read(ctx context.Context, data []byte, options Options) (Statements, error) {
	read, err := native.Run(ctx, component, func(f *native.Frame) (Statements, error) {
		var read Statements
		if _, err := f.Call("lunarlight_statement_read", f.Bytes(data), f.Bytes(options.json()), f.OutBuffer()); err != nil {
			return read, err
		}
		if err := f.TakeJSON(&read); err != nil {
			return read, err
		}
		if len(read.Checks) != len(read.Statements) {
			return read, native.Fault("the engine checked another number of statements than it read")
		}
		return read, nil
	})
	return read, raised(err)
}
