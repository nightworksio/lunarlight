// Writes `expected.json` from the answers of the Rust crate, through the program in `probe`.
//
//     node problem/test/rust/expect.ts
//
// It builds the program with cargo, into the workspace's `target`, or into CARGO_TARGET_DIR.

import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { canonical, digest } from '../answer.ts';
import { inputs } from './inputs.ts';

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));
const given = inputs();
const run = spawnSync(
    'cargo',
    ['run', '--quiet', '--release', '--manifest-path', here('probe/Cargo.toml')],
    {
        input: given.map((line) => JSON.stringify(line)).join('\n'),
        encoding: 'utf8',
        maxBuffer: 2 ** 30,
        env: { CARGO_TARGET_DIR: here('../../../../../target'), ...process.env },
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
// One digest to a line, as Prettier writes JSON, so that a change shows as the lines it changes.
writeFileSync(here('expected.json'), `${JSON.stringify(digests, null, 2)}\n`);
