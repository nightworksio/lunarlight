package messageformat

import (
	"strconv"

	"github.com/nightworksio/lunarlight-go/internal/native"
)

// PluralRules is the plural rules of a locale, cardinal (`1 file`) or
// ordinal (`1st`).
type PluralRules struct {
	handle *native.Handle
}

// rules is the rules the call name makes for locale.
func rules(name, locale string) (*PluralRules, error) {
	handle, err := native.Run(component, func(f *native.Frame) (*native.Handle, error) {
		if _, err := f.Call(name, f.Text(locale), f.OutHandle()); err != nil {
			return nil, err
		}
		return f.TakeHandle("lunarlight_plural_rules_free")
	})
	if err != nil {
		return nil, raised(err)
	}
	return &PluralRules{handle: handle}, nil
}

// Cardinal is the rules by which locale counts.
func Cardinal(locale string) (*PluralRules, error) {
	return rules("lunarlight_plural_rules_cardinal", locale)
}

// Ordinal is the rules by which locale orders.
func Ordinal(locale string) (*PluralRules, error) {
	return rules("lunarlight_plural_rules_ordinal", locale)
}

// Close frees the rules now, rather than when they are no longer reached.
func (r *PluralRules) Close() { r.handle.Close() }

// Category is the category of number, such as `one` or `other`, read as
// MF2 writes a number: `1.0` is not `1`. It refuses a text that writes no
// number with an error of kind [lunarlight.Request].
func (r *PluralRules) Category(number string) (string, error) {
	category, err := native.Run(component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_plural_rules_category", f.Handle(r.handle), f.Text(number), f.OutStr()); err != nil {
			return "", err
		}
		return f.ReadStr()
	})
	return category, raised(err)
}

// written is what the call name answers of handle, read into into.
func written[T any](name string, handle *native.Handle, into T) (T, error) {
	read, err := native.Run(component, func(f *native.Frame) (T, error) {
		if _, err := f.Call(name, f.Handle(handle), f.OutBuffer()); err != nil {
			return into, err
		}
		return into, f.TakeJSON(&into)
	})
	return read, raised(err)
}

// Categories is its categories, each with the rule that chooses it.
func (r *PluralRules) Categories() (map[string]string, error) {
	return written("lunarlight_plural_rules_categories", r.handle, map[string]string{})
}

// Samples is CLDR's samples of the numbers each category is for, by
// category: `integers` and `decimals`, each as CLDR writes them, and
// `more_integers` and `more_decimals`, whether CLDR's list goes on past
// them.
func (r *PluralRules) Samples() (map[string]any, error) {
	return written("lunarlight_plural_rules_samples", r.handle, map[string]any{})
}

// PluralForms is what a Plural-Forms field says: how many forms a language
// has, and which of them a count takes. A count and a value are 64-bit
// unsigned numbers.
type PluralForms struct {
	handle  *native.Handle
	written string
}

// forms is the field the call name reads of text, or nil where it reads
// none.
func forms(name, text string) (*PluralForms, error) {
	read, err := native.Run(component, func(f *native.Frame) (*PluralForms, error) {
		if _, err := f.Call(name, f.Text(text), f.OutHandle()); err != nil {
			return nil, err
		}
		handle, err := f.TakeHandle("lunarlight_plural_forms_free")
		if err != nil || handle == nil {
			return nil, err
		}
		if _, err := f.Call("lunarlight_plural_forms_written", f.Handle(handle), f.OutBuffer()); err != nil {
			f.Free(handle)
			return nil, err
		}
		text, err := f.TakeText()
		if err != nil {
			f.Free(handle)
			return nil, err
		}
		return &PluralForms{handle: handle, written: text}, nil
	})
	if err != nil {
		return nil, unreadable(err)
	}
	return read, nil
}

// ParsePluralForms is the value of a field, `nplurals=N; plural=EXPR;`. It
// refuses one that cannot be read with an [*UnreadableError], with the
// problem and its place.
func ParsePluralForms(value string) (*PluralForms, error) {
	return forms("lunarlight_plural_forms_parse", value)
}

// PluralFormsFromHeader is the field of a PO header, the msgstr of the
// entry with an empty msgid, and false where it has none. It refuses one
// that cannot be read, or is there twice, with an [*UnreadableError], with
// its place in the header.
func PluralFormsFromHeader(header string) (*PluralForms, bool, error) {
	read, err := forms("lunarlight_plural_forms_from_header", header)
	return read, read != nil, err
}

// Close frees the field now, rather than when it is no longer reached.
func (p *PluralForms) Close() { p.handle.Close() }

// String is the field as it is written back, with the parentheses C needs
// and no others.
func (p *PluralForms) String() string { return p.written }

// NPlurals is how many forms the language has.
func (p *PluralForms) NPlurals() (int, error) {
	count, err := native.Run(component, func(f *native.Frame) (uint32, error) {
		if _, err := f.Call("lunarlight_plural_forms_nplurals", f.Handle(p.handle), f.OutSize()); err != nil {
			return 0, err
		}
		return f.ReadSize()
	})
	return int(count), raised(err)
}

// Evaluate is the value of the expression for count. It refuses with an
// [*UnevaluableError] a count the expression has no value for.
func (p *PluralForms) Evaluate(count uint64) (uint64, error) {
	return p.EvaluateText(strconv.FormatUint(count, 10))
}

// EvaluateText is [PluralForms.Evaluate] of a count written as text, as a
// catalogue writes one. It refuses a text that is no count with an error of
// kind [lunarlight.Request].
func (p *PluralForms) EvaluateText(count string) (uint64, error) {
	value, err := native.Run(component, func(f *native.Frame) (uint64, error) {
		if _, err := f.Call("lunarlight_plural_forms_evaluate", f.Handle(p.handle), f.Text(count), f.OutBuffer()); err != nil {
			return 0, err
		}
		text, err := f.TakeText()
		if err != nil {
			return 0, err
		}
		value, err := strconv.ParseUint(text, 10, 64)
		if err != nil {
			return 0, native.Fault("the engine wrote a value that is no count")
		}
		return value, nil
	})
	return value, raised(err)
}

// Form is the form gettext takes for count: the value of the expression,
// or the first form where it has none or it is not below
// [PluralForms.NPlurals].
func (p *PluralForms) Form(count uint64) (int, error) {
	return p.FormText(strconv.FormatUint(count, 10))
}

// FormText is [PluralForms.Form] of a count written as text, as a
// catalogue writes one. It refuses a text that is no count with an error
// of kind [lunarlight.Request].
func (p *PluralForms) FormText(count string) (int, error) {
	form, err := native.Run(component, func(f *native.Frame) (uint32, error) {
		if _, err := f.Call("lunarlight_plural_forms_form", f.Handle(p.handle), f.Text(count), f.OutSize()); err != nil {
			return 0, err
		}
		return f.ReadSize()
	})
	return int(form), raised(err)
}

// Categories is how the forms go with the cardinal categories CLDR gives
// locale: `forms`, the categories of each form; `names`, the category that
// names each form, or nil; `findings`, where the field and CLDR disagree;
// and `agrees`, whether there is none. It refuses a locale that is no
// language tag with an error of kind [lunarlight.Request].
func (p *PluralForms) Categories(locale string) (map[string]any, error) {
	mapping, err := native.Run(component, func(f *native.Frame) (map[string]any, error) {
		if _, err := f.Call("lunarlight_plural_forms_categories", f.Handle(p.handle), f.Text(locale), f.OutBuffer()); err != nil {
			return nil, err
		}
		mapping := map[string]any{}
		return mapping, f.TakeJSON(&mapping)
	})
	return mapping, raised(err)
}
