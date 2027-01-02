package hls_test

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/nightworksio/lunarlight-go/hls"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/secret"
)

// Every vector of vectors/hls/, answered through this package as the
// bridge's own runner answers it: the address a playlist was fetched from
// lent as a secret whole, and every rewrite read back.

// whole is a text held as one secret.
func whole(text string) *secret.Text {
	held := secret.TextOf(secret.Of(secret.New(text)))
	return &held
}

// options is what given is read with.
func options(given map[string]any) (hls.Options, error) {
	var read hls.Options
	if address, ok := vectors.Text(given["address"]); ok {
		read.Address = whole(address)
	}
	if listed, ok := given["imported"].([]any); ok {
		read.Imported = [][2]string{}
		for _, pair := range listed {
			named, _ := vectors.Texts(pair)
			read.Imported = append(read.Imported, [2]string{named[0], named[1]})
		}
	}
	if limits, ok := given["limits"].(map[string]any); ok {
		read.Limits = &hls.Limits{}
		for name, into := range map[string]**uint64{
			"bytes": &read.Limits.Bytes, "lines": &read.Limits.Lines, "expanded": &read.Limits.Expanded,
		} {
			if number, ok := vectors.Int(limits[name]); ok {
				bound := uint64(number)
				*into = &bound
			}
		}
	}
	return read, nil
}

// replacing is what the replace of given names for each of addresses, nil
// for one it does not name.
func replacing(addresses []map[string]any, given map[string]any) []*secret.Text {
	named := vectors.Object(given["replace"])
	replace := make([]*secret.Text, 0, len(addresses))
	for _, address := range addresses {
		var replaced *secret.Text
		if reference, ok := address["reference"].(string); ok {
			if with, ok := vectors.Text(named[reference]); ok {
				replaced = whole(with)
			}
		}
		replace = append(replace, replaced)
	}
	return replace
}

// rewritten is given rewritten, each address its replace names replaced,
// and read back: every address is where it was, and is the one it was
// replaced with.
func rewritten(data []byte, read hls.Options, given map[string]any) (any, error) {
	before, err := hls.Read(context.Background(), data, read)
	if err != nil {
		return nil, err
	}
	replace := replacing(before.Addresses, given)
	written, err := hls.Rewrite(context.Background(), data, read, replace)
	if err != nil {
		return nil, err
	}
	after, err := hls.Read(context.Background(), []byte(written), read)
	if err != nil {
		return nil, err
	}
	if len(after.Addresses) != len(before.Addresses) {
		return nil, errors.New("a rewrite reads back as another number of addresses")
	}
	for at, was := range before.Addresses {
		now, expected := after.Addresses[at], was["written"]
		if replace[at] != nil {
			expected = replace[at].Expose()
		}
		if now["written"] != expected || now["role"] != was["role"] {
			return nil, fmt.Errorf("address %d reads back as %v", at, now["written"])
		}
	}
	return written, nil
}

// every is every address of given, and its text with each its replace names
// replaced.
func every(data []byte, read hls.Options, given map[string]any) (any, error) {
	found, err := hls.Every(context.Background(), data, read)
	if err != nil {
		return nil, err
	}
	written, err := hls.RewriteEvery(context.Background(), data, read, replacing(found, given))
	if err != nil {
		return nil, err
	}
	return map[string]any{"addresses": found, "written": written}, nil
}

// answer is the answer this package gives given, in the shape of its
// expect.
func answer(name string, given map[string]any) (any, error) {
	kind := strings.Split(name, "/")[0]
	if kind == "value" {
		written, _ := vectors.Text(given["value"])
		value, ok, err := hls.Value(context.Background(), written)
		if !ok {
			return nil, err
		}
		return value, err
	}
	data, ok := vectors.Body(given, "playlist")
	if !ok {
		return nil, errors.New("the case writes no playlist")
	}
	read, err := options(given)
	if err != nil {
		return nil, err
	}
	switch kind {
	case "read":
		return hls.Read(context.Background(), data, read)
	case "rewrite":
		return rewritten(data, read, given)
	case "every":
		return every(data, read, given)
	default:
		return nil, fmt.Errorf("%s is no kind of case of hls", kind)
	}
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	vectors.AnswerEvery(t, vectors.Read(t, "hls"), func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "hls", one.Name)
		if err != nil {
			return nil, nil, err
		}
		answered, err := answer(one.Name, given)
		var refused *hls.Error
		if errors.As(err, &refused) {
			return expected, map[string]any{"error": refused.Kind()}, nil
		}
		return expected, map[string]any{"ok": answered}, err
	})
}
