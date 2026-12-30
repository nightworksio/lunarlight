// Package native runs the engine: the C ABI of the Rust crates, lunarlight-c,
// built as a WebAssembly module that imports nothing, embedded here and run
// by wazero. Every package of the module calls the engine through it, and
// builds its own typed values from what crosses: text, bytes and JSON
// going in, and buffers, handles, numbers and failures coming out, as
// bindings/c/lunarlight.h writes each.
//
// A host of the module cannot reach the library's memory otherwise, so what
// it lends is written into buffers the library hands out
// (lunarlight_buffer_new) and freed after the call, and what the library
// writes through an out-parameter is written into a page of the memory this
// package grows the memory by when the module starts: the library's
// allocator takes its own pages by growing the memory too, so it never
// hands out that page.
//
// One instance runs one call at a time, so every call holds the engine's
// lock from its first argument to its last answer, and lets go of it only
// while the host answers a question of the question loop, which may call
// the engine itself. A call runs in its caller's context: one given up
// while it waits for the lock is not made, and one given up while the
// engine works breaks the instance off, as a trap does, since what it held
// may be half changed; the next call starts another.
package native

import (
	"bytes"
	"context"
	_ "embed" // The engine is embedded, so nothing is loaded at run time.
	"encoding/json"
	"fmt"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/api"

	lunarlight "github.com/nightworksio/lunarlight-go"
)

// binary is lunarlight-c built for wasm32-unknown-unknown, as
// .github/scripts/go.sh wasm builds it and a release copies it into the
// module it publishes.
//
//go:embed lunarlight.wasm
var binary []byte

// page is the size of a page of WebAssembly memory.
const page = 65536

// How the library lays out what it hands over on wasm32, in bytes, as
// bindings/c/layout.json writes it in words of a pointer's four: a test
// holds these to the table, and the library's build to its own layout.
const (
	// word is a pointer, and a usize.
	word = 4
	// sizeStr is a LunarlightStr: a pointer and a length.
	sizeStr = 2 * word
	// sizeBuffer is a LunarlightBuffer: a pointer and a length.
	sizeBuffer = 2 * word
	// failureMessage, failureDetail and failureSaid are where in a
	// LunarlightFailure its message, its detail and what was said are,
	// each a LunarlightBuffer after its kind, a LunarlightStr at 0.
	failureMessage = sizeStr
	failureDetail  = failureMessage + sizeBuffer
	failureSaid    = failureDetail + sizeBuffer
	// sizeFailure is a LunarlightFailure.
	sizeFailure = failureSaid + sizeBuffer
)

// Where in the page this package grows the memory by each out-parameter is
// written: the library writes over what they hold without reading it. Each
// is after the one before it, so a slot grows into none.
const (
	// slotBuffer is a LunarlightBuffer: a pointer and a length.
	slotBuffer = 0
	// slotFailure is a LunarlightFailure: its kind, a LunarlightStr, then
	// its message, its detail and what was said, each a LunarlightBuffer.
	slotFailure = slotBuffer + sizeBuffer
	// slotHandle is a pointer to a handle, or null.
	slotHandle = slotFailure + sizeFailure
	// slotTask is a pointer to a task, or null.
	slotTask = slotHandle + word
	// slotBool is a bool, one byte, in a word of its own.
	slotBool = slotTask + word
	// slotSize is a usize, four bytes on wasm32.
	slotSize = slotBool + word
	// slotF64 is a double, at a multiple of eight.
	slotF64 = slotSize + word
	// slotStr is a LunarlightStr, text the library keeps.
	slotStr = slotF64 + 8
	// slotNumber is a usize the host lends by its address.
	slotNumber = slotStr + sizeStr
)

// Status is what a call of the library comes to.
type Status uint32

// The statuses of LunarlightStatus.
const (
	// Done is a call that answered, through its out-parameters.
	Done Status = 0
	// Failed is a call that wrote why into its failure.
	Failed Status = 1
	// Asks is a call that asks the host a question, through a task.
	Asks Status = 2
)

// instance is one instance of the module, and the functions looked up in
// it.
type instance struct {
	module    api.Module
	memory    api.Memory
	scratch   uint32
	functions map[string]api.Function
}

// lock is the engine's lock: a slot that one call holds at a time, which a
// call may stop waiting for when its context is done.
type lock chan struct{}

// Lock takes the slot, waiting for as long as another call holds it.
func (l lock) Lock() { l <- struct{}{} }

// Unlock lets go of the slot.
func (l lock) Unlock() { <-l }

// LockIn takes the slot, or answers why ctx was done first: a context done
// before the slot is free takes it in no case.
func (l lock) LockIn(ctx context.Context) error {
	select {
	case l <- struct{}{}:
	case <-ctx.Done():
		return givenUp(ctx)
	}
	if ctx.Err() != nil {
		l.Unlock()
		return givenUp(ctx)
	}
	return nil
}

// state is the process's engine: the module compiled once, the instance
// calls go to, the components it carries, and the directory its machine code
// is kept in, empty where nobody named one, with the directory to judge
// before that is read, empty where the caller vouched for it. Every field is
// read and written under mu.
type state struct {
	mu       lock
	cache    string
	judged   string
	runtime  wazero.Runtime
	compiled wazero.CompiledModule
	unusable error
	current  *instance
	carried  map[string]string
}

// engine is the process's engine.
var engine = state{mu: make(lock, 1)}

// background is the context what is no caller's call runs in: starting an
// instance, asking it what it carries, and freeing what it made, none of
// which is given up halfway.
var background = context.Background()

// givenUp is a call ctx gave up before the engine answered: unanswered,
// and ctx's own error as well, to errors.Is.
func givenUp(ctx context.Context) error {
	return fmt.Errorf("%w: %w", lunarlight.NewError(lunarlight.Unanswered,
		"the call was given up before the engine answered", nil), context.Cause(ctx))
}

// gone is what a handle made in an instance that broke off is answered:
// what it held went with the instance.
func gone() error {
	return lunarlight.NewError(lunarlight.Fault,
		"the engine broke off in an earlier call, and what this was made in went with it", nil)
}

// fault is a failure of the engine's own, said with message.
func fault(message string) error {
	return lunarlight.NewError(lunarlight.Fault, message, nil)
}

// Fault is a failure of the engine's own, said with message, for a package
// that finds the engine answered what it cannot have.
func Fault(message string) error {
	return fault(message)
}

// request is a request that cannot be handed over, said with message.
func request(message string) error {
	return lunarlight.NewError(lunarlight.Request, message, nil)
}

// started answers the instance calls go to, and starts one where there is
// none: the module is compiled once, and an instance made afresh after one
// broke off. The engine's lock is held.
func started() (*instance, error) {
	if engine.current != nil {
		return engine.current, nil
	}
	if engine.unusable != nil {
		return nil, engine.unusable
	}
	if engine.runtime == nil {
		runtime, compiled, err := compile()
		if err != nil {
			engine.unusable = fault("the engine cannot be compiled: " + err.Error())
			return nil, engine.unusable
		}
		engine.runtime, engine.compiled = runtime, compiled
	}
	// An anonymous instance, which the same compiled module may be made
	// into again once this one breaks off; the module has no start
	// function to run.
	config := wazero.NewModuleConfig().WithName("").WithStartFunctions()
	module, err := engine.runtime.InstantiateModule(background, engine.compiled, config)
	if err != nil {
		return nil, fault("the engine cannot be started: " + err.Error())
	}
	memory := module.Memory()
	if memory == nil {
		_ = module.Close(background)
		return nil, fault("the engine exports no memory")
	}
	previous, grown := memory.Grow(1)
	if !grown {
		_ = module.Close(background)
		return nil, fault("the engine's memory cannot grow by the page out-parameters are written to")
	}
	made := &instance{
		module:    module,
		memory:    memory,
		scratch:   previous * page,
		functions: map[string]api.Function{},
	}
	engine.current = made
	if engine.carried == nil {
		carried, err := readVersions(made)
		if err != nil {
			// An instance that could not tell what it carries is closed, so
			// the next call starts another and asks again, rather than
			// answering for good that the engine is built without what it
			// asks for.
			broke()
			return nil, err
		}
		engine.carried = carried
	}
	return made, nil
}

// readVersions reads what an instance carries: versions, which a test of
// an instance that cannot tell replaces.
var readVersions = versions

// versions is what lunarlight_versions answers in made: the components the
// engine carries, each with its version.
func versions(made *instance) (map[string]string, error) {
	frame := &Frame{inst: made}
	if _, err := frame.Call("lunarlight_versions", frame.OutBuffer()); err != nil {
		return nil, err
	}
	written, err := frame.TakeBuffer()
	if err != nil {
		return nil, err
	}
	carried := map[string]string{}
	if err := json.Unmarshal(written, &carried); err != nil {
		return nil, fault("the engine names what it carries in words that are not JSON")
	}
	return carried, nil
}

// broke closes the instance calls go to, after a call of it trapped: what
// it holds may be half changed, so the next call starts another.
func broke() {
	if engine.current == nil {
		return
	}
	_ = engine.current.module.Close(background)
	engine.current = nil
}

// function is the library's function name, looked up once.
func (i *instance) function(name string) api.Function {
	if found, ok := i.functions[name]; ok {
		return found
	}
	found := i.module.ExportedFunction(name)
	i.functions[name] = found
	return found
}

// Begin takes the engine for one operation of component, run in ctx: the
// engine's lock is held until End. It refuses an engine that does not carry
// component at this module's version.
func Begin(ctx context.Context, component string) (*Frame, error) {
	if err := engine.mu.LockIn(ctx); err != nil {
		return nil, err
	}
	made, err := started()
	if err == nil {
		err = carries(component)
	}
	if err != nil {
		engine.mu.Unlock()
		return nil, err
	}
	return &Frame{inst: made, ctx: ctx, locked: true}, nil
}

// Run runs work as one operation of component in ctx, from Begin to End:
// what it answers, or why it could not.
func Run[T any](ctx context.Context, component string, work func(f *Frame) (T, error)) (T, error) {
	frame, err := Begin(ctx, component)
	if err != nil {
		var none T
		return none, err
	}
	defer frame.End()
	return work(frame)
}

// carries refuses an engine that does not carry component at this module's
// version: a package answers only with the engine of its own release.
func carries(component string) error {
	found, ok := engine.carried[component]
	if !ok {
		return fault("the engine is built without " + component)
	}
	if found != lunarlight.Version {
		return fault("the engine carries " + component + " " + found + ", and this module is " + lunarlight.Version)
	}
	return nil
}

// Carries answers whether the engine carries component at this module's
// version, where it can be started: a part of a component the engine is
// built without, such as webhook-sign, is answered by its absence.
func Carries(component string) (bool, error) {
	engine.mu.Lock()
	defer engine.mu.Unlock()
	if _, err := started(); err != nil {
		return false, err
	}
	return carries(component) == nil, nil
}

// Marshal writes v as JSON, as the engine reads it: with no newline after
// it, and with `<`, `>` and `&` as they are, since the engine reads text
// and no HTML.
func Marshal(v any) ([]byte, error) {
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(v); err != nil {
		return nil, err
	}
	return bytes.TrimSuffix(out.Bytes(), []byte("\n")), nil
}
