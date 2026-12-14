package vectors

import (
	"encoding/json"
	"maps"
	"strconv"
)

// Values a vector describes rather than writes out, and the answers to
// them described the same way, as lunarlight-testkit's runners describe
// them: `{ "levels", "within", "value", "under" }` for levels lists or
// objects of one item around value, and `{ "times", "value" }` for a list
// of times equal items.

// InLists answers whether a described value is nested in lists, and not in
// objects, and false where within is neither `list` nor `object`.
func InLists(described map[string]any) (lists, ok bool) {
	switch described["within"] {
	case "list":
		return true, true
	case "object":
		return false, true
	default:
		return false, false
	}
}

// Nest is the JSON text described stands for, written out as text with no
// call per level.
func Nest(described map[string]any) ([]byte, bool) {
	levels, okLevels := Int(described["levels"])
	lists, okWithin := InLists(described)
	value, err := Marshal(described["value"])
	if !okLevels || !okWithin || levels < 0 || err != nil {
		return nil, false
	}
	opening, closing := `{"a":`, "}"
	if lists {
		opening, closing = "[", "]"
	}
	var nested []byte
	for range levels {
		nested = append(nested, opening...)
	}
	nested = append(nested, value...)
	for range levels {
		nested = append(nested, closing...)
	}
	if under, ok := described["under"].(string); ok {
		return []byte("{" + strconv.Quote(under) + ":" + string(nested) + "}"), true
	}
	return nested, true
}

// Repeat is the JSON text described stands for: a list of times equal
// items.
func Repeat(described map[string]any) ([]byte, bool) {
	times, ok := Int(described["times"])
	item, err := Marshal(described["value"])
	if !ok || times < 0 || err != nil {
		return nil, false
	}
	list := []byte{'['}
	for at := range times {
		if at > 0 {
			list = append(list, ',')
		}
		list = append(list, item...)
	}
	return append(list, ']'), true
}

// Repeated is answer, a list of equal items, described as
// `{ "times", "value" }`, and false where it is no list, is empty, or its
// items differ.
func Repeated(answer any) (map[string]any, bool) {
	items, ok := answer.([]any)
	if !ok || len(items) == 0 {
		return nil, false
	}
	for _, item := range items {
		if !Equal(item, items[0]) {
			return nil, false
		}
	}
	return map[string]any{"times": json.Number(strconv.Itoa(len(items))), "value": items[0]}, true
}

// Described is answer, described as given was: after the object of under,
// levels counts the lists or objects of one item that hold one another,
// and value is what the innermost holds. False where given says no kind of
// nesting, or answer is not the one field under names.
func Described(given map[string]any, answer any) (map[string]any, bool) {
	lists, ok := InLists(given)
	if !ok {
		return nil, false
	}
	value, ok := underField(given, answer)
	if !ok {
		return nil, false
	}
	levels := 0
	for {
		inner, found := onlyItem(value, lists)
		if !found {
			break
		}
		value = inner
		levels++
	}
	described := maps.Clone(given)
	described["levels"] = json.Number(strconv.Itoa(levels))
	described["value"] = value
	return described, true
}

// underField is the one field of answer that given names under, or answer
// itself where given names none, and false where answer is not an object
// of that one field.
func underField(given map[string]any, answer any) (any, bool) {
	under, ok := given["under"].(string)
	if !ok {
		return answer, true
	}
	fields, isObject := answer.(map[string]any)
	inner, found := fields[under]
	if !isObject || len(fields) != 1 || !found {
		return nil, false
	}
	return inner, true
}

// onlyItem is what value holds as one level of a nesting holds the next: a
// list of one item where lists, and else an object of the one field `a`;
// false where value is not that.
func onlyItem(value any, lists bool) (any, bool) {
	switch held := value.(type) {
	case []any:
		if lists && len(held) == 1 {
			return held[0], true
		}
	case map[string]any:
		if !lists && len(held) == 1 {
			inner, found := held["a"]
			return inner, found
		}
	}
	return nil, false
}
