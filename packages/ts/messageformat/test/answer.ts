// What this package answers for the `input` of a vector, as `vectors/messageformat/README.md` says.
import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    type Answer,
    type Call,
    type FunctionErrorKind,
    type Finding,
    Formatter,
    Message,
    MessageNumber,
    PluralForms,
    PluralRules,
    type Sample,
    type Syntax,
    Unevaluable,
    Unreadable,
    type Value,
} from '../src/index.ts';

const ASKED = [
    'parse',
    'arguments',
    'check',
    'compare',
    'format',
    'cardinal',
    'ordinal',
    'plural_forms',
    'plural_header',
    'plural_evaluate',
    'plural_categories',
    'plural_samples',
];

/** What this package answers for `input`: an answer for each text, under it. */
export function answer(input: Fields): unknown {
    const { syntax, ...rest } = fields(input, [...ASKED, 'syntax']);
    const written: Syntax = syntax === 'mf1' ? 'mf1' : 'mf2';
    const read = (one: string): Message => Message.parse(one, written);
    const [asked, given] = Object.entries(rest)[0] ?? [];
    switch (asked) {
        case 'parse':
            return texts(given, (one) => parsed(one, written));
        case 'arguments':
            return texts(given, (one) =>
                Object.fromEntries(
                    read(one)
                        .arguments()
                        .map(({ name, kinds, start, end }) => [name, [kinds, start, end]]),
                ),
            );
        case 'check':
            return each(given, (locale, all) =>
                texts(all, (one) => findings(read(one).check(locale))),
            );
        case 'compare':
            return each(given, (source, all) =>
                texts(all, (one) => findings(read(one).compare(read(source)))),
            );
        case 'format':
            return list(given).map((one) => formatted(fields(one), written));
        case 'cardinal':
            return each(given, (locale, all) =>
                texts(all, (one) => PluralRules.cardinal(locale).category(one)),
            );
        case 'ordinal':
            return each(given, (locale, all) =>
                texts(all, (one) => PluralRules.ordinal(locale).category(one)),
            );
        case 'plural_forms':
            return texts(given, (one) => forms(() => PluralForms.parse(one)));
        case 'plural_header':
            return texts(given, (one) => forms(() => PluralForms.fromHeader(one)));
        case 'plural_evaluate':
            return each(given, (value, all) => {
                const header = PluralForms.parse(value);
                return texts(all, (count) => evaluated(header, count));
            });
        case 'plural_samples':
            return each(given, (kind, all) =>
                texts(all, (locale) => {
                    const rules =
                        kind === 'cardinal'
                            ? PluralRules.cardinal(locale)
                            : PluralRules.ordinal(locale);
                    return Object.fromEntries(
                        rules.samples().map(([category, samples]) => [
                            category,
                            {
                                integers: samples.integers.map(asWritten),
                                more_integers: samples.moreIntegers,
                                decimals: samples.decimals.map(asWritten),
                                more_decimals: samples.moreDecimals,
                            },
                        ]),
                    );
                }),
            );
        case 'plural_categories':
            return each(given, (locale, all) =>
                texts(all, (value) => {
                    const mapping = PluralForms.parse(value).categories(locale);
                    return {
                        forms: mapping.forms,
                        names: mapping.names,
                        findings: mapping.findings.map((finding) =>
                            Object.values(finding as Readonly<Record<string, unknown>>).filter(
                                (field) => field !== undefined,
                            ),
                        ),
                    };
                }),
            );
        default:
            throw new TypeError('the vector asks nothing');
    }
}

/** `true`, or the errors of a message that cannot be read. */
function parsed(one: string, syntax: Syntax): unknown {
    try {
        Message.parse(one, syntax);
        return true;
    } catch (error) {
        return errors(unreadable(error).errors);
    }
}

/** What `asked` throws, where it is an {@link Unreadable}, which nothing else may be. */
function unreadable(error: unknown): Unreadable {
    if (error instanceof Unreadable) {
        return error;
    }
    throw error;
}

function errors(all: readonly { kind: string; start: number; end: number }[]): unknown[] {
    return all.map(({ kind, start, end }) => [kind, start, end]);
}

function findings(all: readonly Finding[]): unknown[] {
    return all.map(({ kind, name, start, end, meant }) =>
        meant === undefined ? [kind, name, start, end] : [kind, name, start, end, meant],
    );
}

/** A header as it is written back, or its error, or nothing where there is no header. */
function forms(read: () => PluralForms | undefined): unknown {
    try {
        return read()?.toString() ?? null;
    } catch (error) {
        return errors(unreadable(error).errors)[0];
    }
}

/** The value of `header` for `count` and the form gettext takes, or why `count` is no count. */
function evaluated(header: PluralForms, count: string): unknown {
    let value: string;
    try {
        value = header.evaluate(count).toString();
    } catch (error) {
        if (error instanceof Unevaluable) {
            value = error.kind;
        } else if (error instanceof RangeError) {
            const refused = refusal(() => header.form(count));
            if (refused !== error.message) {
                throw new Error(`the form of ${count} is refused otherwise`);
            }
            return error.message;
        } else {
            throw error;
        }
    }
    return [value, header.form(count)];
}

/** The message `asked` refuses with, which it must. */
function refusal(asked: () => unknown): string {
    try {
        asked();
    } catch (error) {
        return (error as Error).message;
    }
    throw new Error('what was asked was answered');
}

/**
 * What is asked of a message that is written: all that its answer has, which its case puts in
 * `expected`. Where the answer needs the data of how a locale writes something, this package
 * answers what is expected, as the vectors' README says.
 */
function formatted(asked: Fields, syntax: Syntax): unknown {
    const expected = fields(asked['expected']);
    if (asked['needs'] !== undefined && !Formatter.localizes()) {
        return expected;
    }
    const isolate = asked['isolate'];
    const formatter = new Formatter(text(asked['locale'] ?? 'en'), {
        ...(typeof isolate === 'boolean' ? { isolate } : {}),
        functions: tested,
    });
    const values = (asked['arguments'] ?? {}) as Readonly<Record<string, Value>>;
    let written = '';
    let parts: unknown[] = [];
    let found: readonly { kind: string; start: number; end: number }[];
    try {
        const result = formatter.format(Message.parse(text(asked['message']), syntax), values);
        written = result.toString();
        parts = result.parts();
        found = result.errors();
    } catch (error) {
        found = unreadable(error).errors;
    }
    const kinds = found.map(({ kind }) => kind);
    return Object.fromEntries(
        Object.entries(expected).map(([question, wanted]) => {
            switch (question) {
                case 'text':
                    return [question, written];
                case 'parts':
                    return [question, parts];
                case 'errors':
                    return [question, errors(found)];
                case 'an_error':
                    return [
                        question,
                        list(wanted).some((kind) => kinds.includes(text(kind))) ? wanted : kinds,
                    ];
                default:
                    throw new TypeError(`${question} is nothing to ask`);
            }
        }),
    );
}

/** The functions of the conformance suite, which `vectors/messageformat/README.md` describes. */
export function tested(name: string, call: Call): Answer | FunctionErrorKind | undefined {
    const does: Readonly<Record<string, readonly [boolean, boolean]>> = {
        'test:function': [true, true],
        'test:format': [true, false],
        'test:select': [false, true],
    };
    const [writes, chooses] = does[name] ?? [];
    if (writes === undefined || chooses === undefined) {
        return undefined;
    }
    const operand = call.operand;
    if (operand === undefined) {
        return 'bad_operand';
    }
    let number: MessageNumber;
    try {
        const value = operand.value;
        number =
            value instanceof MessageNumber
                ? value
                : MessageNumber.of(typeof value === 'string' ? value : '');
    } catch {
        return 'bad_operand';
    }
    const options: Record<string, string> = { ...operand.options, ...call.options };
    const shown = number.toString();
    const [whole = '', fraction = '0'] = shown.split('.');
    const places = options['decimalPlaces'] ?? '';
    if (places !== '' && places !== '0' && places !== '1') {
        return 'bad_option';
    }
    const one = places === '1';
    const written = one ? `${whole}.${fraction.charAt(0)}` : whole;
    const keys = shown === '1' ? (one ? ['1.0', '1'] : ['1']) : [];
    const fails = options['fails'] ?? '';
    const known = ['', 'never', 'format', 'select', 'always'].includes(fails);
    const canWrite = writes && fails !== 'format' && fails !== 'always';
    const canChoose = chooses && fails !== 'select' && fails !== 'always';
    return {
        value: number,
        options,
        ...(canWrite ? { text: written } : { textError: 'bad_option' as const }),
        ...(canChoose ? { chooses: keys } : {}),
        errors: known ? [] : (['bad_option'] as const),
    };
}

/** A sample as CLDR writes it: a number, or a range as `first~last`. */
function asWritten({ first, last }: Sample): string {
    return first === last ? first : `${first}~${last}`;
}

/** What `answer` gives for each of the texts, under the text. */
function texts(given: unknown, answered: (text: string) => unknown): unknown {
    return Object.fromEntries(list(given).map((one) => [text(one), answered(text(one))]));
}

/** What `answer` gives for each entry of an object, under its name. */
function each(given: unknown, answered: (name: string, texts: unknown) => unknown): unknown {
    return Object.fromEntries(
        Object.entries(fields(given)).map(([name, all]) => [name, answered(name, all)]),
    );
}
