// The version of the report format, the statuses in the order a summary counts them, the exit codes
// a report is given and the most bytes of a step's summary are the Rust crate's, as the crate's own
// test writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { FAILURES, GRADED, STATUSES, STEP_SUMMARY, VERSION } from '../src/index.ts';

test('the version, the statuses, the exit codes and the limit are the Rust crate’s', () => {
    expect({
        EXIT_CODES: { FAILURES, GRADED },
        STATUSES,
        STEP_SUMMARY,
        VERSION,
    }).toEqual(tables('doctor'));
});
