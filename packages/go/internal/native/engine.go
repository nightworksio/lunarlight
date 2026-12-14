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
// the engine itself.
package native

import (
	"bytes"
	"context"
	_ "embed" // The engine is embedded, so nothing is loaded at run time.
	"encoding/json"
	"sync"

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

// Where in the page this package grows the memory by each out-parameter is
// written: the library writes over what they hold without reading it.
const (
	// slotBuffer is a LunarlightBuffer: a pointer and a length.
	slotBuffer = 0
	// slotFailure is a LunarlightFailure: its kind, a LunarlightStr, then
	// its message and its detail, each a LunarlightBuffer.
	slotFailure = 8
	// slotHandle is a pointer to a handle, or null.
	slotHandle = 32
	// slotTask is a pointer to a task, or null.
	slotTask = 36
	// slotBool is a bool, one byte.
	slotBool = 40
	// slotSize is a usize, four bytes on wasm32.
	slotSize = 44
	// slotF64 is a double.
	slotF64 = 48
	// slotStr is a LunarlightStr, text the library keeps.
	slotStr = 56
	// slotNumber is a usize the host lends by its address.
	slotNumber = 64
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

// engine is the process's engine: the module compiled once, the instance
// calls go to, and the components it carries. Every field is read and
// written under mu.
var engine struct {
	mu       sync.Mutex
	runtime  wazero.Runtime
	compiled wazero.CompiledModule
	unusable error
	current  *instance
	carried  map[string]string
}

// background is the context every call runs in: a call of the engine is
// short, and is not cancelled halfway.
var background = context.Background()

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
		runtime := wazero.NewRuntimeWithConfig(background, wazero.NewRuntimeConfig())
		compiled, err := runtime.CompileModule(background, binary)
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

// Begin takes the engine for one operation of component: the engine's lock
// is held until End. It refuses an engine that does not carry component at
// this module's version.
func Begin(component string) (*Frame, error) {
	engine.mu.Lock()
	made, err := started()
	if err == nil {
		err = carries(component)
	}
	if err != nil {
		engine.mu.Unlock()
		return nil, err
	}
	return &Frame{inst: made, locked: true}, nil
}

// Run runs work as one operation of component, from Begin to End: what it
// answers, or why it could not.
func Run[T any](component string, work func(f *Frame) (T, error)) (T, error) {
	frame, err := Begin(component)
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

// Unmarshal reads the JSON the engine wrote into v, keeping each number of
// a value of any type as its text, so a number past what a float holds
// keeps its digits.
func Unmarshal(data []byte, v any) error {
	decoder := json.NewDecoder(bytes.NewReader(data))
	decoder.UseNumber()
	if err := decoder.Decode(v); err != nil {
		return fault("the engine answered words that are not the JSON it writes: " + err.Error())
	}
	return nil
}
