// Why a calendar is not read or not written, by the name each reason has in every language, and the
// words the Rust crate says it in.

import { onLine, type Place } from '@nightworksio/lunarlight-lines';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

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
    | 'control'
    | 'recurrence';

/** What each reason says, without where or how much, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Reason, () => Message>> = {
    too_large: () => messages.kindTooLarge(),
    line_too_long: () => messages.kindLineTooLong(),
    too_many_components: () => messages.kindTooManyComponents(),
    too_many_properties: () => messages.kindTooManyProperties(),
    too_many_params: () => messages.kindTooManyParams(),
    too_deep: () => messages.kindTooDeep(),
    not_text: () => messages.kindNotText(),
    syntax: () => messages.kindSyntax(),
    unclosed: () => messages.kindUnclosed(),
    mismatched: () => messages.kindMismatched(),
    outside: () => messages.kindOutside(),
    empty: () => messages.kindEmpty(),
    not_calendar: () => messages.kindNotCalendar(),
    several: () => messages.kindSeveral(),
    value: () => messages.kindValue(),
    end_and_duration: () => messages.kindEndAndDuration(),
    zone: () => messages.kindZone(),
    year: () => messages.kindYear(),
    name: () => messages.kindName(),
    control: () => messages.kindControl(),
    recurrence: () => messages.kindRecurrence(),
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = Object.entries(SAID).map(
    ([name, message]) => [name as Reason, message().english] as const,
);

/** What `reason` says, without where or how much. */
export function says(reason: Reason): string {
    return SAID[reason]().english;
}

/** The message that says how many of what is read, where a limit counts no bytes. */
const COUNTED: Readonly<Partial<Record<Reason, (what: Message, most: number) => Message>>> = {
    too_many_components: messages.partComponents,
    too_many_properties: messages.partProperties,
    too_many_params: messages.partValues,
    too_deep: messages.partLevels,
};

/** `what`, and `, which is 1 level`: the limit `kind` names, where the file passed one. */
function within(what: Message, kind: Reason, most: number | undefined): Message {
    return most === undefined ? what : (COUNTED[kind] ?? messages.partBytes)(what, most);
}

/**
 * Why a calendar was refused, and where. It holds nothing of the file: a value may be anything its
 * author wrote, a credential included, and an error is the thing most often printed.
 */
export class IcalError extends Error implements Says {
    override readonly name = 'IcalError';
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /**
     * Where it is: the first byte of the content line that is refused, counted from the start of
     * the file, a byte order mark among them, and the line that content line starts on, before its
     * folds are joined. A content line is the unit a refusal is about, and its folds would make a
     * byte within it a byte of one fold or another. Nothing for what is about the whole file, for a
     * component or a property made rather than read, and for every refusal to write.
     */
    readonly place: Place | undefined;
    /** The byte of its {@link place}, counted from 0. */
    readonly at: number | undefined;
    /** The line of its {@link place}, counted from one. */
    readonly line: number | undefined;
    /** The limit the file passed, for a reason that is one. */
    readonly most: number | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: Reason, place?: Place, most?: number) {
        const fault = within(SAID[kind](), kind, most);
        const message = place === undefined ? fault : onLine(place.line, fault);
        super(message.english);
        this.kind = kind;
        this.place = place;
        this.at = place?.offset;
        this.line = place?.line;
        this.most = most;
        this.said = message.said;
    }
}
