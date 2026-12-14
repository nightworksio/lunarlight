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
	open, close := `{"a":`, "}"
	if lists {
		open, close = "[", "]"
	}
	var nested []byte
	for range levels {
		nested = append(nested, open...)
	}
	nested = append(nested, value...)
	for range levels {
		nested = append(nested, close...)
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
	value := answer
	if under, ok := given["under"].(string); ok {
		fields, isObject := answer.(map[string]any)
		inner, found := fields[under]
		if !isObject || len(fields) != 1 || !found {
			return nil, false
		}
		value = inner
	}
	levels := 0
	for {
		var inner any
		found := false
		switch held := value.(type) {
		case []any:
			if lists && len(held) == 1 {
				inner, found = held[0], true
			}
		case map[string]any:
			if !lists && len(held) == 1 {
				inner, found = held["a"]
			}
		}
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
