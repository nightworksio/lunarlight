package locale

import "testing"

func TestAnAddressingIsHeldToWhatItSays(t *testing.T) {
	for addressing, known := range map[Addressing]bool{
		AddressingWords: false, AddressingOneWay: true, AddressingUnknown: true, "": false, "other": false,
	} {
		if err := addressing.known(false); (err == nil) != known {
			t.Errorf("%q without its lists is %v", addressing, err)
		}
	}
	if err := AddressingWords.known(true); err != nil {
		t.Error(err)
	}
}
