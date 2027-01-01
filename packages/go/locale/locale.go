package locale

import (
	"context"
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "locale"

// TagError is why a text is no tag or no range, or a tag cannot be said,
// by the engine's kind: `too_long`, `not_utf8`, `malformed`, `repeated`,
// `unregistered`, `no_likely_subtags` or `unspellable`.
type TagError struct {
	said *lunarlight.Error
	// Subtag is the part it is refused for, where it names one, and empty
	// otherwise.
	Subtag string
}

// Kind is the engine's name for why.
func (e *TagError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *TagError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *TagError) Unwrap() error { return e.said }

// raised is a refusal of the engine's as a [*TagError]; a spelling there is
// not, a request that could not be read, or a fault, as every package
// answers one.
func raised(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return err
	default:
		subtag, _ := said.Detail()["subtag"].(string)
		return &TagError{said: said, Subtag: subtag}
	}
}

// Direction is which way a language is written.
type Direction string

// The directions.
const (
	LTR Direction = "ltr"
	RTL Direction = "rtl"
)

// Spelling is a system that spells a language its own way: `nl_BE.UTF-8`
// (POSIX), `b+nl+BE` and `nl-rBE` (Android), `nl_BE` and the tag itself.
type Spelling string

// The spellings.
const (
	POSIX       Spelling = "posix"
	Android     Spelling = "android"
	Underscored Spelling = "underscored"
	BCP47       Spelling = "bcp47"
)

// Tag is a well-formed language tag, such as `nl-BE` or `zh-Hant-TW`,
// written in the case RFC 5646 writes each part in. Two tags are equal
// where they are written alike.
type Tag struct {
	handle *native.Handle
	text   string
}

// texted is what the call text answers of handle, as its text.
func texted(f *native.Frame, text string, handle *native.Handle) (string, error) {
	if _, err := f.Call(text, f.Handle(handle), f.OutBuffer()); err != nil {
		return "", err
	}
	return f.TakeText()
}

// tagged is the tag the call that wrote OutHandle answers, or nil where it
// wrote none.
func tagged(f *native.Frame) (*Tag, error) {
	handle, err := f.TakeHandle("lunarlight_tag_free")
	if err != nil || handle == nil {
		return nil, err
	}
	text, err := texted(f, "lunarlight_tag_text", handle)
	if err != nil {
		f.Free(handle)
		return nil, err
	}
	return &Tag{handle: handle, text: text}, nil
}

// tagOf is the tag the call name answers of args.
func tagOf(ctx context.Context, name string, args func(f *native.Frame) []native.Arg) (*Tag, error) {
	tag, err := native.Run(ctx, component, func(f *native.Frame) (*Tag, error) {
		if _, err := f.Call(name, append(args(f), f.OutHandle())...); err != nil {
			return nil, err
		}
		return tagged(f)
	})
	return tag, raised(err)
}

// ParseTag is the tag text writes. It refuses text with a [*TagError] of
// kind `too_long`, `not_utf8`, `malformed` or `repeated`.
func ParseTag(ctx context.Context, text string) (*Tag, error) {
	return tagOf(ctx, "lunarlight_tag_parse", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Text(text)}
	})
}

// Named is the language name is the English or the own name of, matched
// without case or accents, and false where it is none.
func Named(ctx context.Context, name string) (*Tag, bool, error) {
	tag, err := tagOf(ctx, "lunarlight_tag_named", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Text(name)}
	})
	return tag, tag != nil, err
}

// ReadSpelled is the language text spells in the system spelling.
func ReadSpelled(ctx context.Context, spelling Spelling, text string) (*Tag, error) {
	return tagOf(ctx, "lunarlight_locale_read_spelled", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Text(string(spelling)), f.Text(text)}
	})
}

// ReadAnySpelled is the language text spells in whichever system wrote it,
// and that system, told from the marks only it makes.
func ReadAnySpelled(ctx context.Context, text string) (*Tag, Spelling, error) {
	type read struct {
		tag      *Tag
		spelling Spelling
	}
	found, err := native.Run(ctx, component, func(f *native.Frame) (read, error) {
		if _, err := f.Call("lunarlight_locale_read_any_spelled", f.Text(text), f.OutHandle(), f.OutStr()); err != nil {
			return read{}, err
		}
		spelling, err := f.ReadStr()
		if err != nil {
			return read{}, err
		}
		tag, err := tagged(f)
		return read{tag: tag, spelling: Spelling(spelling)}, err
	})
	return found.tag, found.spelling, raised(err)
}

// Text is the tag, as it is written.
func (t *Tag) Text() string { return t.text }

// String is the tag, as it is written.
func (t *Tag) String() string { return t.text }

// Equal answers whether other is written as the tag is.
func (t *Tag) Equal(other *Tag) bool { return other != nil && other.text == t.text }

// Close frees the tag now, rather than when it is no longer reached.
func (t *Tag) Close() { t.handle.Close() }

// Parts is its parts: `tag`, the whole, and `language`, `extlang`,
// `script`, `region`, `variants` (a list), `extensions` and `private_use`
// where it has them.
func (t *Tag) Parts(ctx context.Context) (map[string]any, error) {
	parts, err := native.Run(ctx, component, func(f *native.Frame) (map[string]any, error) {
		if _, err := f.Call("lunarlight_tag_parts", f.Handle(t.handle), f.OutBuffer()); err != nil {
			return nil, err
		}
		parts := map[string]any{}
		return parts, f.TakeJSON(&parts)
	})
	return parts, raised(err)
}

// derived is the tag the call name answers of this one.
func (t *Tag) derived(ctx context.Context, name string) (*Tag, error) {
	return tagOf(ctx, name, func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Handle(t.handle)}
	})
}

// Canonical is the one form of the tags that mean the same (RFC 5646,
// 4.5).
func (t *Tag) Canonical(ctx context.Context) (*Tag, error) {
	return t.derived(ctx, "lunarlight_tag_canonical")
}

// Maximize is the tag with the script and region it leaves out, as CLDR
// finds them likely. It refuses with a [*TagError] of kind
// `no_likely_subtags` a language CLDR knows nothing of.
func (t *Tag) Maximize(ctx context.Context) (*Tag, error) {
	return t.derived(ctx, "lunarlight_tag_maximize")
}

// Minimize is the shortest tag that [Tag.Maximize] gives the same tag for.
func (t *Tag) Minimize(ctx context.Context) (*Tag, error) {
	return t.derived(ctx, "lunarlight_tag_minimize")
}

// Validate asks the IANA registry whether each subtag exists. It refuses
// with a [*TagError] of kind `unregistered`, with the first subtag that
// does not exist.
func (t *Tag) Validate(ctx context.Context) error {
	_, err := native.Run(ctx, component, func(f *native.Frame) (struct{}, error) {
		_, err := f.Call("lunarlight_tag_validate", f.Handle(t.handle))
		return struct{}{}, err
	})
	return raised(err)
}

// name is what the call name answers of the tag, and whether it answers.
func (t *Tag) name(ctx context.Context, name string) (string, bool, error) {
	type said struct {
		text  string
		found bool
	}
	found, err := native.Run(ctx, component, func(f *native.Frame) (said, error) {
		if _, err := f.Call(name, f.Handle(t.handle), f.OutBuffer()); err != nil {
			return said{}, err
		}
		text, ok, err := f.TakeOptional()
		return said{text: text, found: ok}, err
	})
	return found.text, found.found, raised(err)
}

// EnglishName is what CLDR calls the language in English, and false where
// it calls it nothing.
func (t *Tag) EnglishName(ctx context.Context) (string, bool, error) {
	return t.name(ctx, "lunarlight_tag_english_name")
}

// OwnName is what CLDR calls the language in that language, and false
// where it calls it nothing.
func (t *Tag) OwnName(ctx context.Context) (string, bool, error) {
	return t.name(ctx, "lunarlight_tag_own_name")
}

// Direction is which way the language is written.
func (t *Tag) Direction(ctx context.Context) (Direction, error) {
	direction, err := native.Run(ctx, component, func(f *native.Frame) (Direction, error) {
		if _, err := f.Call("lunarlight_tag_direction", f.Handle(t.handle), f.OutStr()); err != nil {
			return "", err
		}
		said, err := f.ReadStr()
		return Direction(said), err
	})
	return direction, raised(err)
}

// Spelled is the tag as the system spelling spells it. It refuses with a
// [*TagError] of kind `unspellable`, with the part that cannot be said.
func (t *Tag) Spelled(ctx context.Context, spelling Spelling) (string, error) {
	text, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_locale_write_spelled", f.Text(string(spelling)), f.Handle(t.handle), f.OutBuffer()); err != nil {
			return "", err
		}
		return f.TakeText()
	})
	return text, raised(err)
}
