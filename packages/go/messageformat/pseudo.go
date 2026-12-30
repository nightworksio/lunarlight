package messageformat

import (
	"context"
	"errors"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// The bounds of what a [Pseudo] is made with.
const (
	// PseudoMostShare is the most a text is lengthened by, in 100.
	PseudoMostShare = 200
	// PseudoMostBracketBytes is the longest bracket, in bytes of UTF-8.
	PseudoMostBracketBytes = 16
)

// PseudoRefusedError is options of a [Pseudo] past their bounds, a message
// it would write too long, or a range to keep out of its place:
// `share_out_of_bounds`, `bracket_too_long`, `bracket_character`,
// `pseudo_too_long` or `keep_out_of_place`.
type PseudoRefusedError struct {
	said *lunarlight.Error
}

// Kind is the name the refusal has in every language.
func (e *PseudoRefusedError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *PseudoRefusedError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *PseudoRefusedError) Unwrap() error { return e.said }

// Pseudo is how a message is written as a pseudo-localised one of the same
// syntax: its letters accented, each text lengthened by a share in 100, and
// all it says in brackets.
type Pseudo struct {
	// options is the options, as the engine reads them.
	options map[string]any
}

// NewPseudo is options of the caller's own: whether letters are accented,
// the share in 100 each text is lengthened by, and what is written before
// and after all a message says. It refuses a share or a bracket past its
// bounds with a [*PseudoRefusedError].
func NewPseudo(ctx context.Context, accents bool, share int, opening, closing string) (*Pseudo, error) {
	return pseudoOf(ctx, map[string]any{"accents": accents, "share": share, "open": opening, "close": closing})
}

// PseudoPreset is the options the preset name names: `accented`,
// `bracketed` or `expanded`. It refuses another name with an error of kind
// [lunarlight.Request].
func PseudoPreset(ctx context.Context, name string) (*Pseudo, error) {
	return pseudoOf(ctx, map[string]any{"preset": name})
}

// pseudoOf holds options once the engine has written the empty message
// with them, so every [Pseudo] holds options a message is written with.
func pseudoOf(ctx context.Context, options map[string]any) (*Pseudo, error) {
	pseudo := &Pseudo{options: options}
	if _, err := pseudo.Write(ctx, "", MF2); err != nil {
		return nil, err
	}
	return pseudo, nil
}

// Write is text, a message in syntax, written as a pseudo-localised message
// in the same syntax. It refuses a message that has something wrong with it
// with an [*UnreadableError] that lists every problem, another syntax with
// an error of kind [lunarlight.Request], and a message that would be
// written longer than one that is read with a [*PseudoRefusedError].
func (p *Pseudo) Write(ctx context.Context, text string, syntax Syntax) (string, error) {
	return pseudoWritten(ctx, func(f *native.Frame) (native.Status, error) {
		return f.Call("lunarlight_messageformat_pseudo", f.Text(text), f.Text(string(syntax)), f.JSON(p.options), f.OutBuffer())
	})
}

// Laravel is text, a plain message of Laravel, written as a
// pseudo-localised one: each segment by itself, and the condition it begins
// with, the `|` between two and every `:name` as they are. It refuses a
// message that is, or would be written, longer than one that is read with a
// [*PseudoRefusedError].
func (p *Pseudo) Laravel(ctx context.Context, text string) (string, error) {
	return pseudoWritten(ctx, func(f *native.Frame) (native.Status, error) {
		return f.Call("lunarlight_messageformat_pseudo_laravel", f.Text(text), f.JSON(p.options), f.OutBuffer())
	})
}

// Keeping is text, in a syntax of the caller's own, written as a
// pseudo-localised one around the ranges of its bytes to keep: each the
// first byte and the one after the last, as [regexp.Regexp.FindAllStringIndex]
// tells where a placeholder is. It refuses a range out of order, past the
// end or within a character, and a text that is, or would be written, longer
// than a message that is read, with a [*PseudoRefusedError].
func (p *Pseudo) Keeping(ctx context.Context, text string, keep [][2]int) (string, error) {
	if keep == nil {
		keep = [][2]int{}
	}
	return pseudoWritten(ctx, func(f *native.Frame) (native.Status, error) {
		return f.Call("lunarlight_messageformat_pseudo_keeping", f.Text(text), f.JSON(keep), f.JSON(p.options), f.OutBuffer())
	})
}

// WriteKeeping is text, a message in syntax, written as [Pseudo.Write]
// writes it, but for what of its texts is in the ranges of its bytes to
// keep, as [Pseudo.Keeping] takes them: that is written as it is, with the
// escapes of the syntax, and is not lengthened for. A character is in a
// range by the byte the source writes it at. It refuses what Write
// refuses, and once the message is read a range out of its place, with a
// [*PseudoRefusedError].
func (p *Pseudo) WriteKeeping(ctx context.Context, text string, syntax Syntax, keep [][2]int) (string, error) {
	if keep == nil {
		keep = [][2]int{}
	}
	return pseudoWritten(ctx, func(f *native.Frame) (native.Status, error) {
		return f.Call("lunarlight_messageformat_pseudo_write_keeping", f.Text(text), f.Text(string(syntax)), f.JSON(keep), f.JSON(p.options), f.OutBuffer())
	})
}

// LaravelKeeping is text, a plain message of Laravel, written as
// [Pseudo.Laravel] writes it, but for what is in the ranges of its bytes to
// keep, as [Pseudo.Keeping] takes them: that is written as it is, and is
// not lengthened for. It refuses a message that is too long, and then a
// range out of its place, or one that would be written too long, with a
// [*PseudoRefusedError].
func (p *Pseudo) LaravelKeeping(ctx context.Context, text string, keep [][2]int) (string, error) {
	if keep == nil {
		keep = [][2]int{}
	}
	return pseudoWritten(ctx, func(f *native.Frame) (native.Status, error) {
		return f.Call("lunarlight_messageformat_pseudo_laravel_keeping", f.Text(text), f.JSON(keep), f.JSON(p.options), f.OutBuffer())
	})
}

// pseudoWritten is the text a call of the engine writes, or its refusal as
// a [Pseudo] tells it.
func pseudoWritten(ctx context.Context, call func(f *native.Frame) (native.Status, error)) (string, error) {
	written, err := native.Run(ctx, component, func(f *native.Frame) (string, error) {
		if _, err := call(f); err != nil {
			return "", err
		}
		return f.TakeText()
	})
	if err != nil {
		return "", pseudoRefused(err)
	}
	return written, nil
}

// pseudoRefused is a refusal of one of its kinds as a
// [*PseudoRefusedError], and any other as a message that is parsed tells
// it.
func pseudoRefused(err error) error {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return err
	}
	switch said.Kind() {
	case "share_out_of_bounds", "bracket_too_long", "bracket_character", "pseudo_too_long", "keep_out_of_place":
		return &PseudoRefusedError{said: said}
	default:
		return unreadable(err)
	}
}
