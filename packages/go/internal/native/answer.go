package native

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"strings"
)

// Unmarshal reads the JSON the engine wrote into v, keeping each number of
// a value of any type as its text, so a number past what a float holds
// keeps its digits.
//
// An answer that is less than v's type says is a fault. encoding/json
// leaves a member that is missing, and one that is null, at its zero value,
// which reads as the mild case: no secret found, no limit, held to no
// address. So a member may be null where its field is a pointer, may be
// left out where the field's tag says omitempty or omitzero, and is
// otherwise there.
func Unmarshal(data []byte, v any) error {
	if err := complete(data, reflect.TypeOf(v).Elem()); err != nil {
		return fault("the engine answered what cannot be read: " + err.Error())
	}
	decoder := json.NewDecoder(bytes.NewReader(data))
	decoder.UseNumber()
	if err := decoder.Decode(v); err != nil {
		return fault("the engine answered words that are not the JSON it writes: " + err.Error())
	}
	return nil
}

var errNull = errors.New("null where there is always a value")

// readsItself is what reads its own JSON, such as a json.RawMessage, which
// whoever holds it reads further.
var readsItself = reflect.TypeFor[json.Unmarshaler]()

// complete is why the JSON data is less than into says, naming the member
// and never what it holds, which may be a secret.
func complete(data []byte, into reflect.Type) error {
	if into.Kind() == reflect.Interface || reflect.PointerTo(into).Implements(readsItself) {
		return nil
	}
	isNull := bytes.Equal(bytes.TrimSpace(data), []byte("null"))
	if into.Kind() == reflect.Pointer {
		if isNull {
			return nil
		}
		return complete(data, into.Elem())
	}
	if isNull {
		return errNull
	}
	switch into.Kind() {
	case reflect.Struct:
		return completeFields(data, into)
	case reflect.Map:
		return completeMembers(data, into.Elem())
	case reflect.Slice, reflect.Array:
		return completeItems(data, into)
	default:
		return nil
	}
}

// completeMembers is the same of an object and the map it is read into, each
// of its values a member.
func completeMembers(data []byte, member reflect.Type) error {
	var members map[string]json.RawMessage
	if err := json.Unmarshal(data, &members); err != nil {
		return err
	}
	for _, held := range members {
		if err := complete(held, member); err != nil {
			return err
		}
	}
	return nil
}

// completeItems is the same of a list and the slice or the array it is read
// into.
func completeItems(data []byte, into reflect.Type) error {
	// Bytes are written as a text too, in Base64, which the decoder holds
	// them to.
	if into.Elem().Kind() == reflect.Uint8 && bytes.HasPrefix(bytes.TrimSpace(data), []byte(`"`)) {
		return nil
	}
	var items []json.RawMessage
	if err := json.Unmarshal(data, &items); err != nil {
		return err
	}
	// An array of Go's is filled up where there are fewer.
	if into.Kind() == reflect.Array && len(items) != into.Len() {
		return fmt.Errorf("a list of %d where there are always %d", len(items), into.Len())
	}
	for _, item := range items {
		if err := complete(item, into.Elem()); err != nil {
			return err
		}
	}
	return nil
}

// completeFields is the same of an object and the struct it is read into.
func completeFields(data []byte, into reflect.Type) error {
	var members map[string]json.RawMessage
	if err := json.Unmarshal(data, &members); err != nil {
		return err
	}
	for at := range into.NumField() {
		field := into.Field(at)
		name, options, _ := strings.Cut(field.Tag.Get("json"), ",")
		if !field.IsExported() || name == "" {
			continue
		}
		member, ok := members[name]
		if strings.Contains(options, "omit") && (!ok || bytes.Equal(member, []byte("null"))) {
			continue
		}
		if !ok {
			return fmt.Errorf("no %s", name)
		}
		if err := complete(member, field.Type); err != nil {
			return fmt.Errorf("%s: %w", name, err)
		}
	}
	return nil
}
