// The value of an attribute, in the types CloudEvents gives one, and the rules of a name and of a
// text.

import { holdsControl, wholeWithin } from '@nightworksio/lunarlight-shared';

import { CloudEventError } from './error.ts';

/**
 * The most characters of an attribute's name. CloudEvents asks that a name is not over 20 and does
 * not forbid one, so a longer name is read, up to a length that names nothing any more.
 */
export const MOST_NAME_BYTES = 64;

/**
 * The value of an extension attribute: a boolean, a whole number of 32 bits, or a text.
 *
 * CloudEvents has bytes, a URI and a moment too, and writes each as a text: bytes in base64, a
 * moment as RFC 3339 does. Which of them a text is, only the extension's definition says. An event
 * sent in HTTP's binary mode has a text for every value, `5` and `true` among them.
 */
export type Value = boolean | number | string;

/** The whole numbers an attribute holds: 32 bits, with a sign. */
const [LEAST, MOST] = [-2_147_483_648, 2_147_483_647];

/** What no text holds beside a control character: a noncharacter and half of a pair. */
const NO_CHARACTER = /[\p{Noncharacter_Code_Point}\p{Cs}]/u;

/** A whole number as the integer of a number of JSON is written. */
const INTEGER = /^-?(?:0|[1-9]\d*)$/;

/** `name`, held to be lower-case letters and digits of ASCII, at least one and not too many. */
export function named(name: string): void {
    if (name.length > MOST_NAME_BYTES || !/^[a-z0-9]+$/.test(name)) {
        throw new CloudEventError('name');
    }
}

/**
 * `value`, of the attribute `name`, held to be one: a whole number within 32 bits, and a text of
 * the characters CloudEvents allows.
 */
export function held(name: string, value: Value): Value {
    if (typeof value === 'string') {
        if (holdsControl(value) || NO_CHARACTER.test(value)) {
            throw new CloudEventError('characters', name);
        }
    } else if (typeof value === 'number') {
        if (!wholeWithin(value, LEAST, MOST)) {
            throw new CloudEventError('type', name);
        }
        // Adding 0 takes the sign off a negative zero, which is no other number here.
        return value + 0;
    }
    return value;
}

/** The text of the attribute `name`, held to be there and to hold what a text may. */
export function written(name: string, text: string): string {
    if (text === '') {
        throw new CloudEventError('empty', name);
    }
    held(name, text);
    return text;
}

/** The whole number the number `text` of JSON writes, or a refusal of the attribute `name`. */
export function integer(name: string, text: string): Value {
    return held(name, INTEGER.test(text) ? Number(text) : Number.NaN);
}
