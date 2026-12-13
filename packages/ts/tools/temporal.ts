// Runs every test file that names `Temporal`, and fails where any test in them is skipped. Node 24,
// the version the packages promise and CI tests them on, has no `Temporal`, so those tests skip
// there; ci.yml's temporal job runs this on a Node that has it, where none may skip.
//
// usage: node tools/temporal.ts
import { spawnSync } from 'node:child_process';
import { globSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** What vitest's JSON report says of the tests it ran, as much of it as is read here. */
interface Report {
    readonly numTotalTests: number;
    readonly numPendingTests: number;
    readonly numTodoTests: number;
}

const here = join(import.meta.dirname, '..');
const files = globSync('*/test/**/*.test.ts', { cwd: here })
    .filter((file) => readFileSync(join(here, file), 'utf8').includes('Temporal'))
    .sort();
if (files.length === 0) {
    throw new Error('temporal: no test names Temporal, so nothing would be checked');
}
const directory = mkdtempSync(join(tmpdir(), 'temporal-'));
const written = join(directory, 'report.json');
try {
    // Node itself runs vitest's entry, so no program is looked for along PATH.
    const run = spawnSync(
        process.execPath,
        [
            join(here, 'node_modules/vitest/vitest.mjs'),
            'run',
            '--reporter=default',
            '--reporter=json',
            `--outputFile.json=${written}`,
            ...files,
        ],
        { cwd: here, stdio: 'inherit' },
    );
    const report = JSON.parse(readFileSync(written, 'utf8')) as Report;
    const skipped = report.numPendingTests + report.numTodoTests;
    console.log(
        `temporal: ${String(report.numTotalTests)} tests in ${files.join(', ')}, ${String(skipped)} skipped`,
    );
    if (run.status !== 0 || skipped > 0) {
        process.exitCode = 1;
    }
} finally {
    rmSync(directory, { recursive: true, force: true });
}
