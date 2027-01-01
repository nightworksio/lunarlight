package locale

import (
	"context"

	"github.com/nightworksio/lunarlight-go/internal/native"
)

// Range is what someone asks for: a language tag, or a pattern of one,
// such as `de-*-DE`.
type Range struct {
	handle *native.Handle
	text   string
}

// rangeOf is the range the call name answers of args.
func rangeOf(ctx context.Context, name string, args func(f *native.Frame) []native.Arg) (*Range, error) {
	made, err := native.Run(ctx, component, func(f *native.Frame) (*Range, error) {
		handle, err := f.Made(name, "lunarlight_range_free", args(f)...)
		if err != nil {
			return nil, err
		}
		text, err := f.TextOf("lunarlight_range_text", f.Handle(handle))
		return &Range{handle: handle, text: text}, err
	})
	if err != nil {
		return nil, raised(err)
	}
	return made, nil
}

// ParseRange is the range text writes. It refuses text as [ParseTag]
// refuses a tag.
func ParseRange(ctx context.Context, text string) (*Range, error) {
	return rangeOf(ctx, "lunarlight_range_parse", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Text(text)}
	})
}

// RangeOf is the range that asks for tag and what is more specific.
func RangeOf(ctx context.Context, tag *Tag) (*Range, error) {
	return rangeOf(ctx, "lunarlight_range_of", func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Handle(tag.handle)}
	})
}

// Text is the range, as it is written.
func (r *Range) Text() string { return r.text }

// String is the range, as it is written.
func (r *Range) String() string { return r.text }

// Equal answers whether other is written as the range is.
func (r *Range) Equal(other *Range) bool { return other != nil && other.text == r.text }

// Close frees the range now, rather than when it is no longer reached.
func (r *Range) Close() { r.handle.Close() }

// Matches answers whether the range matches tag, by extended filtering
// (RFC 4647, 3.3.2).
func (r *Range) Matches(ctx context.Context, tag *Tag) (bool, error) {
	matches, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		return f.BoolOf("lunarlight_range_matches", f.Handle(r.handle), f.Handle(tag.handle))
	})
	return matches, raised(err)
}

// textsOf is the text of each of items, as the engine is handed a list.
func textsOf[T interface{ Text() string }](items []T) []string {
	texts := make([]string, 0, len(items))
	for _, item := range items {
		texts = append(texts, item.Text())
	}
	return texts
}

// chosen is the tag of available at the place the call name answers of args,
// or nil where it answers none.
func chosen(ctx context.Context, name string, available []*Tag, args func(f *native.Frame) []native.Arg) (*Tag, error) {
	at, err := native.Run(ctx, component, func(f *native.Frame) (*int, error) {
		return native.JSONOf[*int](f, name, args(f)...)
	})
	if err != nil || at == nil {
		return nil, raised(err)
	}
	return native.At(available, *at)
}

// each is what read makes of each of texts, in their order, or why it can
// make nothing of one.
func each[T any](texts []string, read func(text string) (T, error)) ([]T, error) {
	made := make([]T, 0, len(texts))
	for _, text := range texts {
		one, err := read(text)
		if err != nil {
			return nil, err
		}
		made = append(made, one)
	}
	return made, nil
}

// AcceptLanguage is what an Accept-Language header asks for. It is never
// refused: an entry that cannot be read, and every entry past the first
// 32, is passed over.
type AcceptLanguage struct {
	handle *native.Handle
}

// ReadAcceptLanguage is what header asks for.
func ReadAcceptLanguage(ctx context.Context, header string) (*AcceptLanguage, error) {
	handle, err := native.Run(ctx, component, func(f *native.Frame) (*native.Handle, error) {
		return f.Made("lunarlight_accept_language_read", "lunarlight_accept_language_free", f.Text(header))
	})
	if err != nil {
		return nil, raised(err)
	}
	return &AcceptLanguage{handle: handle}, nil
}

// Close frees what the header asks for now, rather than when it is no
// longer reached.
func (a *AcceptLanguage) Close() { a.handle.Close() }

// listedRanges is the ranges the call name writes as a list of texts.
func (a *AcceptLanguage) listedRanges(ctx context.Context, name string) ([]*Range, error) {
	texts, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		return native.JSONOf[[]string](f, name, f.Handle(a.handle))
	})
	if err != nil {
		return nil, raised(err)
	}
	return each(texts, func(text string) (*Range, error) { return ParseRange(ctx, text) })
}

// Ranges is the ranges that are asked for, the most wanted first.
func (a *AcceptLanguage) Ranges(ctx context.Context) ([]*Range, error) {
	return a.listedRanges(ctx, "lunarlight_accept_language_ranges")
}

// Refused is the ranges that are not acceptable, which have a weight of
// zero.
func (a *AcceptLanguage) Refused(ctx context.Context) ([]*Range, error) {
	return a.listedRanges(ctx, "lunarlight_accept_language_refused")
}

// Lookup is the one tag of available that is best, among those that are
// not refused, or nil.
func (a *AcceptLanguage) Lookup(ctx context.Context, available []*Tag) (*Tag, error) {
	return chosen(ctx, "lunarlight_accept_language_lookup", available, func(f *native.Frame) []native.Arg {
		return []native.Arg{f.Handle(a.handle), f.JSON(textsOf(available))}
	})
}

// IsISO6391 answers whether code is a code of ISO 639-1, in any case.
func IsISO6391(ctx context.Context, code string) (bool, error) {
	is, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		return f.BoolOf("lunarlight_locale_is_iso_639_1", f.Text(code))
	})
	return is, raised(err)
}

// Shortened is text, and what is left of it each time a subtag is dropped
// from its end, longest first. The text need not be a tag, and is never
// refused.
func Shortened(ctx context.Context, text string) ([]string, error) {
	texts, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		return native.JSONOf[[]string](f, "lunarlight_locale_shortened", f.Text(text))
	})
	return texts, raised(err)
}

// Filter is the tags of available that any of ranges matches, in the
// order of the ranges (RFC 4647, 3.3.2).
func Filter(ctx context.Context, ranges []*Range, available []*Tag) ([]*Tag, error) {
	places, err := native.Run(ctx, component, func(f *native.Frame) ([]int, error) {
		return native.JSONOf[[]int](f, "lunarlight_locale_filter", f.JSON(textsOf(ranges)), f.JSON(textsOf(available)))
	})
	if err != nil {
		return nil, raised(err)
	}
	return native.AllAt(available, places)
}

// Lookup is the one tag of available that is best for someone who asks for
// ranges, their first choice first (RFC 4647, 3.4), or nil.
func Lookup(ctx context.Context, ranges []*Range, available []*Tag) (*Tag, error) {
	return chosen(ctx, "lunarlight_locale_lookup", available, func(f *native.Frame) []native.Arg {
		return []native.Arg{f.JSON(textsOf(ranges)), f.JSON(textsOf(available))}
	})
}

// Fallbacks is the tags to look for, most specific first, for someone who
// asks for tags.
func Fallbacks(ctx context.Context, tags []*Tag) ([]*Tag, error) {
	texts, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		return native.JSONOf[[]string](f, "lunarlight_locale_fallbacks", f.JSON(textsOf(tags)))
	})
	if err != nil {
		return nil, raised(err)
	}
	return each(texts, func(text string) (*Tag, error) { return ParseTag(ctx, text) })
}
