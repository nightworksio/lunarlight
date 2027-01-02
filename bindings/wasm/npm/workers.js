// The module in Cloudflare Workers: imported as a WebAssembly.Module, which
// the Worker's bundler uploads beside the script, since a Worker compiles no
// module from bytes at run time, and started.
import { initSync } from './engines.js';
import module from './engines_bg.wasm';

initSync({ module });

export * from './engines.js';
