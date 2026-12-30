package native

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"math"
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
	locked  bool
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

// End frees what the frame lent and lets go of the engine.
func (f *Frame) End() {
	if !f.locked {
		return
	}
	if f.inst == engine.current {
		for _, handle := range f.owned {
			f.release(handle.free, uint64(handle.ptr))
		}
		for _, buffer := range f.lent {
			f.release("lunarlight_buffer_free", uint64(buffer.ptr), uint64(buffer.len))
		}
	}
	for _, handle := range f.handles {
		handle.held.ended()
	}
	// Each handle lent is reachable until here, so the garbage collector
	// frees none while the engine lent it is let go of for the host.
	runtime.KeepAlive(f.handles)
	f.lent, f.owned, f.handles = nil, nil, nil
	f.locked = false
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
	ctx := f.ctx
	if ctx == nil {
		ctx = background
	}
	return f.callIn(ctx, name, params...)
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
	at := f.inst.scratch + slotFailure
	kind, err := f.str(at)
	var message, detail, written []byte
	if err == nil {
		message, err = f.peek(at + failureMessage)
	}
	if err == nil {
		detail, err = f.peek(at + failureDetail)
	}
	if err == nil {
		written, err = f.peek(at + failureSaid)
	}
	f.release("lunarlight_failure_free", uint64(at))
	if err != nil {
		return err
	}
	told := map[string]any{}
	if len(detail) > 0 {
		if err := Unmarshal(detail, &told); err != nil {
			return err
		}
	}
	var said map[string]any
	if len(written) > 0 {
		if err := Unmarshal(written, &said); err != nil {
			return err
		}
	}
	return lunarlight.NewSaidError(kind, string(message), told, said)
}

// pastTheEnd is the fault of an answer that points past the end of the
// engine's memory, which a sound engine never gives.
const pastTheEnd = "the engine answered past the end of its memory"

// u32 is the number of four bytes at at.
func (f *Frame) u32(at uint32) (uint32, error) {
	value, ok := f.inst.memory.ReadUint32Le(at)
	if !ok {
		return 0, fault(pastTheEnd)
	}
	return value, nil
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

// str is the text of the LunarlightStr at at, which the library keeps.
func (f *Frame) str(at uint32) (string, error) {
	ptr, err := f.u32(at)
	if err != nil {
		return "", err
	}
	size, err := f.u32(at + 4)
	if err != nil || size == 0 {
		return "", err
	}
	read, err := f.read(ptr, size)
	return string(read), err
}

// peek is what the LunarlightBuffer at at holds, which is not freed: nil
// where its pointer is null, and empty where it holds nothing.
func (f *Frame) peek(at uint32) ([]byte, error) {
	ptr, err := f.u32(at)
	if err != nil || ptr == 0 {
		return nil, err
	}
	size, err := f.u32(at + 4)
	if err != nil {
		return nil, err
	}
	read, err := f.read(ptr, size)
	if err == nil && read == nil {
		read = []byte{}
	}
	return read, err
}

// buffer is what the LunarlightBuffer at at holds, freed once it is read.
func (f *Frame) buffer(at uint32) ([]byte, error) {
	read, err := f.peek(at)
	if ptr, size, ok := f.pair(at); ok && ptr != 0 {
		f.release("lunarlight_buffer_free", uint64(ptr), uint64(size))
	}
	return read, err
}

// pair is the pointer and the length of the buffer at at.
func (f *Frame) pair(at uint32) (uint32, uint32, bool) {
	ptr, okPtr := f.inst.memory.ReadUint32Le(at)
	size, okSize := f.inst.memory.ReadUint32Le(at + 4)
	return ptr, size, okPtr && okSize
}

// lend writes b into a buffer the library hands out, which the frame frees
// at its End, and answers where it is.
func (f *Frame) lend(b []byte) (uint32, error) {
	if uint64(len(b)) > math.MaxUint32 {
		return 0, request("what is handed over is longer than the engine's memory")
	}
	size := uint32(len(b))
	status, err := f.Call("lunarlight_buffer_new", Arg{uint64(size)}, f.OutBuffer())
	if errors.Is(err, lunarlight.ErrRequest) {
		// The engine's memory is at its ceiling: what is handed over is
		// past what the engine is let hold, which is the engine's own
		// bound and no fault of the request's shape.
		return 0, fault(fmt.Sprintf("what is handed over does not fit the engine's memory, of at most %d MiB", uint64(memoryPages)*page>>20))
	}
	if err != nil {
		return 0, err
	}
	if status != Done {
		return 0, fault("the engine hands out no buffer")
	}
	at := f.inst.scratch + slotBuffer
	ptr, err := f.u32(at)
	if err != nil {
		return 0, err
	}
	f.lent = append(f.lent, lent{ptr: ptr, len: size})
	if !f.inst.memory.Write(ptr, b) {
		return 0, fault("the engine handed out a buffer past the end of its memory")
	}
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

// Size lends a usize by its address.
func (f *Frame) Size(n uint32) Arg {
	at := f.inst.scratch + slotNumber
	if !f.inst.memory.WriteUint32Le(at, n) {
		f.fail(fault("the engine's memory has no room for a number"))
	}
	return Arg{uint64(at)}
}

// Numbers lends numbers of 32 bits, as a pointer where a number of four
// bytes may start, and a count.
func (f *Frame) Numbers(numbers []uint32) Arg {
	if len(numbers) == 0 || f.err != nil {
		return Arg{0, 0}
	}
	if uint64(len(numbers))*4+3 > math.MaxUint32 {
		f.fail(request("there are more numbers than the engine's memory holds"))
		return Arg{0, 0}
	}
	room, err := f.lend(make([]byte, len(numbers)*4+3))
	if err != nil {
		f.fail(err)
		return Arg{0, 0}
	}
	start := (room + 3) &^ 3
	for at, number := range numbers {
		if !f.inst.memory.WriteUint32Le(start+uint32(at)*4, number) {
			f.fail(fault("the engine handed out a buffer past the end of its memory"))
			return Arg{0, 0}
		}
	}
	return Arg{uint64(start), uint64(len(numbers))}
}

// Failed answers whether an argument of the frame could not be made: what
// makes a handle for an argument makes none after that, since the next
// Call answers the failure and calls nothing.
func (f *Frame) Failed() bool {
	return f.err != nil
}

// Owned is the handle a call that makes one wrote where [Frame.OutHandle]
// points, given the status and the error the call answered. The frame
// owns it, and frees it with the library's function free at its End: how
// a handle made for one call, such as a secret lent to it, is held. A
// call that made none fails the frame, and 0 is answered.
func (f *Frame) Owned(status Status, err error, free string) uint32 {
	if err != nil {
		f.fail(err)
		return 0
	}
	if status != Done {
		f.fail(fault("the engine made no handle"))
		return 0
	}
	ptr, err := f.u32(f.inst.scratch + slotHandle)
	if err != nil || ptr == 0 {
		f.fail(fault("the engine made no handle"))
		return 0
	}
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

// OutF64 is where a double is written.
func (f *Frame) OutF64() Arg { return Arg{uint64(f.inst.scratch + slotF64)} }

// OutStr is where a LunarlightStr is written.
func (f *Frame) OutStr() Arg { return Arg{uint64(f.inst.scratch + slotStr)} }

// TakeBuffer is the buffer the call wrote to OutBuffer, freed once it is
// read: nil where the answer is absent, and empty where it is empty.
func (f *Frame) TakeBuffer() ([]byte, error) {
	return f.buffer(f.inst.scratch + slotBuffer)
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

// TakeText is the text the call wrote to OutBuffer, which is there.
func (f *Frame) TakeText() (string, error) {
	written, err := f.TakeWhole()
	return string(written), err
}

// TakeOptional is the text the call wrote to OutBuffer, and whether there
// is one.
func (f *Frame) TakeOptional() (string, bool, error) {
	written, err := f.TakeBuffer()
	if err != nil || written == nil {
		return "", false, err
	}
	return string(written), true, nil
}

// TakeJSON reads the JSON the call wrote to OutBuffer into v.
func (f *Frame) TakeJSON(v any) error {
	written, err := f.TakeWhole()
	if err != nil {
		return err
	}
	return Unmarshal(written, v)
}

// TakeHandle is the handle the call wrote to OutHandle, freed by the
// library's function free: nil where it wrote a null one.
func (f *Frame) TakeHandle(free string) (*Handle, error) {
	ptr, err := f.u32(f.inst.scratch + slotHandle)
	if err != nil || ptr == 0 {
		return nil, err
	}
	return newHandle(f.inst, ptr, free), nil
}

// ReadBool is the flag the call wrote to OutBool.
func (f *Frame) ReadBool() (bool, error) {
	value, ok := f.inst.memory.ReadByte(f.inst.scratch + slotBool)
	if !ok {
		return false, fault(pastTheEnd)
	}
	return value != 0, nil
}

// ReadU8 is the number of eight bits the call wrote to OutBool, which a
// call that answers one writes where a flag goes.
func (f *Frame) ReadU8() (uint8, error) {
	value, ok := f.inst.memory.ReadByte(f.inst.scratch + slotBool)
	if !ok {
		return 0, fault(pastTheEnd)
	}
	return value, nil
}

// ReadSize is the usize the call wrote to OutSize.
func (f *Frame) ReadSize() (uint32, error) {
	return f.u32(f.inst.scratch + slotSize)
}

// ReadF64 is the double the call wrote to OutF64.
func (f *Frame) ReadF64() (float64, error) {
	value, ok := f.inst.memory.ReadFloat64Le(f.inst.scratch + slotF64)
	if !ok {
		return 0, fault(pastTheEnd)
	}
	return value, nil
}

// ReadStr is the text the call wrote to OutStr, which the library keeps.
func (f *Frame) ReadStr() (string, error) {
	return f.str(f.inst.scratch + slotStr)
}

// Asked takes an operation that asks the host on from status, until it is
// done: for each task it reads the question, lets go of the engine while
// ask answers it, takes the engine again and hands the answer to the task,
// with out as where the operation writes its answer. Once it is done, its
// answer is read from out as the operation's own would be.
//
// ask may call the engine itself, which is why the engine is let go of. An
// error of ask gives the operation up: the task is freed, and the error is
// the operation's. A panic of ask frees the task, and goes on.
func (f *Frame) Asked(status Status, out Arg, ask func(question []byte) ([]byte, error)) (Status, error) {
	for status == Asks {
		ptr, err := f.u32(f.inst.scratch + slotTask)
		if err != nil {
			return Failed, err
		}
		if _, err := f.Call("lunarlight_task_question", Arg{uint64(ptr)}, f.OutStr()); err != nil {
			f.release("lunarlight_task_free", uint64(ptr))
			return Failed, err
		}
		question, err := f.ReadStr()
		if err != nil {
			f.release("lunarlight_task_free", uint64(ptr))
			return Failed, err
		}
		answer, panicked, refused := f.unlocked(func() ([]byte, error) { return ask([]byte(question)) })
		current := f.inst == engine.current
		if panicked != nil || refused != nil {
			if current {
				f.release("lunarlight_task_free", uint64(ptr))
			}
			if panicked != nil {
				panic(panicked)
			}
			return Failed, refused
		}
		if !current {
			return Failed, gone()
		}
		lent := f.Bytes(answer)
		if f.err != nil {
			f.release("lunarlight_task_free", uint64(ptr))
			return Failed, f.err
		}
		status, err = f.Call("lunarlight_task_answer", Arg{uint64(ptr)}, lent, out, f.OutTask())
		if err != nil {
			return Failed, err
		}
	}
	return status, nil
}

// unlocked runs work with the engine let go of, and takes it again: what
// work answers, or what it panicked with.
func (f *Frame) unlocked(work func() ([]byte, error)) (answer []byte, panicked any, refused error) {
	f.locked = false
	engine.mu.Unlock()
	defer func() {
		engine.mu.Lock()
		f.locked = true
		if recovered := recover(); recovered != nil {
			panicked = recovered
		}
	}()
	answer, refused = work()
	return answer, nil, refused
}
