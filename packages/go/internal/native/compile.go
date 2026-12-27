package native

import (
	"context"
	"runtime"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/experimental"
)

// spread is the context the module is compiled in: each core Go may use
// takes a part of its functions, where wazero would leave them all to one.
// GOMAXPROCS is what Go may use, which a program sets, and which Go sets by
// the limit of the container it runs in.
func spread() context.Context {
	return experimental.WithCompilationWorkers(background, runtime.GOMAXPROCS(0))
}

// compile is the module as machine code. The engine's lock is held.
func compile() (wazero.Runtime, wazero.CompiledModule, error) {
	made := wazero.NewRuntimeWithConfig(background, wazero.NewRuntimeConfig())
	module, err := made.CompileModule(spread(), binary)
	return made, module, err
}
