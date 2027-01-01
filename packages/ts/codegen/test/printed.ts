// What a generated type prints of a secret it holds: the files of a vector, run by the language they
// are in, for the tests that ask it.

import { spawnSync } from 'node:child_process';

import { expect } from 'vitest';

import type { File } from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

/** The files the vector `name` answers. */
export function filesOf(name: string): File[] {
    const [vector] = cases().filter(({ path }) => path.endsWith(`generate/${name}.json`));
    return (answer(vector?.input ?? {}) as { files: File[] }).files;
}

/** What `command` prints of `script`, handed `files` as JSON. */
export function printed(command: string, args: readonly string[], files: readonly File[]): string {
    const input = JSON.stringify(files.map(({ path, text }) => ({ path, text })));
    const run = spawnSync(command, args, { input, encoding: 'utf8' });
    expect(run.stderr).toBe('');
    expect(run.status).toBe(0);
    return run.stdout;
}

/** The value each secret below holds, and the one each value that is none does. */
export const HIDDEN = 'hunter2';
export const SEEN = 'seen';

/** Python's package of the files, made in memory, and then `use` of it as `g`. */
export function python(files: readonly File[], use: string): string {
    const load = `
import json, sys, types, typing
files = {file["path"]: file["text"] for file in json.loads(sys.stdin.read())}
g = types.ModuleType("g")
g.__path__ = []
sys.modules["g"] = g
first = [path for path in files if path == "_unset.py"]
last = ["__init__.py"]
for path in first + [path for path in files if path not in first + last] + last:
    name = "g" if path == "__init__.py" else "g." + path[:-3]
    module = g if name == "g" else types.ModuleType(name)
    module.__package__ = "g"
    sys.modules[name] = module
    exec(compile(files[path], path, "exec"), module.__dict__)
x = "${HIDDEN}"
`;
    return printed('python3', ['-I', '-c', load + use], files);
}
