// The version of the report format, the statuses in the order a summary counts them, the exit codes
// a report is given, the most bytes of a step's summary and what a check that gave no answer in
// time is found to be are the Rust crate's, as the crate's own test writes them into its tables, so
// the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { FAILURES, GRADED, STATUSES, STEP_SUMMARY, VERSION } from '../src/index.ts';
import { lateMeans, lateTodo, lateWhat } from '../src/messages.ts';

test('the constants are the Rust crate’s', () => {
    expect({
        EXIT_CODES: { FAILURES, GRADED },
        LATE: [
            lateWhat(0).english.replace(' 0 ', ' {ms} '),
            lateMeans().english,
            lateTodo().english,
        ],
        STATUSES,
        STEP_SUMMARY,
        VERSION,
    }).toEqual(tables('doctor'));
});
