package http

import (
	"context"
	"encoding/json"
	"errors"
	"strconv"
	"strings"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/native"
)

// component is the name the engine carries this package's engine by.
const component = "http"

// MostRanges is the most ranges one Range is read or written with.
const MostRanges = 100

// shape is which of the three a range is.
type shape uint8

const (
	// spanned is from a first byte to a last, both among them.
	spanned shape = iota
	// opened is every byte from a first on.
	opened
	// suffixed is the last so many bytes.
	suffixed
)

// ByteRange is a range of bytes a request asks for, each counted from 0:
// from a first byte to a last ([Span]), every byte from a first on
// ([From]), or the last so many ([Suffix]). The zero ByteRange is the
// first byte alone.
type ByteRange struct {
	first, last, suffix uint64
	shape               shape
}

// Span is the bytes from first to last, both among them.
func Span(first, last uint64) ByteRange {
	return ByteRange{first: first, last: last, shape: spanned}
}

// From is every byte from first on.
func From(first uint64) ByteRange {
	return ByteRange{first: first, shape: opened}
}

// Suffix is the last length bytes.
func Suffix(length uint64) ByteRange {
	return ByteRange{suffix: length, shape: suffixed}
}

// First is the range's first byte, and false for a suffix, which has none.
func (r ByteRange) First() (uint64, bool) {
	return r.first, r.shape != suffixed
}

// Last is the range's last byte, and false where it names none.
func (r ByteRange) Last() (uint64, bool) {
	return r.last, r.shape == spanned
}

// SuffixLength is how many bytes a suffix asks for, and false for a range
// that is no suffix.
func (r ByteRange) SuffixLength() (uint64, bool) {
	return r.suffix, r.shape == suffixed
}

// String is the range as a Range writes it: `0-99`, `100-` or `-500`.
func (r ByteRange) String() string {
	switch r.shape {
	case suffixed:
		return "-" + strconv.FormatUint(r.suffix, 10)
	case opened:
		return strconv.FormatUint(r.first, 10) + "-"
	default:
		return strconv.FormatUint(r.first, 10) + "-" + strconv.FormatUint(r.last, 10)
	}
}

// written is the range as the engine reads it, each byte its digits.
func (r ByteRange) written() map[string]string {
	switch r.shape {
	case suffixed:
		return map[string]string{"suffix": strconv.FormatUint(r.suffix, 10)}
	case opened:
		return map[string]string{"first": strconv.FormatUint(r.first, 10)}
	default:
		return map[string]string{"first": strconv.FormatUint(r.first, 10), "last": strconv.FormatUint(r.last, 10)}
	}
}

// RangeError is a Range or a Content-Range that cannot be read, by the
// field's kind: `unit`, `malformed`, `number`, `backwards`, `too_many` or
// `beyond`, and the byte it is at.
type RangeError struct {
	said *lunarlight.Error
	at   uint64
}

// Kind is why the field cannot be read, in every language.
func (e *RangeError) Kind() string { return e.said.Kind() }

// At is the byte of the field the reading stopped at.
func (e *RangeError) At() uint64 { return e.at }

// Error is the message.
func (e *RangeError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *RangeError) Unwrap() error { return e.said }

// PartError is what came back that is not what was asked for, by its
// kind: `partial`, `whole`, `unsatisfiable`, `status`, `content_range` or
// `other_part`. None of its body is to be used as the part.
type PartError struct {
	said *lunarlight.Error
}

// Kind is why what came back is not what was asked for, in every language.
func (e *PartError) Kind() string { return e.said.Kind() }

// Error is the message.
func (e *PartError) Error() string { return e.said.Error() }

// Unwrap is the engine's failure the error is read from.
func (e *PartError) Unwrap() error { return e.said }

// own is the engine's failure err is, where it is one of the component's
// own kinds: neither a request that could not be read nor a fault, which
// every package answers as they are.
func own(err error) (*lunarlight.Error, bool) {
	var said *lunarlight.Error
	if !errors.As(err, &said) {
		return nil, false
	}
	switch said.Kind() {
	case lunarlight.Request, lunarlight.Unanswered, lunarlight.Fault:
		return nil, false
	default:
		return said, true
	}
}

// unread is a field the engine cannot read as a [*RangeError].
func unread(err error) error {
	said, ok := own(err)
	if !ok {
		return err
	}
	at, _ := said.Detail()["at"].(json.Number)
	place, _ := strconv.ParseUint(at.String(), 10, 64)
	return &RangeError{said: said, at: place}
}

// called is the JSON text the engine's function name answers request, a
// text lent as its bytes.
func called(ctx context.Context, name, request string) ([]byte, error) {
	return native.Run(ctx, component, func(f *native.Frame) ([]byte, error) {
		if _, err := f.Call(name, f.Text(request), f.OutBuffer()); err != nil {
			return nil, err
		}
		return f.TakeBuffer()
	})
}

// number is the whole number digits writes, or none.
func number(digits *string) (uint64, bool, error) {
	if digits == nil {
		return 0, false, nil
	}
	read, err := strconv.ParseUint(*digits, 10, 64)
	if err != nil {
		return 0, false, native.Fault("the engine wrote a byte that is no whole number of 64 bits")
	}
	return read, true, nil
}

// WriteRange is the value of a Range that asks for ranges: `bytes=0-99,
// 200-`. It refuses with an error of kind [lunarlight.Request] none, more
// than [MostRanges], a range that ends before it starts, and the last 0
// bytes, which asks for nothing.
func WriteRange(ctx context.Context, ranges []ByteRange) (string, error) {
	written := make([]map[string]string, 0, len(ranges))
	for _, asked := range ranges {
		written = append(written, asked.written())
	}
	given, err := native.Marshal(written)
	if err != nil {
		return "", err
	}
	answer, err := called(ctx, "lunarlight_http_write_range", string(given))
	return string(answer), unread(err)
}

// RangeRead is the ranges a Range asks for, in order, and the value as
// every language writes it.
type RangeRead struct {
	Ranges  []ByteRange
	Written string
}

// ReadRange is the ranges the value field of a Range asks for. It refuses a
// field that cannot be read with a [*RangeError].
func ReadRange(ctx context.Context, field string) (RangeRead, error) {
	answer, err := called(ctx, "lunarlight_http_read_range", field)
	if err != nil {
		return RangeRead{}, unread(err)
	}
	var read rangesRead
	if err := native.Unmarshal(answer, &read); err != nil {
		return RangeRead{}, err
	}
	ranges := make([]ByteRange, 0, len(read.Ranges))
	for _, one := range read.Ranges {
		made, err := ranged(one.First, one.Last, one.Suffix)
		if err != nil {
			return RangeRead{}, err
		}
		ranges = append(ranges, made)
	}
	return RangeRead{Ranges: ranges, Written: read.Written}, nil
}

// boundsRead is a range as the engine writes it, each byte its digits or
// null.
type boundsRead struct {
	First  *string `json:"first"`
	Last   *string `json:"last"`
	Suffix *string `json:"suffix"`
}

// rangesRead is a Range as the engine reads it.
type rangesRead struct {
	Ranges  []boundsRead `json:"ranges"`
	Written string       `json:"written"`
}

// ranged is the range the engine read as its three bytes, each null where
// the range has none: a last byte that cannot be read is not taken for a
// range that has no end.
func ranged(first, last, suffix *string) (ByteRange, error) {
	from, hasFirst, err := number(first)
	if err != nil {
		return ByteRange{}, err
	}
	to, hasLast, err := number(last)
	if err != nil {
		return ByteRange{}, err
	}
	length, hasSuffix, err := number(suffix)
	if err != nil {
		return ByteRange{}, err
	}
	switch {
	case hasFirst && hasLast && !hasSuffix && from <= to:
		return Span(from, to), nil
	case hasFirst && !hasLast && !hasSuffix:
		return From(from), nil
	case !hasFirst && !hasLast && hasSuffix:
		return Suffix(length), nil
	default:
		return ByteRange{}, native.Fault("the engine read a range that is none")
	}
}

// ContentRange is what a Content-Range says: the part an answer holds of a
// whole, none in a 416, and the whole's length where it is known.
type ContentRange struct {
	// First and Last are the part's first byte and its last, both among
	// it, where HasPart.
	First, Last uint64
	HasPart     bool
	// Complete is the whole's length, where HasComplete.
	Complete    uint64
	HasComplete bool
	// Written is the value as every language writes it.
	Written string
}

// contentRead is a Content-Range as the engine writes it.
type contentRead struct {
	First    *string `json:"first"`
	Last     *string `json:"last"`
	Complete *string `json:"complete"`
	Written  string  `json:"written"`
}

// content is what the engine read.
func content(read contentRead) (ContentRange, error) {
	first, hasFirst, err := number(read.First)
	if err != nil {
		return ContentRange{}, err
	}
	last, hasLast, err := number(read.Last)
	if err != nil {
		return ContentRange{}, err
	}
	if hasFirst != hasLast {
		return ContentRange{}, native.Fault("the engine read a part with one end")
	}
	complete, hasComplete, err := number(read.Complete)
	if err != nil {
		return ContentRange{}, err
	}
	return ContentRange{
		First: first, Last: last, HasPart: hasFirst,
		Complete: complete, HasComplete: hasComplete, Written: read.Written,
	}, nil
}

// ReadContentRange is the value field of a Content-Range, read. It refuses
// a field that cannot be read with a [*RangeError].
func ReadContentRange(ctx context.Context, field string) (ContentRange, error) {
	answer, err := called(ctx, "lunarlight_http_read_content_range", field)
	if err != nil {
		return ContentRange{}, unread(err)
	}
	var read contentRead
	if err := native.Unmarshal(answer, &read); err != nil {
		return ContentRange{}, err
	}
	return content(read)
}

// Header is one field of a request or an answer: its name, in any case,
// and its value.
type Header struct {
	Name, Value string
}

// named is the fields of headers named name, in any case: the one the
// engine reads, and none that may hold a credential.
func named(name string, headers []Header) [][2]string {
	kept := [][2]string{}
	for _, one := range headers {
		if strings.EqualFold(one.Name, name) {
			kept = append(kept, [2]string{one.Name, one.Value})
		}
	}
	return kept
}

// Part is the bytes a server answers of a whole: from First to Last,
// Length of them.
type Part struct {
	First, Last, Length uint64
}

// RangeAnswer is how a server answers a request: its status, 200, 206 or
// 416; the Content-Range it is answered with, empty where it has none; and
// the part it answers, nil for the whole and for none in a 416.
type RangeAnswer struct {
	Status       uint16
	ContentRange string
	Part         *Part
}

// partRead is a part as the engine writes it, each byte its digits.
type partRead struct {
	First  string `json:"first"`
	Last   string `json:"last"`
	Length string `json:"length"`
}

// answerRead is an answer as the engine writes it.
type answerRead struct {
	Status       uint16    `json:"status"`
	ContentRange *string   `json:"content_range"`
	Part         *partRead `json:"part"`
}

// AnswerRange is how a server answers a request of method and headers for
// a whole of length bytes: a range is answered for GET alone, and the
// whole otherwise, or where the Range cannot be read. An If-Range is the
// caller's to weigh first.
func AnswerRange(ctx context.Context, method string, headers []Header, length uint64) (RangeAnswer, error) {
	request := map[string]any{
		"method": method, "headers": named("range", headers), "length": strconv.FormatUint(length, 10),
	}
	given, err := native.Marshal(request)
	if err != nil {
		return RangeAnswer{}, err
	}
	answer, err := called(ctx, "lunarlight_http_answer_range", string(given))
	if err != nil {
		return RangeAnswer{}, err
	}
	var read answerRead
	if err := native.Unmarshal(answer, &read); err != nil {
		return RangeAnswer{}, err
	}
	answered := RangeAnswer{Status: read.Status}
	if read.ContentRange != nil {
		answered.ContentRange = *read.ContentRange
	}
	if read.Part != nil {
		first, _, err := number(&read.Part.First)
		if err != nil {
			return RangeAnswer{}, err
		}
		last, _, err := number(&read.Part.Last)
		if err != nil {
			return RangeAnswer{}, err
		}
		length, _, err := number(&read.Part.Length)
		if err != nil {
			return RangeAnswer{}, err
		}
		answered.Part = &Part{First: first, Last: last, Length: length}
	}
	return answered, nil
}

// ReceivedRange holds an answer of status and headers to what was asked:
// the part it is, or nil for the whole, which is asked for by asking for no
// range, with asked nil. Only its Content-Range is handed to the engine.
// It refuses what is not what was asked for with a [*PartError], whatever
// its body, and a range no Range reads with an error of kind
// [lunarlight.Request].
func ReceivedRange(ctx context.Context, asked *ByteRange, status uint16, headers []Header) (*ContentRange, error) {
	var sent any
	if asked != nil {
		sent = "bytes=" + asked.String()
	}
	came := map[string]any{"asked": sent, "status": status, "headers": named("content-range", headers)}
	given, err := native.Marshal(came)
	if err != nil {
		return nil, err
	}
	answer, err := called(ctx, "lunarlight_http_received_range", string(given))
	if err != nil {
		if said, ok := own(err); ok {
			return nil, &PartError{said: said}
		}
		return nil, err
	}
	if string(answer) == `"whole"` {
		return nil, nil
	}
	var read contentRead
	if err := native.Unmarshal(answer, &read); err != nil {
		return nil, err
	}
	part, err := content(read)
	if err != nil {
		return nil, err
	}
	return &part, nil
}
