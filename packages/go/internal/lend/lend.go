// Package lend lends a secret to the engine: as the library's handle, made
// for one call and freed when the call ends, and never as text. It takes
// back the secrets the engine hands over the same way, as handles.
//
// The engine's own package knows nothing of a secret, so the secret
// package can ask the engine what a list of hosts says. What hands a
// [secret.Secret] over is here, for every package that lends one.
package lend

import (
	"time"

	"github.com/nightworksio/lunarlight-go/internal/native"
	"github.com/nightworksio/lunarlight-go/secret"
)

// free is the library's function that frees a secret's handle.
const free = "lunarlight_secret_free"

// handle is held as the library's secret handle, made for the call and
// freed at the frame's End, carrying when it expires and the hosts it is
// bound to where it does: the engine says a host may connect, so it refuses
// one the secret may not go to.
func handle(f *native.Frame, held secret.Secret) uint32 {
	made := bound(f, bare(f, held), held)
	expires, timed := held.Expires()
	if !timed || f.Failed() {
		return made
	}
	status, err := f.Call("lunarlight_secret_with_expires", native.Arg{uint64(made)}, f.F64(millis(expires)), f.OutHandle())
	return f.Owned(status, err, free)
}

// bound is the handle made, of held, bound to the hosts held is, or made
// itself where it is bound to none.
func bound(f *native.Frame, made uint32, held secret.Secret) uint32 {
	hosts, tied := held.Bound()
	if !tied || f.Failed() {
		return made
	}
	status, err := f.Call("lunarlight_secret_bound_to", native.Arg{uint64(made)}, f.JSON(hosts.Hosts()), f.Bool(hosts.TakesPlain()), f.OutHandle())
	return f.Owned(status, err, free)
}

// millis is moment as a host's date gives it: the milliseconds since the
// Unix epoch, to the microsecond.
func millis(moment time.Time) float64 {
	return float64(moment.UnixMicro()) / 1000
}

// bare is held as the library's secret handle, its value and its name,
// made for the call and freed at the frame's End.
func bare(f *native.Frame, held secret.Secret) uint32 {
	if f.Failed() {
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
	return f.Owned(status, err, free)
}

// Secret lends held as the library's secret handle, made for the call and
// freed at the frame's End.
func Secret(f *native.Frame, held secret.Secret) native.Arg {
	return native.Arg{uint64(handle(f, held))}
}

// Secrets lends secrets as a LunarlightSecrets, each held as the library's
// handle for the call: the list of the handles, in their order, and its
// length. The C ABI of WebAssembly passes a struct of two fields as the
// address of a copy, which is what is lent.
func Secrets(f *native.Frame, secrets []secret.Secret) native.Arg {
	handles := make([]uint32, 0, len(secrets))
	for _, held := range secrets {
		handles = append(handles, handle(f, held))
	}
	list := f.Numbers(handles)
	if f.Failed() {
		return native.Arg{0}
	}
	pair := f.Numbers([]uint32{uint32(list[0]), uint32(list[1])})
	return native.Arg{pair[0]}
}

// Place adds held to secrets, and is its place there: how a request names a
// credential, which crosses as the handle [Secrets] lends and never as
// text.
func Place(held secret.Secret, secrets *[]secret.Secret) int {
	*secrets = append(*secrets, held)
	return len(*secrets) - 1
}

// Pieces is text as the engine reads a text that may carry a credential:
// each plain part as `{ "plain": … }`, and each secret as
// `{ "secret": <place> }`, its place among secrets, which it is added to,
// so that it crosses as the handle [Secrets] lends and never as text.
func Pieces(text secret.Text, secrets *[]secret.Secret) []map[string]any {
	segments := text.Segments()
	written := make([]map[string]any, 0, len(segments))
	for _, segment := range segments {
		if held, ok := segment.Secret(); ok {
			written = append(written, map[string]any{"secret": Place(held, secrets)})
		} else {
			plain, _ := segment.Plain()
			written = append(written, map[string]any{"plain": plain})
		}
	}
	return written
}

// Taken is the value of each secret of the list the call wrote to
// [native.Frame.OutHandle], in its order: what the engine hands back as a
// list of handles, each exposed here and freed, and the list freed with it.
// A credential the engine makes never crosses as JSON.
func Taken(f *native.Frame) ([]string, error) {
	list, err := f.TakeHandle("lunarlight_secret_list_free")
	if err != nil {
		return nil, err
	}
	defer f.Free(list)
	if _, err := f.Call("lunarlight_secret_list_len", f.Handle(list), f.OutSize()); err != nil {
		return nil, err
	}
	count, err := f.ReadSize()
	if err != nil {
		return nil, err
	}
	values := make([]string, 0, count)
	for place := range count {
		if _, err := f.Call("lunarlight_secret_list_secret", f.Handle(list), f.U32(place), f.OutHandle()); err != nil {
			return nil, err
		}
		value, err := exposed(f)
		if err != nil {
			return nil, err
		}
		values = append(values, value)
	}
	return values, nil
}

// One is the value of the secret the call wrote to
// [native.Frame.OutHandle], exposed here and freed.
func One(f *native.Frame) (string, error) {
	return exposed(f)
}

// exposed is the value of the secret handle the call wrote to
// [native.Frame.OutHandle], which is freed.
func exposed(f *native.Frame) (string, error) {
	held, err := f.TakeHandle(free)
	if err != nil {
		return "", err
	}
	defer f.Free(held)
	if _, err := f.Call("lunarlight_secret_expose", f.Handle(held), f.OutBuffer()); err != nil {
		return "", err
	}
	return f.TakeText()
}
