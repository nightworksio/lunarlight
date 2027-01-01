// The vectors of `vectors/idna/`, whose shapes are written at the head of
// `crates/lunarlight-idna/tests/vectors.rs`. Punycode and the grammar of a host's name are `shared`',
// the one copy of each in TypeScript, for this package and every other.
import { expect, test } from 'vitest';

import {
    fromPoints,
    fromPunycode,
    hostNameFault,
    points,
    punycode,
} from '@nightworksio/lunarlight-shared';

import { vectorsOf } from '../../tools/files.ts';
import {
    type Fields,
    failures,
    fields,
    kinded,
    list,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import {
    type Options,
    STRICT,
    aLabel,
    bidiDomain,
    toAscii,
    toUnicode,
    uLabel,
} from '../src/index.ts';

/** No rule on, and nontransitional. */
const NO_RULE: Options = {
    checkHyphens: false,
    checkBidi: false,
    checkJoiners: false,
    useStd3AsciiRules: false,
    transitionalProcessing: false,
    verifyDnsLength: false,
};

/** Each rule by the name the vectors give it. */
const RULES: Readonly<Record<string, keyof Options>> = {
    check_hyphens: 'checkHyphens',
    check_bidi: 'checkBidi',
    check_joiners: 'checkJoiners',
    use_std3_ascii_rules: 'useStd3AsciiRules',
    transitional_processing: 'transitionalProcessing',
    verify_dns_length: 'verifyDnsLength',
};

/** The options that have on the rules `named` names, and no other. */
function options(named: unknown): Options {
    return list(named).reduce<Options>((on, name) => {
        const rule = RULES[text(name)];
        if (rule === undefined) {
            throw new TypeError(`${text(name)} is no rule`);
        }
        return { ...on, [rule]: true };
    }, NO_RULE);
}

/** What `read` answers, or `null` where it refuses. */
function taken(read: () => string): string | null {
    try {
        return read();
    } catch {
        return null;
    }
}

/** The text `codes` write, or `null` for none. */
function written(codes: readonly number[] | undefined): string | null {
    return codes === undefined ? null : fromPoints(codes);
}

/** What answers each kind of case, by the directories its path begins with. */
const ANSWERS: Readonly<Record<string, (input: Fields) => unknown>> = {
    host,
    label: (input) => uLabel(points(only(input, 'label'))),
    'a-label': (input) => written(aLabel(only(input, 'label'))),
    bidi: (input) =>
        bidiDomain(list(fields(input, ['labels'])['labels']).map((label) => points(text(label)))),
    'punycode/encode': (input) => punycode(points(only(input, 'text'))) ?? null,
    'punycode/decode': (input) => written(fromPunycode(only(input, 'text'))),
    'to-ascii': (input) => named(input, toAscii),
    'to-unicode': (input) => named(input, toUnicode),
    'unicode/read': (input) => {
        const transitional = { ...STRICT, transitionalProcessing: true };
        return list(fields(input, ['names'])['names'])
            .map(text)
            .map((name) => [
                taken(() => toUnicode(name, STRICT)),
                taken(() => toAscii(name, STRICT)),
                taken(() => toAscii(name, transitional)),
            ]);
    },
    'unicode/normalized': (input) =>
        list(fields(input, ['texts'])['texts'])
            .map(text)
            .map((each) => taken(() => toUnicode(each, NO_RULE))),
};

/** The text at `name` of an input that holds nothing else. */
function only(input: Fields, name: string): string {
    return text(fields(input, [name])[name]);
}

/** What `read` makes of the name of a case, held to the rules it names. */
function named(input: Fields, read: (name: string, rules: Options) => string): string {
    const { name, options: rules } = fields(input, ['name', 'options']);
    return read(text(name), options(rules));
}

/** What a case of the kind its input names is answered with. */
function answer({ kind, ...input }: Fields): unknown {
    const answered = ANSWERS[text(kind)];
    if (answered === undefined) {
        throw new TypeError(`${text(kind)} is no kind of case`);
    }
    return answered(input);
}

/** A rule of a vector of `vectors/idna/host/`, which is `false` where it is left out. */
function rule(value: unknown): boolean {
    if (value !== undefined && typeof value !== 'boolean') {
        throw new TypeError(`${JSON.stringify(value)} is no rule`);
    }
    return value === true;
}

/** A host's name refused, by its fault and the byte it is at, as the vectors name them. */
class HostRefused extends Error {
    readonly kind: string;
    readonly at: number;

    constructor(kind: string, at: number) {
        super(`${kind} at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}

/**
 * What `hostNameFault` answers for the `text` and the rules of a vector of `vectors/idna/host/`,
 * whose shape is written at the head of `crates/lunarlight-idna/tests/vectors.rs`: `true` where it
 * is a host name, and its fault and byte where it is none.
 */
function host(input: Fields): true {
    const given = fields(input, ['text', 'rooted', 'wildcard']);
    const fault = hostNameFault(text(given['text']), {
        rooted: rule(given['rooted']),
        wildcard: rule(given['wildcard']),
    });
    if (fault !== undefined) {
        throw new HostRefused(...fault);
    }
    return true;
}

test('every vector is answered as the crate answers it', async () => {
    // Punycode's two ways and Unicode's two files are each a kind of their own.
    const all = kinded(vectorsOf('idna'), (path) => (/^(?:punycode|unicode)\//.test(path) ? 2 : 1));
    expect(new Set(all.map(({ input }) => input['kind']))).toEqual(new Set(Object.keys(ANSWERS)));
    expect(await failures(all, answer, placesNamed('at'))).toEqual([]);
});

test('a vector this runner does not know is refused', () => {
    expect(() => host({ text: 'a', port: 1 })).toThrow('does not know how to answer port');
    expect(() => host({ text: 'a', rooted: 'yes' })).toThrow('is no rule');
    expect(() => answer({ kind: 'else' })).toThrow('else is no kind of case');
    expect(() => options(['check_all'])).toThrow('check_all is no rule');
});
