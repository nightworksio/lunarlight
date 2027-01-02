package lunarlight

import (
	"errors"
	"maps"
)

// The kinds of an [*Error], the names every language shares.
const (
	// Request is the kind of what was handed over that cannot be read: no
	// engine was asked anything. A package's own types keep it from
	// happening, so it is a fault of the package, or of a value made
	// outside it.
	Request = "request"
	// Unanswered is the kind of an engine that waited for an answer nobody
	// is asked for, which is a fault of the engine's surface and never the
	// caller's.
	Unanswered = "unanswered"
	// Fault is the kind of a call that broke off inside the engine, which
	// no code of it does on purpose: a fault of the library, never the
	// caller's.
	Fault = "fault"
)

// FaultSaid is the message of an engine that broke off where it panicked,
// in every language: it quotes nothing the panic said.
const FaultSaid = "the library broke off where it panicked"

// Error is a failure the engine names by its kind: [Request],
// [Unanswered] or [Fault] where no component names it as its own, and a
// component's own kind where a package hands the engine's refusal on as it
// is. Its message names no secret it was handed.
//
// errors.Is matches an Error against [ErrRequest], [ErrUnanswered] and
// [ErrFault] by its kind alone.
type Error struct {
	kind    string
	message string
	detail  map[string]any
	said    map[string]any
}

// NewError is the failure of kind, said with message, with what else it
// says by name in detail, which may be nil. It is how this module's
// packages make one; a caller matches one with errors.Is or errors.As.
func NewError(kind, message string, detail map[string]any) *Error {
	return &Error{kind: kind, message: message, detail: maps.Clone(detail)}
}

// NewSaidError is [NewError], with what the engine's error said in no
// language as said, which is nil where it is said in words alone.
func NewSaidError(kind, message string, detail, said map[string]any) *Error {
	failed := NewError(kind, message, detail)
	failed.said = copied(said)
	return failed
}

// The errors that a failure of each kind is, to errors.Is.
var (
	ErrRequest    = &Error{kind: Request}
	ErrUnanswered = &Error{kind: Unanswered}
	ErrFault      = &Error{kind: Fault}
)

// Refusal is what every error of this module's packages is, whichever
// threw it: Kind is the name of what is wrong, the one `snake_case` name
// every language has for it, so that one handler matches on it for any
// component. [KindOf] finds it in a chain of wrapped errors.
type Refusal interface {
	error
	Kind() string
}

// KindOf is the kind of the first [Refusal] in err's chain, as errors.As
// finds it, and whether there is one.
func KindOf(err error) (string, bool) {
	var refusal Refusal
	if !errors.As(err, &refusal) {
		return "", false
	}
	return refusal.Kind(), true
}

// Kind is the name of the kind in every language.
func (e *Error) Kind() string {
	return e.kind
}

// Error is the message: what went wrong, in words.
func (e *Error) Error() string {
	if e.message == "" {
		return e.kind
	}
	return e.message
}

// Detail is what else the failure says, by name, or nil.
func (e *Error) Detail() map[string]any {
	return maps.Clone(e.detail)
}

// Said is what the engine's error said in no language, so that a caller
// may say it in a language of its own: the id of its message and its
// arguments, {"id", "arguments"}, each private argument nil. It is nil
// where the error is said in words alone.
func (e *Error) Said() map[string]any {
	return copied(e.said)
}

// copied is a copy of said, to its every map and list, so that what a
// caller does with one leaves the error's own as it was.
func copied(said map[string]any) map[string]any {
	if said == nil {
		return nil
	}
	held := make(map[string]any, len(said))
	for name, value := range said {
		held[name] = copiedValue(value)
	}
	return held
}

// copiedValue is a copy of value, a map or a list among what was said.
func copiedValue(value any) any {
	switch value := value.(type) {
	case map[string]any:
		return copied(value)
	case []any:
		list := make([]any, len(value))
		for at, item := range value {
			list[at] = copiedValue(item)
		}
		return list
	default:
		return value
	}
}

// Is answers whether target is the error of the same kind that stands for
// every failure of it, such as [ErrFault].
func (e *Error) Is(target error) bool {
	sentinel, ok := target.(*Error)
	return ok && sentinel.message == "" && sentinel.kind == e.kind
}
