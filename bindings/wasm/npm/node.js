// The module in Node: read from beside this file, from the disk, and started.
import { readFileSync } from 'node:fs';

import { initSync } from './engines.js';

initSync({ module: readFileSync(new URL('./engines_bg.wasm', import.meta.url)) });

export * from './engines.js';
