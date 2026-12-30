// The rule of a header, read as the Rust crate `lunarlight-http` reads one in its `Headers`: the same
// headers, the same refusals, at the same byte. The packages that write a header, or keep what one
// will carry, hold it to this one rule, each with an error of its own.

import { utf8 } from './text.ts';

/** What of a header is refused, and the byte of its name or its value the fault is at. */
export interface HeaderFault {
    readonly kind: 'name' | 'value';
    readonly at: number;
}

/**
 * Why the header `name: value` cannot be written as one header, or nothing where it can.
 *
 * The name is a token of RFC 9110 (section 5.6.2). The value is a field-value of it (section 5.5)
 * in ASCII: no control character but a tab, no space or tab at either end, and no character past
 * ASCII. The name is read first, and the fault is at the first character that breaks the rule.
 */
export function headerFault(name: string, value: string): HeaderFault | undefined {
    // The leftmost of a space or a tab first, a character that is neither printable ASCII nor a
    // space or a tab, or a space or a tab last.
    return faultOf(name, value, /(?:^[ \t])|[^\t\x20-\x7e]|(?:[ \t]$)/);
}

/**
 * Why `name: value` is no header of RFC 9110 at all, or nothing where it is one: the rule of
 * {@link headerFault} without its bound to ASCII, for a header that was received, whose value may
 * hold obs-text.
 */
export function receivedHeaderFault(name: string, value: string): HeaderFault | undefined {
    // The leftmost of a space or a tab first, a control character but a tab, or a space or a tab
    // last.
    return faultOf(name, value, /(?:^[ \t])|[\0-\x08\x0a-\x1f\x7f]|(?:[ \t]$)/);
}

/**
 * The first fault of the header `name: value`: a name that is no token, or the leftmost character of
 * the value `refused` finds, its place counted in UTF-8.
 */
function faultOf(name: string, value: string, refused: RegExp): HeaderFault | undefined {
    const named = name === '' ? 0 : /[^!#$%&'*+\-.^_`|~0-9A-Za-z]/.exec(name)?.index;
    if (named !== undefined) {
        return { kind: 'name', at: named };
    }
    const at = refused.exec(value)?.index;
    return at === undefined ? undefined : { kind: 'value', at: utf8(value.slice(0, at)).length };
}
