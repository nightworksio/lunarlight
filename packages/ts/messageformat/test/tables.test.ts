// The kinds a function answers with and the bounds the parts of a message are held to are the Rust
// crate's, as the crate's own test writes them into its tables, so the two cannot drift.
import { Place } from '@nightworksio/lunarlight-lines';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    type ErrorKind,
    type Expected,
    isFunctionKind,
    MessageError,
    type PluralFormsExpected,
    Unevaluable,
    Unreadable,
} from '../src/error.ts';
import { Formatter } from '../src/formatter.ts';
import { Message } from '../src/message.ts';
import { PluralForms } from '../src/plural-forms.ts';
import { PseudoRefused } from '../src/pseudo.ts';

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

test('the bounds of a message, of what it is formatted with and of gettext are the Rust crate’s', () => {
    const crate = tables('messageformat');
    expect({
        MESSAGE_MOST_BYTES: Message.MOST_BYTES,
        MESSAGE_MOST_DEPTH: Message.MOST_DEPTH,
        FORMATTER_MOST_BYTES: Formatter.MOST_BYTES,
        FORMATTER_MOST_CALLS: Formatter.MOST_CALLS,
        PLURAL_FORMS_MOST_BYTES: PluralForms.MOST_BYTES,
        PLURAL_FORMS_MOST_NODES: PluralForms.MOST_NODES,
        PLURAL_FORMS_MOST_DEPTH: PluralForms.MOST_DEPTH,
        PLURAL_FORMS_MOST_FORMS: PluralForms.MOST_FORMS,
        PLURAL_FORMS_EVALUATED_DEPTH: PluralForms.EVALUATED_DEPTH,
    }).toEqual({
        MESSAGE_MOST_BYTES: crate['MESSAGE_MOST_BYTES'],
        MESSAGE_MOST_DEPTH: crate['MESSAGE_MOST_DEPTH'],
        FORMATTER_MOST_BYTES: crate['FORMATTER_MOST_BYTES'],
        FORMATTER_MOST_CALLS: crate['FORMATTER_MOST_CALLS'],
        PLURAL_FORMS_MOST_BYTES: crate['PLURAL_FORMS_MOST_BYTES'],
        PLURAL_FORMS_MOST_NODES: crate['PLURAL_FORMS_MOST_NODES'],
        PLURAL_FORMS_MOST_DEPTH: crate['PLURAL_FORMS_MOST_DEPTH'],
        PLURAL_FORMS_MOST_FORMS: crate['PLURAL_FORMS_MOST_FORMS'],
        PLURAL_FORMS_EVALUATED_DEPTH: crate['PLURAL_FORMS_EVALUATED_DEPTH'],
    });
});

test('what should be where a syntax error is has the Rust crate’s names and words', () => {
    const crate = tables('messageformat');
    const named = crate['EXPECTED'] as [Expected, string][];
    expect(named.length).toBeGreaterThan(20);
    for (const [name, words] of named) {
        const error = new MessageError('syntax_error', new Place(0, 1), 1, name);
        expect(error.expected).toBe(name);
        expect(error.message).toBe(`line 1: ${words} should be here`);
    }
    const fields = crate['PLURAL_FORMS_EXPECTED'] as [PluralFormsExpected, string][];
    expect(fields.length).toBeGreaterThan(5);
    for (const [name, words] of fields) {
        const error = new Unreadable({
            kind: 'syntax_error',
            place: new Place(2, 3),
            start: 2,
            end: 3,
            expected: name,
        });
        expect(error.message).toBe(`line 3: ${words} should be here`);
    }
});

test('an error carries the id and the arguments of what it says', () => {
    const error = new MessageError('syntax_error', new Place(0, 1), 1, 'name');
    const said =
        '{"id":"lines.on_line","arguments":{"line":1,"fault":{"id":"messageformat.kind.syntax_error","arguments":{"part":{"id":"messageformat.expected.name","arguments":{}}}}}}';
    expect(JSON.stringify(error.said)).toBe(said);
    expect(JSON.stringify(new Unreadable([error]).said)).toBe(said);
    const missing = { kind: 'missing_plural', place: new Place(2, 2), start: 2, end: 2 } as const;
    expect(JSON.stringify(new Unreadable(missing).said)).toBe(
        '{"id":"lines.on_line","arguments":{"line":2,"fault":{"id":"messageformat.plural_forms.missing_plural","arguments":{}}}}',
    );
    expect(JSON.stringify(new Unevaluable('too_deep').said)).toBe(
        '{"id":"messageformat.evaluation.too_deep","arguments":{"most":100}}',
    );
    expect(JSON.stringify(new PseudoRefused('keep_out_of_place').said)).toBe(
        '{"id":"messageformat.pseudo.keep_out_of_place","arguments":{}}',
    );
});
