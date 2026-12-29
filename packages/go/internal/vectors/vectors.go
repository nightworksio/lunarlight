// Package vectors is what every package's vectors runner shares: the
// vectors read as every implementation reads them, and every case answered
// before the run fails. It is test code, which only the tests of the
// module import.
//
// It reads vectors/<component>/ and a crate's tables.json from the
// repository the module sits in, when the test runs, as the Rust runners
// read them: a case is a file's path under the component's directory,
// without `.json`, with `/` between its parts, and a file or directory
// whose name starts with a dot is passed over.
package vectors

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"math/big"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
)

// Seam is what a vector holds where a secret scanner would otherwise read
// an invented credential as a real one, in the components whose README
// says so.
const Seam = "<>"

// crateOnly is the file that marks a directory of vectors the crate alone
// answers.
const crateOnly = "CRATE-ONLY.md"

// passedOver is the file that marks a directory of vectors the bridge
// carries no form of, which every package here is a layer over.
const passedOver = "PASSED-OVER-BY-BRIDGE.md"

// deepest is how deep the directories of one component's vectors go at the
// most.
const deepest = 16

// mostFiles is how many files one component's vectors hold at the most.
const mostFiles = 4096

// File is one file under a component's directory of vectors: its path
// under it, and its bytes.
type File struct {
	Name  string
	Bytes []byte
}

// Case is one vector: its case, and its text.
type Case struct {
	Name string
	Text string
}

// Root is the repository's root: the directory above the test's that holds
// both vectors/ and crates/.
func Root(t testing.TB) string {
	t.Helper()
	at, err := os.Getwd()
	if err != nil {
		t.Fatalf("the test's directory cannot be read: %v", err)
	}
	for {
		vectors, errVectors := os.Stat(filepath.Join(at, "vectors"))
		crates, errCrates := os.Stat(filepath.Join(at, "crates"))
		if errVectors == nil && errCrates == nil && vectors.IsDir() && crates.IsDir() {
			return at
		}
		above := filepath.Dir(at)
		if above == at {
			t.Fatalf("no directory above the test's holds vectors/ and crates/")
		}
		at = above
	}
}

// Files is every file under vectors/<component>/, in the order of their
// paths.
func Files(t testing.TB, component string) []File {
	t.Helper()
	directory := filepath.Join(Root(t), "vectors", component)
	var found []File
	var walk func(at, prefix string, depth int)
	walk = func(at, prefix string, depth int) {
		if depth > deepest {
			t.Fatalf("%s: the directories are more than %d deep", directory, deepest)
		}
		entries, err := os.ReadDir(at)
		if err != nil {
			t.Fatalf("%s cannot be read: %v", at, err)
		}
		for _, entry := range entries {
			if strings.HasPrefix(entry.Name(), ".") {
				continue
			}
			name := prefix + entry.Name()
			path := filepath.Join(at, entry.Name())
			if entry.IsDir() {
				walk(path, name+"/", depth+1)
				continue
			}
			read, err := os.ReadFile(path)
			if err != nil {
				t.Fatalf("%s cannot be read: %v", path, err)
			}
			found = append(found, File{Name: name, Bytes: read})
			if len(found) > mostFiles {
				t.Fatalf("%s: more than %d files", directory, mostFiles)
			}
		}
	}
	walk(directory, "", 0)
	slices.SortFunc(found, func(a, b File) int { return strings.Compare(a.Name, b.Name) })
	return found
}

// Read is every vector of component, each as its case and its text.
func Read(t testing.TB, component string) []Case {
	t.Helper()
	var cases []Case
	for _, file := range Files(t, component) {
		if name, ok := strings.CutSuffix(file.Name, ".json"); ok {
			cases = append(cases, Case{Name: name, Text: string(file.Bytes)})
		}
	}
	return cases
}

// Shared is the vectors of component a package here answers: those [Read]
// reads, but for each below a directory that holds a CRATE-ONLY.md or a
// PASSED-OVER-BY-BRIDGE.md. What it passes over is marked where the vectors
// are, so no runner keeps a list of its own.
func Shared(t testing.TB, component string) []Case {
	t.Helper()
	var below []string
	for _, file := range Files(t, component) {
		for _, marker := range []string{crateOnly, passedOver} {
			if file.Name == marker || strings.HasSuffix(file.Name, "/"+marker) {
				below = append(below, strings.TrimSuffix(file.Name, marker))
			}
		}
	}
	var cases []Case
	for _, one := range Read(t, component) {
		if !slices.ContainsFunc(below, func(directory string) bool { return strings.HasPrefix(one.Name, directory) }) {
			cases = append(cases, one)
		}
	}
	return cases
}

// WithoutSeams is text without its seams, as every implementation reads a
// vector of a component that has them.
func WithoutSeams(text string) string {
	return strings.ReplaceAll(text, Seam, "")
}

// Decode reads JSON as these runners compare it: each number kept as its
// text.
func Decode(data []byte) (any, error) {
	decoder := json.NewDecoder(bytes.NewReader(data))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		return nil, err
	}
	return value, nil
}

// Marshal writes value as JSON, with `<`, `>` and `&` as they are, as a
// vector writes them.
func Marshal(value any) ([]byte, error) {
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(value); err != nil {
		return nil, err
	}
	return bytes.TrimSuffix(out.Bytes(), []byte("\n")), nil
}

// Tables is the constants of lunarlight-<crate>, as its tables.json writes
// them.
func Tables(t testing.TB, crate string) map[string]any {
	t.Helper()
	read, err := os.ReadFile(filepath.Join(Root(t), "crates", "lunarlight-"+crate, "tables.json"))
	if err != nil {
		t.Fatalf("the tables of %s cannot be read: %v", crate, err)
	}
	held, err := Decode(read)
	if err != nil {
		t.Fatalf("the tables of %s are not JSON: %v", crate, err)
	}
	tables, ok := held.(map[string]any)
	if !ok {
		t.Fatalf("the tables of %s are not an object", crate)
	}
	return tables
}

// Vector is the input and the expectation of one vector's text, held to
// say it is the component and the case it is filed as.
func Vector(text, component, name string) (map[string]any, any, error) {
	held, err := Decode([]byte(text))
	if err != nil {
		return nil, nil, err
	}
	vector, ok := held.(map[string]any)
	if !ok {
		return nil, nil, errors.New("a vector is an object")
	}
	if vector["component"] != component || vector["case"] != name {
		return nil, nil, fmt.Errorf("filed as %s/%s, says %v/%v", component, name, vector["component"], vector["case"])
	}
	input, ok := vector["input"].(map[string]any)
	if !ok {
		return nil, nil, errors.New("a vector's input is an object")
	}
	return input, vector["expect"], nil
}

// Body is the bytes of given under key: its text, or where it is left out,
// the base64 under `<key>_base64`.
func Body(given map[string]any, key string) ([]byte, bool) {
	if text, ok := given[key].(string); ok {
		return []byte(text), true
	}
	written, ok := given[key+"_base64"].(string)
	if !ok {
		return nil, false
	}
	decoded, err := base64.StdEncoding.Strict().DecodeString(written)
	if err != nil {
		return nil, false
	}
	return decoded, true
}

// Texts is the texts of the JSON list value: none where it is left out,
// and false where it is neither a list of texts nor left out.
func Texts(value any) ([]string, bool) {
	if value == nil {
		return nil, true
	}
	list, ok := value.([]any)
	if !ok {
		return nil, false
	}
	texts := make([]string, 0, len(list))
	for _, item := range list {
		text, ok := item.(string)
		if !ok {
			return nil, false
		}
		texts = append(texts, text)
	}
	return texts, true
}

// Text is value as a text, and whether it is one.
func Text(value any) (string, bool) {
	text, ok := value.(string)
	return text, ok
}

// Int is value as a whole number, and whether it is one.
func Int(value any) (int64, bool) {
	number, ok := value.(json.Number)
	if !ok {
		return 0, false
	}
	whole, err := number.Int64()
	return whole, err == nil
}

// Object is value as an object, or an empty one.
func Object(value any) map[string]any {
	object, _ := value.(map[string]any)
	if object == nil {
		return map[string]any{}
	}
	return object
}

// Normal is value as JSON reads it back, so that what a test builds of Go
// values is compared with what a vector holds.
func Normal(value any) (any, error) {
	written, err := Marshal(value)
	if err != nil {
		return nil, err
	}
	return Decode(written)
}

// Equal answers whether two values read from JSON are the same, a number
// by its value whatever its spelling.
func Equal(a, b any) bool {
	switch a := a.(type) {
	case json.Number:
		return equalNumbers(a, b)
	case []any:
		return equalLists(a, b)
	case map[string]any:
		return equalObjects(a, b)
	default:
		return reflect.DeepEqual(a, b)
	}
}

// equalNumbers answers whether b is a number of the value of a, however
// either is spelled.
func equalNumbers(a json.Number, b any) bool {
	other, ok := b.(json.Number)
	if !ok {
		return false
	}
	left, okLeft := new(big.Float).SetString(a.String())
	right, okRight := new(big.Float).SetString(other.String())
	return okLeft && okRight && left.Cmp(right) == 0
}

// equalLists answers whether b is a list of the items of a, each Equal to
// the one in its place.
func equalLists(a []any, b any) bool {
	other, ok := b.([]any)
	if !ok || len(a) != len(other) {
		return false
	}
	for at := range a {
		if !Equal(a[at], other[at]) {
			return false
		}
	}
	return true
}

// equalObjects answers whether b is an object of the fields of a, each
// Equal to the one of its name.
func equalObjects(a map[string]any, b any) bool {
	other, ok := b.(map[string]any)
	if !ok || len(a) != len(other) {
		return false
	}
	for key, value := range a {
		held, ok := other[key]
		if !ok || !Equal(value, held) {
			return false
		}
	}
	return true
}

// Shown is value as JSON, indented, for a failure's message.
func Shown(value any) string {
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	if err := encoder.Encode(value); err != nil {
		return fmt.Sprintf("%#v", value)
	}
	return strings.TrimSuffix(out.String(), "\n")
}

// AnswerEvery answers every one of cases with answer, which gives what the
// vector expects and what was answered, or why it could not answer. A case
// that fails is reported with the others, and the others still run; the
// test fails once, listing every case answered otherwise, or where there
// was no case, which a directory that was moved would give. It answers how
// many cases there were.
func AnswerEvery(t testing.TB, cases []Case, answer func(Case) (expected, answered any, err error)) int {
	t.Helper()
	var wrong []string
	for _, one := range cases {
		expected, given, err := attempt(one, answer)
		if err != nil {
			wrong = append(wrong, fmt.Sprintf("%s\n  failed: %v", one.Name, err))
			continue
		}
		normal, err := Normal(given)
		if err != nil {
			wrong = append(wrong, fmt.Sprintf("%s\n  answered what JSON cannot write: %v", one.Name, err))
			continue
		}
		if !Equal(expected, normal) {
			wrong = append(wrong, fmt.Sprintf("%s\n<<< expected\n%s\n>>>\n<<< answered\n%s\n>>>",
				one.Name, Shown(expected), Shown(normal)))
		}
	}
	if len(cases) == 0 {
		t.Fatal("no case was read")
	}
	if len(wrong) > 0 {
		t.Fatalf("%d of %d cases answered otherwise:\n\n%s", len(wrong), len(cases), strings.Join(wrong, "\n\n"))
	}
	return len(cases)
}

// attempt is what answer gives one, with a panic of it reported as a
// failure of the case.
func attempt(one Case, answer func(Case) (any, any, error)) (expected, given any, err error) {
	defer func() {
		if recovered := recover(); recovered != nil {
			err = fmt.Errorf("panicked: %v", recovered)
		}
	}()
	return answer(one)
}
