package locale

import (
	"context"

	"github.com/nightworksio/lunarlight-go/internal/native"
)

// Addressing is what is known of how a language addresses its reader.
type Addressing string

// What is known: the words a language tells a formal address from an
// informal one with, that it has one way only, as English has, or nothing.
// AddressingUnknown says no list is held, and nothing of the language.
const (
	AddressingWords   Addressing = "words"
	AddressingOneWay  Addressing = "one_way"
	AddressingUnknown Addressing = "unknown"
)

// known is why an answer says less than its Addressing: it is one of the
// three, and with words the lists are there, listed, if of no word.
func (a Addressing) known(listed bool) error {
	switch a {
	case AddressingWords:
		if !listed {
			return native.Fault("the engine knows the words of a language, and lists none")
		}
		return nil
	case AddressingOneWay, AddressingUnknown:
		return nil
	default:
		return native.Fault("the engine says of an address what it cannot")
	}
}

// Address is which way a word addresses its reader.
type Address string

// The ways: with distance, as German `Sie`, and as a friend, as `du`.
const (
	Formal   Address = "formal"
	Informal Address = "informal"
)

// AddressWord is a word that addresses a reader one way, and how it is
// found in a text.
type AddressWord struct {
	// Word is the word as the engine holds it: composed (NFC), and in
	// small letters unless it is exact.
	Word string `json:"word"`

	// Exact says the word is found only as it is written, capitals and
	// all, as German `Sie` is; any other word is found in any case.
	Exact bool `json:"exact"`

	// Ambiguous says the word also means something that addresses nobody
	// this way, wherever it stands, as French `vous` speaks to several.
	Ambiguous bool `json:"ambiguous"`

	// AmbiguousAtStart says the word is ambiguous where a sentence starts:
	// its capital tells it apart, and every word has one there.
	AmbiguousAtStart bool `json:"ambiguous_at_start"`
}

// AddressWords is what is known of how a language addresses its reader,
// and with [AddressingWords] the words it does so with: nil otherwise.
type AddressWords struct {
	// Addressing is what is known.
	Addressing Addressing `json:"addressing"`

	// Formal is the words that address a reader formally.
	Formal []AddressWord `json:"formal,omitzero"`

	// Informal is the words that address a reader informally.
	Informal []AddressWord `json:"informal,omitzero"`
}

// AddressMark is a word of a text that addresses its reader, and where it
// is.
type AddressMark struct {
	// Address is which way the word addresses the reader.
	Address Address `json:"address"`

	// Word is the word as the engine holds it, which is `du` where the
	// text has `Du`.
	Word string `json:"word"`

	// Ambiguous says this may be something else than a reader addressed
	// this way: the word is ambiguous, or it is so where a sentence starts
	// and one starts here.
	Ambiguous bool `json:"ambiguous"`

	// Start is where the word starts in the text, in bytes, as a string is
	// indexed: the word is text[Start:End].
	Start int `json:"start"`

	// End is where the word ends, in bytes, itself not included.
	End int `json:"end"`
}

// AddressMarks is what is known of how a language addresses its reader,
// and with [AddressingWords] the words of a text that do so, in the order
// of the text: empty where it has none, and nil where the language has no
// words.
type AddressMarks struct {
	// Addressing is what is known.
	Addressing Addressing `json:"addressing"`

	// Marks is the words found.
	Marks []AddressMark `json:"marks,omitzero"`
}

// Addressing is what is known of how the language addresses its reader,
// and its words where it has them. The words are its language's, and its
// region's where usage differs there, as `você` is formal in `pt-PT` alone.
func (t *Tag) Addressing(ctx context.Context) (AddressWords, error) {
	words, err := native.Run(ctx, component, func(f *native.Frame) (AddressWords, error) {
		var words AddressWords
		if _, err := f.Call("lunarlight_tag_addressing", f.Handle(t.handle), f.OutBuffer()); err != nil {
			return words, err
		}
		if err := f.TakeJSON(&words); err != nil {
			return words, err
		}
		return words, words.Addressing.known(words.Formal != nil && words.Informal != nil)
	})
	return words, raised(err)
}

// AddressMarks is the words of text that address its reader, each with
// where it is and whether it is ambiguous, and nothing of what they add up
// to. A word is found whole, and the text is read as it is, so compose it
// (NFC) first. A text that is not UTF-8 is refused as a request.
func (t *Tag) AddressMarks(ctx context.Context, text string) (AddressMarks, error) {
	marks, err := native.Run(ctx, component, func(f *native.Frame) (AddressMarks, error) {
		var marks AddressMarks
		if _, err := f.Call("lunarlight_tag_address_marks", f.Handle(t.handle), f.Text(text), f.OutBuffer()); err != nil {
			return marks, err
		}
		if err := f.TakeJSON(&marks); err != nil {
			return marks, err
		}
		return marks, marks.Addressing.known(marks.Marks != nil)
	})
	return marks, raised(err)
}
