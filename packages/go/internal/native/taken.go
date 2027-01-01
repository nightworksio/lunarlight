package native

// TakeText is the text the call wrote to OutBuffer, which is there.
func (f *Frame) TakeText() (string, error) {
	written, err := f.TakeWhole()
	return string(written), err
}

// TakeOptional is the text the call wrote to OutBuffer, and whether there
// is one.
func (f *Frame) TakeOptional() (string, bool, error) {
	written, err := f.TakeBuffer()
	return string(written), written != nil, err
}

// TakeHandle is [Frame.Handed], for a call whose answer is returned whole.
func (f *Frame) TakeHandle(free string) (*Handle, error) { return f.Handed(free), nil }

// ReadBool is the flag the call wrote to OutBool.
func (f *Frame) ReadBool() (bool, error) { return f.flag() != 0, nil }

// ReadU8 is the number of eight bits the call wrote to OutBool, which a
// call that answers one writes where a flag goes.
func (f *Frame) ReadU8() (uint8, error) { return f.flag(), nil }

// ReadSize is the usize the call wrote to OutSize.
func (f *Frame) ReadSize() (uint32, error) { return f.slot(slotSize), nil }

// ReadStr is the text the call wrote to OutStr, which the library keeps.
func (f *Frame) ReadStr() (string, error) { return f.str(slotStr) }

// Failed answers whether an argument of the frame could not be made.
func (f *Frame) Failed() bool { return f.err != nil }

// Owned is the handle a call that makes one wrote where [Frame.OutHandle]
// points, as [Frame.Own] makes one.
func (f *Frame) Owned(_ Status, err error, free string) uint32 {
	f.fail(err)
	if err != nil {
		return 0
	}
	ptr := f.slot(slotHandle)
	f.owned = append(f.owned, owned{ptr: ptr, free: free})
	return ptr
}
