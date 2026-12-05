// Writes `expected.json` from the answers of the Rust crate, through the program in `probe`.
//
//     node redact/test/rust/expect.ts
//
// It builds the program with cargo, into the workspace's `target`.

import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { canonical, digest, inputs } from './inputs.ts';

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));
const given = inputs();
const run = spawnSync(
    'cargo',
    ['run', '--quiet', '--release', '--manifest-path', here('probe/Cargo.toml')],
    {
        input: given.map((input) => JSON.stringify(input)).join('\n'),
        encoding: 'utf8',
        maxBuffer: 2 ** 30,
        env: { ...process.env, CARGO_TARGET_DIR: here('../../../../../target') },
        stdio: ['pipe', 'pipe', 'inherit'],
    },
);
if (run.status !== 0) {
    throw new Error('the probe failed');
}
const answers = run.stdout.trimEnd().split('\n');
if (answers.length !== given.length) {
    throw new Error(`the probe answered ${answers.length} of ${given.length}`);
}
const digests = answers.map((answer) => digest(canonical(JSON.parse(answer))));
writeFileSync(here('expected.json'), `${JSON.stringify(digests, null, 0)}\n`);
