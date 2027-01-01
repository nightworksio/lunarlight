package native

import (
	"fmt"
	"time"
)

// What a package asks of the engine is most often one call and the one
// answer it writes. Each of these makes the call name with args, and hands
// over what it answered, or why it could not: a package reads no answer of
// a call that failed, and judges none that a sound engine never gives.

// Do is a call that answers nothing, made before the one that is asked for:
// where it fails, the next [Frame.Call] answers why, and calls nothing.
func (f *Frame) Do(name string, args ...Arg) {
	if _, err := f.Call(name, args...); err != nil {
		f.fail(err)
	}
}

// Made is the handle the call makes, freed by the library's function free:
// nil where it makes none.
func (f *Frame) Made(name, free string, args ...Arg) (*Handle, error) {
	if _, err := f.Call(name, append(args, f.OutHandle())...); err != nil {
		return nil, err
	}
	return f.Handed(free), nil
}

// BytesOf is the bytes the call writes, which are there.
func (f *Frame) BytesOf(name string, args ...Arg) ([]byte, error) {
	if _, err := f.Call(name, append(args, f.OutBuffer())...); err != nil {
		return nil, err
	}
	return f.TakeWhole()
}

// TextOf is the text the call writes, which is there.
func (f *Frame) TextOf(name string, args ...Arg) (string, error) {
	written, err := f.BytesOf(name, args...)
	return string(written), err
}

// OptionalOf is the text the call writes, and whether it writes one.
func (f *Frame) OptionalOf(name string, args ...Arg) (string, bool, error) {
	_, err := f.Call(name, append(args, f.OutBuffer())...)
	var written []byte
	if err == nil {
		written, err = f.TakeBuffer()
	}
	return string(written), written != nil, err
}

// StrOf is the text the call names, which the library keeps.
func (f *Frame) StrOf(name string, args ...Arg) (string, error) {
	if _, err := f.Call(name, append(args, f.OutStr())...); err != nil {
		return "", err
	}
	return f.str(slotStr)
}

// U8Of is the number of eight bits the call answers.
func (f *Frame) U8Of(name string, args ...Arg) (uint8, error) {
	if _, err := f.Call(name, append(args, f.OutBool())...); err != nil {
		return 0, err
	}
	return f.flag(), nil
}

// BoolOf is the flag the call answers.
func (f *Frame) BoolOf(name string, args ...Arg) (bool, error) {
	flag, err := f.U8Of(name, args...)
	return flag != 0, err
}

// Flag is the flag the last call wrote where [Frame.OutBool] points, for one
// that answers more beside it.
func (f *Frame) Flag() bool { return f.flag() != 0 }

// SizeOf is the usize the call answers.
func (f *Frame) SizeOf(name string, args ...Arg) (uint32, error) {
	if _, err := f.Call(name, append(args, f.OutSize())...); err != nil {
		return 0, err
	}
	return f.slot(slotSize), nil
}

// JSONOf is the JSON the call writes, read into a T.
func JSONOf[T any](f *Frame, name string, args ...Arg) (T, error) {
	var read T
	_, err := f.Call(name, append(args, f.OutBuffer())...)
	if err == nil {
		err = f.TakeJSON(&read)
	}
	return read, err
}

// JSONAsking is [JSONOf] of a call that asks the host, each question
// answered by ask.
func JSONAsking[T any](f *Frame, ask func(question []byte) ([]byte, error), name string, args ...Arg) (T, error) {
	var read T
	out := f.OutBuffer()
	status, err := f.Call(name, append(args, out, f.OutTask())...)
	if err == nil {
		_, err = f.Asked(status, out, ask)
	}
	if err == nil {
		err = f.TakeJSON(&read)
	}
	return read, err
}

// Answering is the host that answers a question, read into a Q, with what
// answer makes of it, written as JSON.
func Answering[Q any](answer func(asked Q) (any, error)) func(question []byte) ([]byte, error) {
	return func(question []byte) ([]byte, error) {
		var asked Q
		if err := Unmarshal(question, &asked); err != nil {
			return nil, err
		}
		answered, err := answer(asked)
		if err != nil {
			return nil, err
		}
		return Marshal(answered)
	}
}

// AnsweringPort is [Answering] of what the engine asks of port's call, and
// of nothing else: a question of another is a fault, and answer is not
// asked it.
func AnsweringPort[Q any](port, call string, answer func(asked Q) (any, error)) func(question []byte) ([]byte, error) {
	answering := Answering(answer)
	return func(question []byte) ([]byte, error) {
		var asked struct {
			Port string `json:"port"`
			Call string `json:"call"`
		}
		err := Unmarshal(question, &asked)
		if err == nil && (asked.Port != port || asked.Call != call) {
			err = fault("the engine asked the " + port + " what it does not answer")
		}
		if err != nil {
			return nil, err
		}
		return answering(question)
	}
}

// At is the one of listed the engine names by its place, such as a secret
// among those that were handed over: a place past them is a fault.
func At[T any](listed []T, place int) (T, error) {
	if place < 0 || place >= len(listed) {
		var none T
		return none, fault(fmt.Sprintf("the engine named the place %d of %d", place, len(listed)))
	}
	return listed[place], nil
}

// AllAt is each one of listed the engine names by its place, in the order of
// places.
func AllAt[T any](listed []T, places []int) ([]T, error) {
	named := make([]T, 0, len(places))
	for _, place := range places {
		one, err := At(listed, place)
		if err != nil {
			return nil, err
		}
		named = append(named, one)
	}
	return named, nil
}

// Sized is listed, where it holds one for each of count, such as the texts
// the engine was handed: another number is a fault.
func Sized[T any](listed []T, count int) ([]T, error) {
	if len(listed) != count {
		return nil, fault(fmt.Sprintf("the engine answered %d where it was to answer %d", len(listed), count))
	}
	return listed, nil
}

// Instant is the instant the engine wrote as written, in RFC 3339: another
// text is a fault.
func Instant(written string) (time.Time, error) {
	read, err := time.Parse(time.RFC3339Nano, written)
	if err != nil {
		return time.Time{}, fault("the engine wrote an instant that is not RFC 3339")
	}
	return read, nil
}
