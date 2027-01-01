package native

import (
	"context"
	"runtime"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/experimental"
)

// Start compiles the engine and starts it, where nothing has yet.
func Start() error {
	engine.mu.Lock()
	defer engine.mu.Unlock()
	_, err := started()
	return err
}

// MemoryPages is the most memory the engine's instance grows to, in pages
// of 64 KiB: 384 MiB, so that one large untrusted input cannot grow the
// process toward the 4 GiB a module may address and keep it there. An input past it is a fault, and
// the instance it was handed to answers the next call.
//
// It holds the largest value a redactor reads, one of 999,999 values: as objects
// of one field each within another, that takes 338 MiB, and where it does not fit
// the engine breaks off.
const MemoryPages = 6144

// memoryPages is the ceiling an engine compiled from now on takes:
// MemoryPages, which a test of an input past it lowers.
var memoryPages uint32 = MemoryPages

// configured is the runtime's configuration: the memory's ceiling, a call
// ended where its context is done, and the machine code's cache where one
// is named.
func configured(cache wazero.CompilationCache) wazero.RuntimeConfig {
	config := wazero.NewRuntimeConfig().WithMemoryLimitPages(memoryPages).WithCloseOnContextDone(true)
	if cache != nil {
		config = config.WithCompilationCache(cache)
	}
	return config
}

// spread is the context the module is compiled in: each core Go may use
// takes a part of its functions, where wazero would leave them all to one.
// GOMAXPROCS is what Go may use, which a program sets, and which Go sets by
// the limit of the container it runs in.
func spread() context.Context {
	return experimental.WithCompilationWorkers(background, runtime.GOMAXPROCS(0))
}

// compile is the module as machine code, out of the cache where one is
// named. A cache that fails costs time and never the engine, which is
// compiled without it then. The engine's lock is held.
func compile() (wazero.Runtime, wazero.CompiledModule, error) {
	if engine.cache != "" {
		if made, module, err := compileThrough(engine.cache, engine.judged); err == nil {
			return made, module, nil
		}
	}
	made := wazero.NewRuntimeWithConfig(background, configured(nil))
	module, err := made.CompileModule(spread(), binary)
	return made, module, err
}

// compileThrough is the module as the machine code the cache at place holds,
// or compiled and written there where it holds none. The directory judged is
// judged again first, as much may have changed since it was named.
func compileThrough(place, judged string) (wazero.Runtime, wazero.CompiledModule, error) {
	if judged != "" {
		if err := guarded(judged); err != nil {
			return nil, nil, err
		}
	}
	if err := swept(place); err != nil {
		return nil, nil, err
	}
	cache, err := wazero.NewCompilationCacheWithDir(place)
	if err != nil {
		return nil, nil, err
	}
	made := wazero.NewRuntimeWithConfig(background, configured(cache))
	module, err := made.CompileModule(spread(), binary)
	if err != nil {
		_ = made.Close(background)
		_ = cache.Close(background)
		return nil, nil, err
	}
	// A file without its digest is compiled again at the next start, so a
	// digest that cannot be written costs that time and nothing else.
	_ = summed(place)
	return made, module, nil
}
