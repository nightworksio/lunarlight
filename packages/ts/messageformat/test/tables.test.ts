// The kinds a function answers with are the Rust crate's, as the crate's own test writes them into
// its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { type ErrorKind, isFunctionKind } from '../src/error.ts';

/** Every kind of error, in the order the crate names them; a kind left off fails to compile. */
const EVERY = {
    too_long: true,
    too_deep: true,
    syntax_error: true,
    variant_key_mismatch: true,
    missing_fallback_variant: true,
    missing_selector_annotation: true,
    duplicate_declaration: true,
    duplicate_option_name: true,
    duplicate_variant: true,
    unresolved_variable: true,
    unknown_function: true,
    bad_selector: true,
    bad_operand: true,
    bad_option: true,
    bad_variant_key: true,
    unsupported_operation: true,
    too_many_calls: true,
} satisfies Record<ErrorKind, true>;

test('the kinds a function answers with are the Rust crate’s', () => {
    expect(Object.keys(EVERY).filter((kind) => isFunctionKind(kind))).toEqual(
        tables('messageformat')['FUNCTION_ERROR_KINDS'],
    );
    expect(isFunctionKind('no_such_kind')).toBe(false);
});
