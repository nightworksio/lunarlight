package lunarlight

import (
	"reflect"
	"testing"
)

func TestAFailureOfNoWordsSaysItsKind(t *testing.T) {
	if said := ErrFault.Error(); said != Fault {
		t.Errorf("a fault of no words says %q", said)
	}
	if said := NewError(Fault, "it broke", nil).Error(); said != "it broke" {
		t.Errorf("a fault says %q", said)
	}
}

// What a caller does with what an error said leaves the error's own as it
// was, to its every list and map.
func TestWhatAnErrorSaidIsItsOwn(t *testing.T) {
	told := func() map[string]any {
		return map[string]any{"id": "a", "arguments": map[string]any{"listed": []any{"b", map[string]any{"c": "d"}}}}
	}
	given := told()
	failed := NewSaidError(Request, "a", nil, given)
	spoil := func(said map[string]any) {
		arguments, _ := said["arguments"].(map[string]any)
		listed, _ := arguments["listed"].([]any)
		inner, _ := listed[1].(map[string]any)
		inner["c"], listed[0], arguments["more"], said["id"] = "e", "f", "g", "h"
	}
	spoil(given)
	spoil(failed.Said())
	if said := failed.Said(); !reflect.DeepEqual(said, told()) {
		t.Errorf("the error says %v, and was handed %v", said, told())
	}
	if said := NewError(Request, "a", nil).Said(); said != nil {
		t.Errorf("an error in words alone says %v", said)
	}
}
