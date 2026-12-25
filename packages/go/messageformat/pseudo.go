package messageformat

import (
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

// PseudoRefusedError is options of a [Pseudo] past their bounds, or a
// message it would write too long: `share_out_of_bounds`,
// `bracket_too_long`, `bracket_character` or `pseudo_too_long`.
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
func NewPseudo(accents bool, share int, opening, closing string) (*Pseudo, error) {
	return pseudoOf(map[string]any{"accents": accents, "share": share, "open": opening, "close": closing})
}

// PseudoPreset is the options the preset name names: `accented`,
// `bracketed` or `expanded`. It refuses another name with an error of kind
// [lunarlight.Request].
func PseudoPreset(name string) (*Pseudo, error) {
	return pseudoOf(map[string]any{"preset": name})
}

// pseudoOf holds options once the engine has written the empty message
// with them, so every [Pseudo] holds options a message is written with.
func pseudoOf(options map[string]any) (*Pseudo, error) {
	pseudo := &Pseudo{options: options}
	if _, err := pseudo.Write("", MF2); err != nil {
		return nil, err
	}
	return pseudo, nil
}

// Write is text, a message in syntax, written as a pseudo-localised message
// in the same syntax. It refuses a message that has something wrong with it
// with an [*UnreadableError] that lists every problem, another syntax with
// an error of kind [lunarlight.Request], and a message that would be
// written longer than one that is read with a [*PseudoRefusedError].
func (p *Pseudo) Write(text string, syntax Syntax) (string, error) {
	written, err := native.Run(component, func(f *native.Frame) (string, error) {
		if _, err := f.Call("lunarlight_messageformat_pseudo", f.Text(text), f.Text(string(syntax)), f.JSON(p.options), f.OutBuffer()); err != nil {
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
	case "share_out_of_bounds", "bracket_too_long", "bracket_character", "pseudo_too_long":
		return &PseudoRefusedError{said: said}
	default:
		return unreadable(err)
	}
}
