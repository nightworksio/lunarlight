// The module in a browser: fetched from beside this file, and started.
import start from './engines.js';

await start({ module_or_path: new URL('./engines_bg.wasm', import.meta.url) });

export * from './engines.js';
