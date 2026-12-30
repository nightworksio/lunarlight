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
		if _, err := f.Call(name, append(args(f), f.OutHandle())...); err != nil {
			return nil, err
		}
		handle, err := f.TakeHandle("lunarlight_range_free")
		if err != nil || handle == nil {
			return nil, err
		}
		text, err := texted(f, "lunarlight_range_text", handle)
		if err != nil {
			f.Free(handle)
			return nil, err
		}
		return &Range{handle: handle, text: text}, nil
	})
	return made, raised(err)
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
		if _, err := f.Call("lunarlight_range_matches", f.Handle(r.handle), f.Handle(tag.handle), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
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

// chosen is the tag of available at the place the engine wrote, or nil
// where it wrote none.
func chosen(f *native.Frame, available []*Tag) (*Tag, error) {
	var at *int
	if err := f.TakeJSON(&at); err != nil || at == nil {
		return nil, err
	}
	if *at < 0 || *at >= len(available) {
		return nil, native.Fault("the engine chose a tag past the end of those available")
	}
	return available[*at], nil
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
		if _, err := f.Call("lunarlight_accept_language_read", f.Text(header), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_accept_language_free")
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
		if _, err := f.Call(name, f.Handle(a.handle), f.OutBuffer()); err != nil {
			return nil, err
		}
		var texts []string
		return texts, f.TakeJSON(&texts)
	})
	if err != nil {
		return nil, raised(err)
	}
	ranges := make([]*Range, 0, len(texts))
	for _, text := range texts {
		made, err := ParseRange(ctx, text)
		if err != nil {
			return nil, err
		}
		ranges = append(ranges, made)
	}
	return ranges, nil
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
	tag, err := native.Run(ctx, component, func(f *native.Frame) (*Tag, error) {
		if _, err := f.Call("lunarlight_accept_language_lookup", f.Handle(a.handle), f.JSON(textsOf(available)), f.OutBuffer()); err != nil {
			return nil, err
		}
		return chosen(f, available)
	})
	return tag, raised(err)
}

// IsISO6391 answers whether code is a code of ISO 639-1, in any case.
func IsISO6391(ctx context.Context, code string) (bool, error) {
	is, err := native.Run(ctx, component, func(f *native.Frame) (bool, error) {
		if _, err := f.Call("lunarlight_locale_is_iso_639_1", f.Text(code), f.OutBool()); err != nil {
			return false, err
		}
		return f.ReadBool()
	})
	return is, raised(err)
}

// Shortened is text, and what is left of it each time a subtag is dropped
// from its end, longest first. The text need not be a tag, and is never
// refused.
func Shortened(ctx context.Context, text string) ([]string, error) {
	texts, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_locale_shortened", f.Text(text), f.OutBuffer()); err != nil {
			return nil, err
		}
		var texts []string
		return texts, f.TakeJSON(&texts)
	})
	return texts, raised(err)
}

// Filter is the tags of available that any of ranges matches, in the
// order of the ranges (RFC 4647, 3.3.2).
func Filter(ctx context.Context, ranges []*Range, available []*Tag) ([]*Tag, error) {
	tags, err := native.Run(ctx, component, func(f *native.Frame) ([]*Tag, error) {
		if _, err := f.Call("lunarlight_locale_filter", f.JSON(textsOf(ranges)), f.JSON(textsOf(available)), f.OutBuffer()); err != nil {
			return nil, err
		}
		var places []int
		if err := f.TakeJSON(&places); err != nil {
			return nil, err
		}
		tags := make([]*Tag, 0, len(places))
		for _, at := range places {
			if at < 0 || at >= len(available) {
				return nil, native.Fault("the engine chose a tag past the end of those available")
			}
			tags = append(tags, available[at])
		}
		return tags, nil
	})
	return tags, raised(err)
}

// Lookup is the one tag of available that is best for someone who asks for
// ranges, their first choice first (RFC 4647, 3.4), or nil.
func Lookup(ctx context.Context, ranges []*Range, available []*Tag) (*Tag, error) {
	tag, err := native.Run(ctx, component, func(f *native.Frame) (*Tag, error) {
		if _, err := f.Call("lunarlight_locale_lookup", f.JSON(textsOf(ranges)), f.JSON(textsOf(available)), f.OutBuffer()); err != nil {
			return nil, err
		}
		return chosen(f, available)
	})
	return tag, raised(err)
}

// Fallbacks is the tags to look for, most specific first, for someone who
// asks for tags.
func Fallbacks(ctx context.Context, tags []*Tag) ([]*Tag, error) {
	texts, err := native.Run(ctx, component, func(f *native.Frame) ([]string, error) {
		if _, err := f.Call("lunarlight_locale_fallbacks", f.JSON(textsOf(tags)), f.OutBuffer()); err != nil {
			return nil, err
		}
		var texts []string
		return texts, f.TakeJSON(&texts)
	})
	if err != nil {
		return nil, raised(err)
	}
	found := make([]*Tag, 0, len(texts))
	for _, text := range texts {
		tag, err := ParseTag(ctx, text)
		if err != nil {
			return nil, err
		}
		found = append(found, tag)
	}
	return found, nil
}
