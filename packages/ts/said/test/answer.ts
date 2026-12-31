// What this package answers for a vector of `vectors/said/`, whose shapes are written at the head of
// `crates/lunarlight-said/tests/vectors.rs`. The kind of a case is its directory, which `cases.ts`
// hands over as `kind`.

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import * as said from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'json':
            return JSON.stringify(saidOf(fields(rest, ['said'])['said']));
        case 'open':
            return saidOf(fields(rest, ['said'])['said']).isOpen();
        case 'fields':
            return saidOf(fields(rest, ['said'])['said']).fields();
        case 'english':
            return list(fields(rest, ['arguments'])['arguments']).map(english);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** A message as a vector writes one. */
function saidOf(value: unknown): said.Said {
    const { id, arguments: given } = fields(value, ['id', 'arguments']);
    return new said.Said(
        text(id),
        list(given).map((one) => {
            const { name, marking, ...argument } = fields(one);
            const marked = text(marking) === 'private' ? said.privately : said.publicly;
            return marked(text(name), argumentOf(argument));
        }),
    );
}

/** An argument as a vector writes one. */
function argumentOf(given: Fields): said.Argument {
    const { kind, value } = fields(given, ['kind', 'value']);
    switch (text(kind)) {
        case 'text':
            return said.text(text(value));
        case 'phrase':
            return said.phrase(text(value));
        case 'name':
            return said.name(text(value));
        case 'whole':
            return said.whole(BigInt(text(value)));
        case 'bytes':
            return said.bytes(BigInt(text(value)));
        case 'decimal':
            return written(said.decimal(text(value)));
        case 'instant':
            return written(said.instant(text(value)));
        case 'lasting':
            return said.lasting(number(value));
        case 'list':
            return said.list(list(value).map(text));
        case 'said':
            return said.nested(saidOf(value));
        default:
            throw new TypeError(`no kind of argument ${String(kind)}`);
    }
}

/** An argument its text writes. */
function written(argument: said.Argument | undefined): said.Argument {
    if (argument === undefined) {
        throw new TypeError('the text writes no such argument');
    }
    return argument;
}

/** How English writes an argument in a sentence, or `null` where its text writes none. */
function english(given: unknown): unknown {
    const { kind, value } = fields(given, ['kind', 'value']);
    switch (text(kind)) {
        case 'text':
        case 'phrase':
        case 'name':
            return value;
        case 'whole': {
            const whole = BigInt(text(value));
            return [String(whole), said.grouped(whole)];
        }
        case 'decimal':
            return said.decimal(text(value))?.value ?? null;
        case 'instant':
            return said.instant(text(value))?.value ?? null;
        case 'lasting':
            return said.lasted(number(value));
        case 'bytes':
            return said.sized(Number(text(value)));
        case 'list':
            return said.listed(list(value).map(text));
        default:
            throw new TypeError(`no kind of argument written alone ${String(kind)}`);
    }
}
