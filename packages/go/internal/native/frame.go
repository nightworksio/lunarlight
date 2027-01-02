package native

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"runtime"

	"github.com/tetratelabs/wazero/api"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// Frame is one operation of the engine, from Begin to End: what it lends is
// freed at its End, and every out-parameter it names is read before the
// next call writes over it.
//
// A method that makes an argument and fails keeps the first failure, and
// the next Call answers it without calling anything, so a binding writes a
// call as one line.
type Frame struct {
	inst    *instance
	ctx     context.Context
	lent    []lent
	owned   []owned
	handles []*Handle
	err     error
}

// lent is a buffer the frame had the library hand out for what it lends.
type lent struct {
	ptr, len uint32
}

// owned is a handle the frame had the library make for one call, which it
// frees at its End.
type owned struct {
	ptr  uint32
	free string
}

// Arg is an argument of a call, as the parameters it is in WebAssembly: a
// pointer and a length for what is lent, one value for anything else.
type Arg []uint64

// End frees what the frame lent and lets go of the engine. What an
// instance that broke off held went with it, and is freed by nothing.
func (f *Frame) End() {
	for _, handle := range f.owned {
		f.release(handle.free, uint64(handle.ptr))
	}
	for _, buffer := range f.lent {
		f.release("lunarlight_buffer_free", uint64(buffer.ptr), uint64(buffer.len))
	}
	for _, handle := range f.handles {
		handle.held.ended()
	}
	// Each handle lent is reachable until here, so the garbage collector
	// frees none while the engine lent it is let go of for the host.
	runtime.KeepAlive(f.handles)
	f.lent, f.owned, f.handles = nil, nil, nil
	engine.mu.Unlock()
}

// fail keeps err, where no failure came before it.
func (f *Frame) fail(err error) {
	if f.err == nil {
		f.err = err
	}
}

// call calls the library's function name with params, in the frame's
// context, and answers its results. A trap closes the instance, and is a
// fault; a context done while the engine works closes it too, and is the
// call given up.
func (f *Frame) call(name string, params ...uint64) ([]uint64, error) {
	return f.callIn(f.ctx, name, params...)
}

// callIn is call, in ctx.
func (f *Frame) callIn(ctx context.Context, name string, params ...uint64) ([]uint64, error) {
	if f.inst != engine.current {
		return nil, gone()
	}
	function := f.inst.function(name)
	if function == nil {
		return nil, fault("the engine has no function " + name)
	}
	if want := len(function.Definition().ParamTypes()); want != len(params) {
		return nil, fault(fmt.Sprintf("the engine's %s takes %d parameters, and is handed %d", name, want, len(params)))
	}
	results, err := function.Call(ctx, params...)
	if err != nil {
		broke()
		if ctx.Err() != nil {
			return nil, givenUp(ctx)
		}
		return nil, fault(lunarlight.FaultSaid)
	}
	return results, nil
}

// release calls a function of the library that frees, and answers nothing:
// what a call lent is freed whether or not its caller gave it up.
func (f *Frame) release(name string, params ...uint64) {
	_, _ = f.callIn(background, name, params...)
}

// Call calls the library's function name with args, and with the failure
// it writes where it fails: Done or Asks, or what it failed with, as an
// [*lunarlight.Error] of the kind it names.
func (f *Frame) Call(name string, args ...Arg) (Status, error) {
	if f.err != nil {
		return Failed, f.err
	}
	params := make([]uint64, 0, 8)
	for _, arg := range args {
		params = append(params, arg...)
	}
	params = append(params, uint64(f.inst.scratch+slotFailure))
	results, err := f.call(name, params...)
	if err != nil {
		return Failed, err
	}
	if len(results) != 1 {
		return Failed, fault("the engine's " + name + " answers no status")
	}
	switch status := Status(uint32(results[0])); status {
	case Done, Asks:
		return status, nil
	case Failed:
		return Failed, f.failure()
	default:
		return Failed, fault("the engine's " + name + " answers a status there is not")
	}
}

// failure is the failure the library wrote, read and then freed by
// lunarlight_failure_free, which frees its message, its detail and what
// was said.
func (f *Frame) failure() error {
	kind, err := f.str(slotFailure)
	var message, detail, written []byte
	if err == nil {
		message, err = f.peek(slotFailure + failureMessage)
	}
	if err == nil {
		detail, err = f.peek(slotFailure + failureDetail)
	}
	if err == nil {
		written, err = f.peek(slotFailure + failureSaid)
	}
	f.release("lunarlight_failure_free", uint64(f.inst.scratch+slotFailure))
	told := map[string]any{}
	if err == nil && len(detail) > 0 {
		err = Unmarshal(detail, &told)
	}
	var said map[string]any
	if err == nil && len(written) > 0 {
		err = Unmarshal(written, &said)
	}
	if err != nil {
		return err
	}
	return lunarlight.NewSaidError(kind, string(message), told, said)
}

// pastTheEnd is the fault of an answer that points past the end of the
// engine's memory, which a sound engine never gives.
const pastTheEnd = "the engine answered past the end of its memory"

// slot is the number of four bytes in the page out-parameters are written
// to, at at. The page is there for as long as its instance is, so there is
// always one to read.
func (f *Frame) slot(at uint32) uint32 {
	value, _ := f.inst.memory.ReadUint32Le(f.inst.scratch + at)
	return value
}

// flag is the byte in that page a flag is written to, or a number of eight
// bits.
func (f *Frame) flag() uint8 {
	value, _ := f.inst.memory.ReadByte(f.inst.scratch + slotBool)
	return value
}

// read is a copy of the size bytes at ptr: the memory may move once the
// library grows it.
func (f *Frame) read(ptr, size uint32) ([]byte, error) {
	view, ok := f.inst.memory.Read(ptr, size)
	if !ok {
		return nil, fault(pastTheEnd)
	}
	return bytes.Clone(view), nil
}

// str is the text of the LunarlightStr in the slot at at, which the library
// keeps.
func (f *Frame) str(at uint32) (string, error) {
	read, err := f.read(f.slot(at), f.slot(at+word))
	return string(read), err
}

// peek is what the LunarlightBuffer in the slot at at holds, which is not
// freed: nil where its pointer is null, and empty where it holds nothing.
func (f *Frame) peek(at uint32) ([]byte, error) {
	ptr := f.slot(at)
	if ptr == 0 {
		return nil, nil
	}
	return f.read(ptr, f.slot(at+word))
}

// tooLarge is the fault of what is handed over past what the engine is let
// hold, which is the engine's own bound and no fault of the request's shape.
func tooLarge() error {
	return fault(fmt.Sprintf("what is handed over does not fit the engine's memory, of at most %d MiB", uint64(memoryPages)*page>>20))
}

// lend writes b into a buffer the library hands out, which the frame frees
// at its End, and answers where it is.
func (f *Frame) lend(b []byte) (uint32, error) {
	// No buffer is as large as all the engine is let hold, so what is larger
	// still is asked for as that much, which 32 bits hold, and is refused as
	// that is.
	size := uint32(min(uint64(len(b)), uint64(memoryPages)*page))
	_, err := f.Call("lunarlight_buffer_new", Arg{uint64(size)}, f.OutBuffer())
	if errors.Is(err, lunarlight.ErrRequest) {
		// The engine's memory is at its ceiling.
		return 0, tooLarge()
	}
	if err != nil {
		return 0, err
	}
	ptr := f.slot(slotBuffer)
	if !f.inst.memory.Write(ptr, b) {
		return 0, fault("the engine handed out a buffer past the end of its memory")
	}
	f.lent = append(f.lent, lent{ptr: ptr, len: size})
	return ptr, nil
}

// Bytes lends b for the call, as a pointer and a length: none where it is
// empty.
func (f *Frame) Bytes(b []byte) Arg {
	if len(b) == 0 || f.err != nil {
		return Arg{0, 0}
	}
	ptr, err := f.lend(b)
	if err != nil {
		f.fail(err)
		return Arg{0, 0}
	}
	return Arg{uint64(ptr), uint64(len(b))}
}

// Text lends the bytes of s.
func (f *Frame) Text(s string) Arg {
	return f.Bytes([]byte(s))
}

// Present lends s as a pointer and a length that is never null, so an
// empty text is a text and not none: a byte is lent after it, past its
// length.
func (f *Frame) Present(s string) Arg {
	return Arg{f.Bytes(append([]byte(s), 0))[0], uint64(len(s))}
}

// JSON lends v written as JSON. A value JSON cannot write is a request
// that cannot be handed over.
func (f *Frame) JSON(v any) Arg {
	written, err := Marshal(v)
	if err != nil {
		f.fail(request("the request cannot be written as JSON: " + err.Error()))
		return Arg{0, 0}
	}
	return f.Bytes(written)
}

// Handle lends h: one the library handed over in this instance, and not
// closed.
func (f *Frame) Handle(h *Handle) Arg {
	ptr, err := h.in(f.inst)
	if err != nil {
		f.fail(err)
		return Arg{0}
	}
	h.held.lent++
	f.handles = append(f.handles, h)
	return Arg{uint64(ptr)}
}

// Bool is a flag.
func (f *Frame) Bool(b bool) Arg {
	if b {
		return Arg{1}
	}
	return Arg{0}
}

// U32 is a number of 32 bits, a usize among them.
func (f *Frame) U32(n uint32) Arg {
	return Arg{uint64(n)}
}

// F64 is a double.
func (f *Frame) F64(x float64) Arg {
	return Arg{api.EncodeF64(x)}
}

// Null is a pointer to nothing, for what may be left out.
func (f *Frame) Null() Arg {
	return Arg{0}
}

// Size lends a usize by its address, in the page out-parameters are written
// to.
func (f *Frame) Size(n uint32) Arg {
	at := f.inst.scratch + slotNumber
	_ = f.inst.memory.WriteUint32Le(at, n)
	return Arg{uint64(at)}
}

// Numbers lends numbers of 32 bits, as a pointer where a number of four
// bytes may start, and a count.
func (f *Frame) Numbers(numbers []uint32) Arg {
	if len(numbers) == 0 {
		return Arg{0, 0}
	}
	// The library hands a buffer out at any address, so it is asked for a
	// word more than the numbers take.
	room := f.Bytes(make([]byte, (len(numbers)+1)*word))
	if f.err != nil {
		return Arg{0, 0}
	}
	start := (uint32(room[0]) + word - 1) &^ (word - 1)
	for at, number := range numbers {
		// Within the buffer that was lent, which was written whole.
		_ = f.inst.memory.WriteUint32Le(start+uint32(at)*word, number)
	}
	return Arg{uint64(start), uint64(len(numbers))}
}

// Own is the handle the library's function name makes of args, which the
// frame owns and frees with the library's function free at its End: how a
// handle made for one call, such as a secret lent to it, is held. A call
// that fails fails the frame, and 0 is answered.
func (f *Frame) Own(name, free string, args ...Arg) uint32 {
	if _, err := f.Call(name, append(args, f.OutHandle())...); err != nil {
		f.fail(err)
		return 0
	}
	ptr := f.slot(slotHandle)
	f.owned = append(f.owned, owned{ptr: ptr, free: free})
	return ptr
}

// OutBuffer is where a LunarlightBuffer is written.
func (f *Frame) OutBuffer() Arg { return Arg{uint64(f.inst.scratch + slotBuffer)} }

// OutHandle is where a handle is written.
func (f *Frame) OutHandle() Arg { return Arg{uint64(f.inst.scratch + slotHandle)} }

// OutTask is where a task is written.
func (f *Frame) OutTask() Arg { return Arg{uint64(f.inst.scratch + slotTask)} }

// OutBool is where a flag is written.
func (f *Frame) OutBool() Arg { return Arg{uint64(f.inst.scratch + slotBool)} }

// OutSize is where a usize is written.
func (f *Frame) OutSize() Arg { return Arg{uint64(f.inst.scratch + slotSize)} }

// OutStr is where a LunarlightStr is written.
func (f *Frame) OutStr() Arg { return Arg{uint64(f.inst.scratch + slotStr)} }

// TakeBuffer is the buffer the call wrote to OutBuffer, freed once it is
// read: nil where the answer is absent, and empty where it is empty.
func (f *Frame) TakeBuffer() ([]byte, error) {
	read, err := f.peek(slotBuffer)
	if ptr := f.slot(slotBuffer); ptr != 0 {
		f.release("lunarlight_buffer_free", uint64(ptr), uint64(f.slot(slotBuffer+word)))
	}
	return read, err
}

// TakeWhole is the bytes the call wrote to OutBuffer, which are there: none
// are an answer too, and an absent one is a fault.
func (f *Frame) TakeWhole() ([]byte, error) {
	written, err := f.TakeBuffer()
	if err == nil && written == nil {
		return nil, fault("the engine answered nothing where it always answers")
	}
	return written, err
}

// TakeJSON reads the JSON the call wrote to OutBuffer into v.
func (f *Frame) TakeJSON(v any) error {
	written, err := f.TakeWhole()
	if err != nil {
		return err
	}
	return Unmarshal(written, v)
}

// Handed is the handle the call wrote to OutHandle, freed by the library's
// function free: nil where it wrote a null one.
func (f *Frame) Handed(free string) *Handle {
	ptr := f.slot(slotHandle)
	if ptr == 0 {
		return nil
	}
	return newHandle(f.inst, ptr, free)
}

// Asked takes an operation that asks the host on from status, until it is
// done: each question is answered by ask while the engine is let go of, and
// the answer handed to the task, with out as where the operation writes its
// answer. Once it is done, its answer is read from out as the operation's
// own would be.
//
// ask may call the engine itself, which is why the engine is let go of. An
// error of ask gives the operation up: the task is freed, and the error is
// the operation's. A panic of ask frees the task, and goes on.
func (f *Frame) Asked(status Status, out Arg, ask func(question []byte) ([]byte, error)) (Status, error) {
	var err error
	for status == Asks {
		status, err = f.answered(uint64(f.slot(slotTask)), out, ask)
	}
	return status, err
}

// answered is what the operation of task comes to once ask has answered its
// question. The task is freed here unless it is handed the answer, whatever
// way ask ends.
func (f *Frame) answered(task uint64, out Arg, ask func(question []byte) ([]byte, error)) (Status, error) {
	handed := false
	defer func() {
		if !handed {
			f.release("lunarlight_task_free", task)
		}
	}()
	question, err := f.StrOf("lunarlight_task_question", Arg{task})
	var answer []byte
	if err == nil {
		answer, err = unlocked(func() ([]byte, error) { return ask([]byte(question)) })
	}
	if err != nil {
		return Failed, err
	}
	lent := f.Bytes(answer)
	// An answer that could not be lent is not handed over: the call answers
	// the failure, and calls nothing.
	handed = f.err == nil
	return f.Call("lunarlight_task_answer", Arg{task}, lent, out, f.OutTask())
}

// unlocked is what work answers with the engine let go of, which is taken
// again however work ends.
func unlocked(work func() ([]byte, error)) ([]byte, error) {
	engine.mu.Unlock()
	defer engine.mu.Lock()
	return work()
}
