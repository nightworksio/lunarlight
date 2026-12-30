package native

import "runtime"

// Handle is what the library handed over and the host frees: a redactor, a
// tag, a message. It is freed by its Close, or once the garbage collector
// finds it unreachable, whichever comes first, and only once.
//
// It is good in the instance it was made in alone: an instance that broke
// off took what it held with it, and a handle of it is a fault from then
// on.
type Handle struct {
	held *held
}

// held is what a handle frees, apart from the handle, so that the cleanup
// that frees it does not keep the handle reachable.
//
// lent counts the operations it is lent to that have not ended: one that
// waits for the host to answer a question lets go of the engine, and a
// Close in another goroutine then is kept for the last of them to end, so
// no operation goes on with what was freed under it.
type held struct {
	ptr     uint32
	inst    *instance
	free    string
	lent    int
	closing bool
}

// newHandle is the handle ptr, made in inst and freed by the library's
// function free.
func newHandle(inst *instance, ptr uint32, free string) *Handle {
	kept := &held{ptr: ptr, inst: inst, free: free}
	handle := &Handle{held: kept}
	runtime.AddCleanup(handle, func(kept *held) {
		engine.mu.Lock()
		defer engine.mu.Unlock()
		kept.release()
	}, kept)
	return handle
}

// release frees what it holds, once, where its instance still runs. The
// engine's lock is held.
func (h *held) release() {
	ptr := h.ptr
	h.ptr = 0
	if ptr == 0 || h.inst != engine.current {
		return
	}
	function := h.inst.function(h.free)
	if function == nil {
		return
	}
	if _, err := function.Call(background, uint64(ptr)); err != nil {
		broke()
	}
}

// Close frees what the handle holds, now or, where an operation it is lent
// to has not ended, once the last of them ends. A handle closed, or nil, is
// nothing to free, and is refused by every call from then on.
func (h *Handle) Close() {
	if h == nil {
		return
	}
	engine.mu.Lock()
	defer engine.mu.Unlock()
	if h.held.lent > 0 {
		h.held.closing = true
		return
	}
	h.held.release()
}

// Free frees h within the operation, as [Handle.Close] does outside one:
// the engine's lock is the frame's.
func (f *Frame) Free(h *Handle) {
	if h == nil {
		return
	}
	if h.held.lent > 0 {
		h.held.closing = true
		return
	}
	h.held.release()
}

// ended is one operation it was lent to ending: the last to end frees what
// a Close asked to be freed. The engine's lock is held.
func (h *held) ended() {
	h.lent--
	if h.lent == 0 && h.closing {
		h.release()
	}
}

// in is the handle's pointer, to be lent to a call in inst: a request where
// it was closed, and a fault where its instance broke off.
func (h *Handle) in(inst *instance) (uint32, error) {
	if h == nil || h.held.ptr == 0 || h.held.closing {
		return 0, request("the handle is closed")
	}
	if h.held.inst != inst {
		return 0, gone()
	}
	return h.held.ptr, nil
}

// Redactor is the handle a redactor of the module's redact package holds,
// nil where it holds none, for a package that takes a redactor to lend to
// its calls. redact sets it as it is loaded, and a package that takes a
// redactor imports redact to name its type, so it is set before that
// package calls anything. It is the module's alone: nothing outside the
// module imports this package.
var Redactor = func(any) *Handle { return nil }

// IDToken is the handle a token of the module's openid package holds, nil
// where it holds none, for a package that takes a token to lend to its
// calls, such as webhook, which makes what it proved a delivery. openid
// sets it as it is loaded, and a package that takes a token imports
// openid to name its type, so it is set before that package calls
// anything.
var IDToken = func(any) *Handle { return nil }

// TakeIDToken is the token of the module's openid package that the call
// which wrote OutHandle answers, with what it says, for a package whose
// own check answers one, such as webhook's of the Bot Framework. openid
// sets it as it is loaded, as it sets [IDToken]; until then it is a
// fault.
var TakeIDToken = func(*Frame) (any, error) { return nil, fault("the openid package is not loaded") }
