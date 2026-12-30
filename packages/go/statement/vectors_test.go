package statement_test

import (
	"context"
	"errors"
	"fmt"
	"path"
	"strings"
	"testing"

	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/internal/vectors"
	"github.com/nightworksio/lunarlight-go/statement"
)

// Every vector of vectors/statement/, answered through this package as the
// bridge's own runner answers it. A vector's input names the file it reads
// beside it.

// written is the options of given as JSON: a year left out is the year 0,
// as the crate's runner reads it.
func written(given map[string]any) ([]byte, error) {
	options := map[string]any{"year": 0}
	for _, name := range []string{"year", "format", "limits"} {
		if held, ok := given[name]; ok {
			options[name] = held
		}
	}
	return vectors.Marshal(options)
}

// options is the options of given, through the typed constructor where
// they are of its types, and as JSON otherwise.
func options(given map[string]any) (statement.Options, error) {
	year, okYear := vectors.Int(given["year"])
	format, okFormat := given["format"].(string)
	limits := statement.Limits{}
	typed := okYear && (okFormat || given["format"] == nil)
	held, _ := given["limits"].(map[string]any)
	for name, limit := range held {
		count, ok := vectors.Int(limit)
		typed = typed && ok && count >= 0
		limits[name] = uint64(count)
	}
	if !typed {
		text, err := written(given)
		if err != nil {
			return statement.Options{}, err
		}
		return statement.OptionsFromJSON(context.Background(), text)
	}
	if given["limits"] == nil {
		limits = nil
	}
	return statement.NewOptions(context.Background(), int(year), limits, format)
}

// answer is the answer this package gives given about data, in the shape of
// its expect.
func answer(given map[string]any, data []byte) (any, error) {
	op, _ := given["op"].(string)
	switch op {
	case "detect":
		name, found, err := statement.Detect(context.Background(), data)
		if !found {
			return map[string]any{"ok": nil}, err
		}
		return map[string]any{"ok": name}, err
	case "options":
		// The options alone: what they are refused with, or nothing where
		// they are taken and the file is what fails.
		text, err := written(given)
		if err != nil {
			return nil, err
		}
		_, err = statement.OptionsFromJSON(context.Background(), text)
		if errors.Is(err, lunarlight.ErrRequest) {
			return map[string]any{"ok": err.Error()}, nil
		}
		return map[string]any{"ok": nil}, err
	}
	held, err := options(given)
	if err != nil {
		return nil, err
	}
	read, err := statement.Read(context.Background(), data, held)
	var unreadable *statement.UnreadableError
	if errors.As(err, &unreadable) {
		return map[string]any{"error": unreadable.Kind()}, nil
	}
	if err != nil {
		return nil, err
	}
	if format, ok := given["format"].(string); ok {
		detected, _, err := statement.Detect(context.Background(), data)
		if read.Format != format || detected != format || err != nil {
			return nil, fmt.Errorf("read as %s and detected as %s, not %s", read.Format, detected, format)
		}
	}
	if op == "read" {
		return map[string]any{"ok": read.Statements}, nil
	}
	return map[string]any{"ok": read.Checks}, nil
}

func TestEveryVectorIsAnsweredAsItExpects(t *testing.T) {
	every := map[string][]byte{}
	var cases []vectors.Case
	for _, file := range vectors.Files(t, "statement") {
		every[file.Name] = file.Bytes
		if name, ok := strings.CutSuffix(file.Name, ".json"); ok {
			cases = append(cases, vectors.Case{Name: name, Text: string(file.Bytes)})
		}
	}
	read := 0
	vectors.AnswerEvery(t, cases, func(one vectors.Case) (any, any, error) {
		given, expected, err := vectors.Vector(one.Text, "statement", one.Name)
		if err != nil {
			return nil, nil, err
		}
		file, ok := given["file"].(string)
		if !ok {
			answered, err := answer(given, nil)
			return expected, answered, err
		}
		named := path.Join(path.Dir(one.Name), file)
		data, ok := every[named]
		if !ok {
			return nil, nil, fmt.Errorf("%s is no file", named)
		}
		read++
		answered, err := answer(given, data)
		return expected, answered, err
	})
	if read == 0 {
		t.Fatal("no vector read a file")
	}
}
