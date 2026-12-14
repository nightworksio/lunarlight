package native

import (
	"time"

	"github.com/nightworksio/lunarlight-go/secret"
)

// Present lends s as a pointer and a length that is never null, so an
// empty text is a text and not none.
func (f *Frame) Present(s string) Arg {
	if s != "" || f.err != nil {
		return f.Text(s)
	}
	ptr, err := f.lend([]byte{0})
	if err != nil {
		f.fail(err)
		return Arg{0, 0}
	}
	return Arg{uint64(ptr), 0}
}

// secretHandle is held as the library's secret handle, made for the call
// and freed at the frame's End, carrying when it expires where it does.
func (f *Frame) secretHandle(held secret.Secret) uint32 {
	handle := f.plainHandle(held)
	expires, timed := held.Expires()
	if !timed || f.err != nil {
		return handle
	}
	status, err := f.Call("lunarlight_secret_with_expires", Arg{uint64(handle)}, f.F64(millis(expires)), f.OutHandle())
	return f.made(status, err)
}

// millis is moment as a host's date gives it: the milliseconds since the
// Unix epoch, to the microsecond.
func millis(moment time.Time) float64 {
	return float64(moment.UnixMicro()) / 1000
}

// plainHandle is held as the library's secret handle, its value and its
// name, made for the call and freed at the frame's End.
func (f *Frame) plainHandle(held secret.Secret) uint32 {
	if f.err != nil {
		return 0
	}
	name, named := held.Name()
	given := f.Null()
	if named {
		given = f.Present(name)
	} else {
		given = append(given, 0)
	}
	status, err := f.Call("lunarlight_secret_new", f.Bytes([]byte(held.Expose())), given, f.OutHandle())
	return f.made(status, err)
}

// made is the secret handle a call that makes one wrote, owned by the
// frame and freed at its End.
func (f *Frame) made(status Status, err error) uint32 {
	if err != nil {
		f.fail(err)
		return 0
	}
	if status != Done {
		f.fail(fault("the engine made no secret"))
		return 0
	}
	ptr, err := f.u32(f.inst.scratch + slotHandle)
	if err != nil || ptr == 0 {
		f.fail(fault("the engine made no secret"))
		return 0
	}
	f.owned = append(f.owned, owned{ptr: ptr, free: "lunarlight_secret_free"})
	return ptr
}

// Secret lends held as the library's secret handle, made for the call and
// freed at the frame's End.
func (f *Frame) Secret(held secret.Secret) Arg {
	return Arg{uint64(f.secretHandle(held))}
}

// Secrets lends secrets as a LunarlightSecrets, each held as the library's
// handle for the call: the list of the handles, in their order, and its
// length. The C ABI of WebAssembly passes a struct of two fields as the
// address of a copy, which is what is lent.
func (f *Frame) Secrets(secrets []secret.Secret) Arg {
	handles := make([]uint32, 0, len(secrets))
	for _, held := range secrets {
		handles = append(handles, f.secretHandle(held))
	}
	list := f.Numbers(handles)
	if f.err != nil {
		return Arg{0}
	}
	pair := f.Numbers([]uint32{uint32(list[0]), uint32(list[1])})
	return Arg{pair[0]}
}

// Lend adds held to secrets, and is its place there: how a request names a
// credential, which crosses as the handle [Frame.Secrets] lends and never
// as text.
func Lend(held secret.Secret, secrets *[]secret.Secret) int {
	*secrets = append(*secrets, held)
	return len(*secrets) - 1
}

// Pieces is text as the engine reads a text that may carry a credential:
// each plain part as `{ "plain": … }`, and each secret as
// `{ "secret": <place> }`, its place among secrets, which it is added to,
// so that it crosses as the handle [Frame.Secrets] lends and never as
// text.
func Pieces(text secret.Text, secrets *[]secret.Secret) []map[string]any {
	segments := text.Segments()
	written := make([]map[string]any, 0, len(segments))
	for _, segment := range segments {
		if held, ok := segment.Secret(); ok {
			written = append(written, map[string]any{"secret": Lend(held, secrets)})
		} else {
			plain, _ := segment.Plain()
			written = append(written, map[string]any{"plain": plain})
		}
	}
	return written
}
