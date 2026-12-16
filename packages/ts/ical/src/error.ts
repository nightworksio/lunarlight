// Why a calendar is not read or not written, by the name each reason has in every language, and the
// words the Rust crate says it in.

import { numbered } from '@nightworksio/lunarlight-bytes';

/** Why a calendar is not read or not written. */
export type Reason =
    | 'too_large'
    | 'line_too_long'
    | 'too_many_components'
    | 'too_many_properties'
    | 'too_many_params'
    | 'too_deep'
    | 'not_text'
    | 'syntax'
    | 'unclosed'
    | 'mismatched'
    | 'outside'
    | 'empty'
    | 'not_calendar'
    | 'several'
    | 'value'
    | 'end_and_duration'
    | 'zone'
    | 'year'
    | 'name'
    | 'control';

/** What each reason says, without where or how much, in the order the Rust crate declares them. */
const WORDS: Readonly<Record<Reason, string>> = {
    too_large: 'the file is larger than is read',
    line_too_long: 'a line is longer than is read',
    too_many_components: 'the file has more components than are read',
    too_many_properties: 'the file has more properties than are read',
    too_many_params: 'the file has more parameter values than are read',
    too_deep: 'components nest deeper than is read',
    not_text: 'a line is not UTF-8',
    syntax: 'a line is not a content line',
    unclosed: 'a component is not ended',
    mismatched: 'an END ends no component begun',
    outside: 'a property is outside every component',
    empty: 'the file holds no calendar',
    not_calendar: 'a component outside every other is not a VCALENDAR',
    several: 'the file holds more than one calendar',
    value: 'a value cannot be read or written as its type',
    end_and_duration: 'an event has both an end and a duration',
    zone: 'a time zone is neither defined nor known',
    year: 'a time is outside the years 0 to 9999',
    name: 'a name is not letters, digits and -',
    control: 'a value holds a control character',
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = Object.entries(WORDS) as [
    Reason,
    string,
][];

/** What `reason` says, without where or how much. */
export function says(reason: Reason): string {
    return WORDS[reason];
}

/** What each limit counts where it is not bytes, as one and as many: `1 level`, `2 levels`. */
const UNITS: Readonly<Partial<Record<Reason, readonly [string, string]>>> = {
    too_many_components: ['component', 'components'],
    too_many_properties: ['property', 'properties'],
    too_many_params: ['value', 'values'],
    too_deep: ['level', 'levels'],
};

/** `, which is 1 level`, `, which is 2 levels`: the limit `kind` names, or nothing. */
function limit(kind: Reason, most: number | undefined): string {
    if (most === undefined) {
        return '';
    }
    const [one, many] = UNITS[kind] ?? ['byte', 'bytes'];
    return `, which is ${numbered(most, one, many)}`;
}

/**
 * Why a calendar was refused, and where. It holds nothing of the file: a value may be anything its
 * author wrote, a credential included, and an error is the thing most often printed.
 */
export class IcalError extends Error {
    override readonly name = 'IcalError';
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /**
     * The line it is on, counted from one: the line the content line that is refused starts on,
     * before its folds are joined. Nothing for what is about the whole file, and for every refusal
     * to write.
     */
    readonly line: number | undefined;
    /** The limit the file passed, for a reason that is one. */
    readonly most: number | undefined;

    /** @internal */
    constructor(kind: Reason, line?: number, most?: number) {
        super(
            (line === undefined ? '' : `line ${String(line)}: `) + says(kind) + limit(kind, most),
        );
        this.kind = kind;
        this.line = line;
        this.most = most;
    }
}
