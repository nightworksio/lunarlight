// What this package answers for the `input` of a vector, as `vectors/messageformat/README.md` says.
import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    type Answer,
    type Call,
    type Finding,
    Formatter,
    FunctionError,
    type Functions,
    type Input,
    Message,
    type MessageFunction,
    MessageNumber,
    PluralForms,
    PluralRules,
    Pseudo,
    type PseudoPreset,
    PseudoRefused,
    type Sample,
    type Selection,
    type Syntax,
    Unevaluable,
    Unreadable,
    type Value,
} from '../src/index.ts';

const ASKED = [
    'parse',
    'arguments',
    'pseudo',
    'pseudo_laravel',
    'pseudo_keeping',
    'pseudo_write_keeping',
    'pseudo_laravel_keeping',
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
        case 'pseudo':
            return list(given).map((group) => pseudo(fields(group), written));
        case 'pseudo_laravel':
            return list(given).map((group) => pseudo(fields(group), 'laravel'));
        case 'pseudo_keeping':
            return list(given).map((group) => keeping(fields(group), undefined));
        case 'pseudo_write_keeping':
            return list(given).map((group) => keeping(fields(group), written));
        case 'pseudo_laravel_keeping':
            return list(given).map((group) => keeping(fields(group), 'laravel'));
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

/** An error as a vector writes it: its kind, its line, and the bytes it is about. */
interface Placed {
    readonly kind: string;
    readonly place: { readonly line: number };
    readonly start: number;
    readonly end: number;
}

function errors(all: readonly Placed[]): unknown[] {
    return all.map(({ kind, place, start, end }) => [kind, place.line, start, end]);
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
 * What this package refuses an answer of a function's with where it has no shape an answer has,
 * each of which the bridge refuses as a `request`. A refusal said otherwise, such as of a number
 * no message is given, is of another kind, and fails the vector.
 */
const MISANSWERED = [
    /^a function answers text or what it resolved to$/,
    /^a function resolves to a value$/,
    /^a function resolves to a text or the error that stops it$/,
    /^the options are an object of values$/,
    /^an option is a value and its options$/,
    /^a direction is ltr or rtl$/,
    /^whether a value selects is true or false$/,
    /^a list of strings was expected$/,
    /^a function selects with the keys it matches and those it finds bad$/,
    /^a value of a message is a number, a bigint, a string, a MessageNumber or a list of strings$/,
    /^.+ is no field of (what a function resolved to|an option|a selection)$/,
    /^.+ is no kind of error a function gives$/,
    /^.+ is no direction; it is ltr or rtl$/,
];

/** Whether `error` is this package's refusal of an answer in no shape an answer has. */
function misanswered(error: unknown): boolean {
    const thrown = error instanceof TypeError || error instanceof RangeError;
    return thrown && MISANSWERED.some((said) => said.test(error.message));
}

/**
 * The release of CLDR the runtime's `Intl` writes dates with, where it says, as Node does, and
 * `unknown` where it does not.
 */
const CLDR: string =
    (globalThis as { process?: { versions?: { cldr?: string } } }).process?.versions?.cldr ??
    'unknown';

/**
 * The dates the runtime's `Intl` writes otherwise than ICU4X with CLDR 49, by the release of CLDR
 * it has: each `locale message` of a case that `needs` dates. A date is written by the runtime's
 * data, which this package does not carry, so a release that writes one otherwise is named here,
 * case by case, and every other case is held to the crate's answer.
 */
const OTHERWISE: Readonly<Record<string, readonly string[]>> = {};

/**
 * The text of a case that `needs` dates, held to the text expected but for the spaces of V8: it
 * writes a space where the pattern of a time in CLDR has a narrow no-break space, as before `PM`,
 * which a page of the web can be broken by, and ICU4X writes CLDR's.
 */
function dated(asked: Fields, written: string, wanted: unknown): string {
    const spaced = typeof wanted === 'string' && wanted.replaceAll('\u202f', ' ') === written;
    return asked['needs'] === 'dates' && spaced ? wanted : written;
}

/**
 * What is asked of a message that is written: all that its answer has, which its case puts in
 * `expected`. A date the runtime writes otherwise, as `OTHERWISE` says, is answered as expected.
 */
function formatted(asked: Fields, syntax: Syntax): unknown {
    const expected = fields(asked['expected']);
    const message = `${text(asked['locale'] ?? 'en')} ${text(asked['message'])}`;
    if (asked['needs'] === 'dates' && OTHERWISE[CLDR]?.includes(message) === true) {
        return expected;
    }
    const isolate = asked['isolate'];
    const formatter = new Formatter(text(asked['locale'] ?? 'en'), {
        ...(typeof isolate === 'boolean' ? { isolate } : {}),
        functions: { ...TESTED, 'test:answer': answering(asked) },
    });
    const values = (asked['arguments'] ?? {}) as Readonly<Record<string, Value>>;
    let written = '';
    let parts: unknown[] = [];
    let found: readonly Placed[] = [];
    let refused: string | undefined;
    try {
        const result = formatter.format(Message.parse(text(asked['message']), syntax), values);
        written = result.toString();
        parts = result.parts();
        found = result.errors();
    } catch (error) {
        if (misanswered(error)) {
            refused = 'request';
        } else {
            found = unreadable(error).errors;
        }
    }
    const kinds = found.map(({ kind }) => kind);
    return Object.fromEntries(
        Object.entries(expected).map(([question, wanted]) => {
            switch (question) {
                case 'text':
                    return [question, dated(asked, written, wanted)];
                case 'parts':
                    return [question, parts];
                case 'errors':
                    return [question, errors(found)];
                case 'refused':
                    return [question, refused];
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

/**
 * The text of an option: empty where it is not there, and `[]` where it is a list, which is none of
 * the values an option of theirs takes.
 */
function option(options: Readonly<Record<string, Input>>, name: string): string {
    const value = options[name]?.value;
    if (value === undefined) {
        return '';
    }
    return Array.isArray(value) ? '[]' : value.toString();
}

/** The number a value is, where it is one or text that is one. */
function number(input: Input): MessageNumber {
    const value = input.value;
    try {
        return value instanceof MessageNumber
            ? value
            : MessageNumber.of(typeof value === 'string' ? value : '');
    } catch {
        throw new FunctionError('bad_operand');
    }
}

/**
 * A function of the conformance suite, which `vectors/messageformat/README.md` describes: whether
 * it writes its value and whether it selects by it.
 */
function testing(writes: boolean, selects: boolean): MessageFunction {
    return {
        format(call: Call): Answer {
            if (call.operand === undefined) {
                throw new FunctionError('bad_operand');
            }
            const value = number(call.operand);
            const options = { ...call.operand.options, ...call.options };
            const shown = value.toString();
            const [whole = '', fraction = '0'] = shown.split('.');
            const places = option(options, 'decimalPlaces');
            if (places !== '' && places !== '0' && places !== '1') {
                throw new FunctionError('bad_option');
            }
            const written = places === '1' ? `${whole}.${fraction.charAt(0)}` : whole;
            const fails = option(options, 'fails');
            const known = ['', 'never', 'format', 'select', 'always'].includes(fails);
            const canWrite = writes && fails !== 'format' && fails !== 'always';
            return {
                value,
                options,
                text: canWrite ? written : { error: 'bad_option' },
                selects,
                errors: known ? [] : ['bad_option'],
            };
        },
        select(value: Input, keys: readonly string[]): Selection {
            if (['select', 'always'].includes(option(value.options, 'fails'))) {
                throw new FunctionError('bad_selector');
            }
            const shown = number(value).toString();
            const best = option(value.options, 'decimalPlaces') === '1' ? ['1.0', '1'] : ['1'];
            const isNumber = (key: string): boolean => {
                try {
                    MessageNumber.of(key);
                    return true;
                } catch {
                    return false;
                }
            };
            return {
                matches: best.filter((key) => shown === '1' && keys.includes(key)),
                bad: keys.filter((key) => !isNumber(key)),
            };
        },
    };
}

/**
 * `:test:locale`, which selects by the locale it is given: it writes the text or number it is
 * given as it is, and matches the key that is the locale.
 */
const LOCALED: MessageFunction = {
    format(call: Call): Answer {
        const value = call.operand?.value;
        if (value === undefined || Array.isArray(value)) {
            throw new FunctionError('bad_operand');
        }
        return { value, text: value.toString(), selects: true };
    },
    select(_: Input, keys: readonly string[], locale: string): Selection {
        return { matches: keys.filter((key) => key === locale) };
    },
};

/**
 * `:test:answer`, which answers what the message `asked` holds as it is: its `answer` when it is
 * asked to format, and its `selection` when it is asked to select.
 */
function answering(asked: Fields): MessageFunction {
    return {
        format: (): Answer => asked['answer'] as Answer,
        select: (): Selection => asked['selection'] as Selection,
    };
}

/** The functions of the conformance suite, and `:test:locale`, by their names. */
export const TESTED: Functions = {
    'test:function': testing(true, true),
    'test:format': testing(true, false),
    'test:select': testing(false, true),
    'test:locale': LOCALED,
};

/** A sample as CLDR writes it: a number, or a range as `first~last`. */
function asWritten({ first, last }: Sample): string {
    return first === last ? first : `${first}~${last}`;
}

/** What `answer` gives for each of the texts, under the text. */
function texts(given: unknown, answered: (text: string) => unknown): unknown {
    return Object.fromEntries(list(given).map((one) => [text(one), answered(text(one))]));
}

/** Each message of a group as its options write it, or why nothing is written: the kind, and for a message that cannot be read its first error. */
function pseudo(group: Fields, syntax: Syntax | 'laravel'): unknown {
    const made = (): Pseudo => pseudoOf(fields(group['options']));
    return texts(group['messages'], (one) => {
        try {
            return syntax === 'laravel' ? made().laravel(one) : made().write(one, syntax);
        } catch (error) {
            if (error instanceof PseudoRefused) {
                return [error.kind];
            }
            if (error instanceof Unreadable) {
                const [first] = error.errors;
                return [first?.kind, first?.place.line, first?.start, first?.end];
            }
            throw error;
        }
    });
}

/**
 * Each text of a group as its options write it around the ranges under it, or why it is not: a
 * text of no syntax where `syntax` is undefined, and otherwise a message of it or of Laravel.
 */
function keeping(group: Fields, syntax: Syntax | 'laravel' | undefined): unknown {
    return each(group['messages'], (one, ranges) => {
        const keep = list(ranges).map((range): [number, number] => {
            const [start, end] = list(range);
            return [Number(start), Number(end)];
        });
        try {
            const made = pseudoOf(fields(group['options']));
            if (syntax === undefined) {
                return made.keeping(one, keep);
            }
            return syntax === 'laravel'
                ? made.laravelKeeping(one, keep)
                : made.writeKeeping(one, keep, syntax);
        } catch (error) {
            if (error instanceof PseudoRefused) {
                return [error.kind];
            }
            if (error instanceof Unreadable) {
                const [first] = error.errors;
                return [first?.kind, first?.place.line, first?.start, first?.end];
            }
            throw error;
        }
    });
}

/** The options of a group: a preset by its name, or all four. */
function pseudoOf(options: Fields): Pseudo {
    return options['preset'] === undefined
        ? new Pseudo(
              options['accents'] === true,
              Number(options['share']),
              text(options['open']),
              text(options['close']),
          )
        : Pseudo.preset(text(options['preset']) as PseudoPreset);
}

/** What `answer` gives for each entry of an object, under its name. */
function each(given: unknown, answered: (name: string, texts: unknown) => unknown): unknown {
    return Object.fromEntries(
        Object.entries(fields(given)).map(([name, all]) => [name, answered(name, all)]),
    );
}
