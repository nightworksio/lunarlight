package http_test

import (
	"context"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/http"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
)

// Every byte range of vectors/http/, range/, answered through this package
// as the bridge's own runner answers it: each position and length a vector
// writes as its decimal digits.

// digits is number as a vector writes it, or null where there is none.
func digits(number uint64, has bool) any {
	if !has {
		return nil
	}
	return strconv.FormatUint(number, 10)
}

// content is a Content-Range as a vector writes it.
func content(read http.ContentRange) map[string]any {
	return map[string]any{
		"first":    digits(read.First, read.HasPart),
		"last":     digits(read.Last, read.HasPart),
		"complete": digits(read.Complete, read.HasComplete),
		"written":  read.Written,
	}
}

// refused is a field that cannot be read, as a vector writes it.
func refused(err error) (any, error) {
	var unread *http.RangeError
	if errors.As(err, &unread) {
		return map[string]any{"error": unread.Kind(), "at": unread.At()}, nil
	}
	return nil, err
}

// read is a Range read, and written again from the ranges it was read as.
func read(field string) (any, error) {
	found, err := http.ReadRange(context.Background(), field)
	if err != nil {
		return refused(err)
	}
	// A suffix of no bytes is read, as a server may be sent one, and never
	// written, as it asks for nothing.
	if field != "bytes=-0" {
		again, err := http.WriteRange(context.Background(), found.Ranges)
		if err != nil || again != found.Written {
			return nil, fmt.Errorf("%v written again as %q: %v", found.Ranges, again, err)
		}
	}
	ranges := make([]any, 0, len(found.Ranges))
	for _, one := range found.Ranges {
		first, hasFirst := one.First()
		last, hasLast := one.Last()
		suffix, hasSuffix := one.SuffixLength()
		ranges = append(ranges, map[string]any{
			"first": digits(first, hasFirst), "last": digits(last, hasLast), "suffix": digits(suffix, hasSuffix),
		})
	}
	return map[string]any{"ok": map[string]any{"ranges": ranges, "written": found.Written}}, nil
}

// headers is the fields a vector writes, each a name and a value.
func headers(given map[string]any) []lunarlight.Header {
	listed, _ := given["headers"].([]any)
	fields := make([]lunarlight.Header, 0, len(listed))
	for _, one := range listed {
		pair, _ := vectors.Texts(one)
		fields = append(fields, lunarlight.Header{Name: pair[0], Value: pair[1]})
	}
	return fields
}

// answer is the answer this package gives given, in the shape of its
// expect.
func answer(name string, given map[string]any) (any, error) {
	field, _ := vectors.Text(given["field"])
	switch kind := strings.Split(name, "/")[1]; kind {
	case "read":
		return read(field)
	case "content":
		found, err := http.ReadContentRange(context.Background(), field)
		if err != nil {
			return refused(err)
		}
		return map[string]any{"ok": content(found)}, nil
	case "answer":
		method, _ := vectors.Text(given["method"])
		written, _ := vectors.Text(given["length"])
		length, err := strconv.ParseUint(written, 10, 64)
		if err != nil {
			return nil, err
		}
		answered, err := http.AnswerRange(context.Background(), method, headers(given), length)
		if err != nil {
			return nil, err
		}
		var contentRange any
		if answered.ContentRange != "" {
			contentRange = answered.ContentRange
		}
		var part any
		if answered.Part != nil {
			part = map[string]any{
				"first":  digits(answered.Part.First, true),
				"last":   digits(answered.Part.Last, true),
				"length": digits(answered.Part.Length, true),
			}
		}
		return map[string]any{"ok": map[string]any{"status": answered.Status, "content_range": contentRange, "part": part}}, nil
	case "received":
		var asked *http.ByteRange
		if sent, ok := vectors.Text(given["asked"]); ok {
			found, err := http.ReadRange(context.Background(), "bytes="+sent)
			if err != nil {
				return nil, err
			}
			asked = &found.Ranges[0]
		}
		status, _ := vectors.Int(given["status"])
		came, err := http.ReceivedRange(context.Background(), asked, uint16(status), headers(given))
		var wrong *http.PartError
		if errors.As(err, &wrong) {
			return map[string]any{"error": wrong.Kind()}, nil
		}
		if err != nil {
			return nil, err
		}
		if came == nil {
			return map[string]any{"ok": "whole"}, nil
		}
		return map[string]any{"ok": content(*came)}, nil
	default:
		return nil, fmt.Errorf("%s is no kind of case of a byte range", kind)
	}
}

func TestEveryRangeVectorIsAnsweredAsItExpects(t *testing.T) {
	var ranges []vectors.Case
	for _, one := range vectors.Read(t, "http") {
		if strings.HasPrefix(one.Name, "range/") {
			ranges = append(ranges, one)
		}
	}
	vectors.AnswerEvery(t, ranges, func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "http", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		return expected, answered, err
	})
}
