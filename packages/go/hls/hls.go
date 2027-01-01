package hls

import (
	"context"
	"encoding/json"
	"errors"
	"strconv"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/lend"
	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// component is the name the engine carries this package's engine by.
const component = "hls"

// Error is a playlist the engine does not read, by the reader's kind, such
// as `not_a_playlist` or `bad_replacement`, with the line it is about and
// the byte it is at.
type Error struct {
	said     *lunarlight.Error
	line, at uint64
}

// Kind is why the playlist is not read, in every language.
func (e *Error) Kind() string { return e.said.Kind() }

// Line is the line the refusal is about, counted from 1.
func (e *Error) Line() uint64 { return e.line }

// At is the byte of the playlist the refusal is at.
func (e *Error) At() uint64 { return e.at }

// Error is the message, which says nothing of the playlist.
func (e *Error) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *Error) Unwrap() error { return e.said }

// whole is the whole number the engine's failure says under name.
func whole(said *lunarlight.Error, name string) uint64 {
	number, _ := said.Detail()[name].(json.Number)
	read, _ := strconv.ParseUint(number.String(), 10, 64)
	return read
}

// raised is a refusal of the reader's as an [*Error]; a request that could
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
		return &Error{said: said, line: whole(said, "line"), at: whole(said, "at")}
	}
}

// Limits is the bytes, the lines and the expansion a playlist is read
// within, each the reader's own where it is nil.
type Limits struct {
	Bytes    *uint64 `json:"bytes,omitempty"`
	Lines    *uint64 `json:"lines,omitempty"`
	Expanded *uint64 `json:"expanded,omitempty"`
}

// Options is what a playlist is read with: the address it was fetched
// from, which every relative address in it is resolved against, nil where
// there is none; the variables of the multivariant playlist it was reached
// from, each a name and a value, nil where it was reached from none, so
// that an EXT-X-DEFINE:IMPORT is refused; and the limits it is read
// within, nil for the reader's own.
type Options struct {
	Address  *secret.Text
	Imported [][2]string
	Limits   *Limits
}

// written is the options as the engine reads them, each secret of the
// address added to secrets.
func (o Options) written(secrets *[]secret.Secret) map[string]any {
	options := map[string]any{}
	if o.Address != nil {
		options["address"] = lend.Pieces(*o.Address, secrets)
	}
	if o.Imported != nil {
		options["imported"] = o.Imported
	}
	if o.Limits != nil {
		options["limits"] = o.Limits
	}
	return options
}

// Playlist is a playlist read: its kind, `media` or `multivariant`, the
// digits of its EXT-X-VERSION, nil where it names none, and its tags,
// addresses, skipped lines and variables, each as the engine writes it,
// every number a json.Number.
type Playlist struct {
	Kind      string           `json:"kind"`
	Version   *string          `json:"version"`
	Tags      []map[string]any `json:"tags"`
	Addresses []map[string]any `json:"addresses"`
	Skipped   []map[string]any `json:"skipped"`
	Variables [][]string       `json:"variables"`
}

// Read is the playlist data is, read with options. It refuses a playlist
// the reader does not read with an [*Error].
func Read(ctx context.Context, data []byte, options Options) (Playlist, error) {
	var secrets []secret.Secret
	asked := options.written(&secrets)
	read, err := native.Run(ctx, component, func(f *native.Frame) (Playlist, error) {
		var read Playlist
		if _, err := f.Call("lunarlight_hls_read", f.Bytes(data), f.JSON(asked), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return read, err
		}
		err := f.TakeJSON(&read)
		return read, err
	})
	return read, raised(err)
}

// Rewrite is the playlist data is, read with options, written again with
// each address replaced by the entry of replace at its place, or kept where
// the entry is nil, and every other byte as it was. It refuses with an
// [*Error] a playlist the reader does not read and an address that would
// not read back as itself, and with an error of kind [lunarlight.Request]
// a replace that is not as long as the addresses are many.
func Rewrite(ctx context.Context, data []byte, options Options, replace []*secret.Text) (string, error) {
	return rewritten(ctx, "lunarlight_hls_rewrite", data, options, replace)
}

// Every is every address a player might find in data, whether or not it is a
// playlist, found with options: each line that is no tag and no comment, and
// each URI of a tag, known or not, in quotes or not, as [Playlist] writes an
// address. One that is the whole value of a tag names the tag and no
// attribute. It is for a proxy whose player takes what [Read] refuses, and it
// refuses with an [*Error] only what bounds the work and data that is not
// UTF-8.
func Every(ctx context.Context, data []byte, options Options) ([]map[string]any, error) {
	var secrets []secret.Secret
	asked := options.written(&secrets)
	found, err := native.Run(ctx, component, func(f *native.Frame) ([]map[string]any, error) {
		var found []map[string]any
		if _, err := f.Call("lunarlight_hls_every", f.Bytes(data), f.JSON(asked), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return nil, err
		}
		err := f.TakeJSON(&found)
		return found, err
	})
	return found, raised(err)
}

// RewriteEvery is the text data is, written again with each address [Every]
// answers replaced by the entry of replace at its place, as [Rewrite] writes
// a playlist.
func RewriteEvery(ctx context.Context, data []byte, options Options, replace []*secret.Text) (string, error) {
	return rewritten(ctx, "lunarlight_hls_rewrite_every", data, options, replace)
}

// rewritten is what the engine's function name answers of data, read with
// options, and replace.
func rewritten(ctx context.Context, name string, data []byte, options Options, replace []*secret.Text) (string, error) {
	var secrets []secret.Secret
	asked := options.written(&secrets)
	replaced := make([]any, 0, len(replace))
	for _, address := range replace {
		if address == nil {
			replaced = append(replaced, nil)
		} else {
			replaced = append(replaced, lend.Pieces(*address, &secrets))
		}
	}
	written, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call(name, f.Bytes(data), f.JSON(asked), f.JSON(replaced), lend.Secrets(f, secrets), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
	return written, raised(err)
}

// Value is the attribute's value written, by each type it reads as:
// `quoted`, `list`, `enumerated`, `integer`, `hex`, `hex_bytes`, `float`,
// `signed_float` and `resolution`, each nil where it is not of that type;
// and false where it is no attribute's value.
func Value(ctx context.Context, written string) (map[string]any, bool, error) {
	read, err := native.Run(ctx, component, func(f *native.Frame) (any, error) {
		if _, err := f.Call("lunarlight_hls_value", f.Text(written), f.OutBuffer()); err != nil {
			return nil, err
		}
		var read any
		err := f.TakeJSON(&read)
		return read, err
	})
	if err != nil {
		return nil, false, raised(err)
	}
	value, ok := read.(map[string]any)
	return value, ok, nil
}
