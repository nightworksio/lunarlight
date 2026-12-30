// A host name as DNS writes it in ASCII, read as the Rust crate `lunarlight-idna` reads one in its
// `host` module: the same names, the same refusals, at the same byte. The packages that take a
// host's name hold it to this one grammar, each with the rules its own standard adds.
//
// It is the grammar of RFC 952 as RFC 1123 (section 2.1) relaxes it: labels of 1 to 63 ASCII
// letters, digits and hyphens, none beginning or ending with a hyphen, parted by dots, at most 253
// bytes in all. The last label is not a number, all digits or `0x` and hexadecimal digits: a URL
// parser reads any host whose last label is one as an IPv4 address, so `10.1` and `api.0x7f` are
// refused rather than read as a name and reached as an address.
//
// A name in another script is written in its ASCII form, its IDNA A-labels, and taken as written:
// nothing is mapped, decoded or normalised.

import { longerThan } from './text.ts';

/** The most bytes of a name, its root's dot left out (RFC 1035, section 2.3.4). */
export const MOST_HOST_BYTES = 253;

/** The most bytes of one label (RFC 1035, section 2.3.4). */
export const MOST_HOST_LABEL_BYTES = 63;

/** What is wrong with a text that is no host name, by its name in every language. */
export type HostNameFault =
    'empty' | 'too_long' | 'empty_label' | 'label_too_long' | 'character' | 'hyphen' | 'numeric';

/** What each fault says of a name, as the end of a sentence. */
const SAYS: Readonly<Record<HostNameFault, string>> = {
    empty: 'is empty',
    too_long: 'is longer than a name is',
    empty_label: 'has an empty label',
    label_too_long: 'has a label longer than a label is',
    character: 'holds a character other than a letter, digit, hyphen or dot',
    hyphen: 'has a label that begins or ends with a hyphen',
    numeric: 'ends in a number, which is read as an address',
};

/**
 * What is wrong with a text refused for `fault`, as a sentence without its full stop and without
 * the byte the fault is at: the words every package that refuses a host's name says it in.
 */
export function hostNameSays(fault: HostNameFault): string {
    return `the host name ${SAYS[fault]}`;
}

/**
 * What a name may hold beside the grammar: the dot of the root after its last label, which a
 * resolver reads and which does not count towards the length; and `*` as its first label where
 * another follows, which a certificate is made out to (RFC 6125, section 6.4.3).
 */
export interface HostRules {
    readonly rooted?: boolean;
    readonly wildcard?: boolean;
}

/**
 * The first fault from the left of `text` as a host name by the grammar and `rules`, and the byte
 * it is at; nothing where it is one. A text longer than any name is refused by its length before
 * it is read.
 */
export function hostNameFault(
    text: string,
    rules: HostRules = {},
): readonly [HostNameFault, number] | undefined {
    const name = rules.rooted === true && text.endsWith('.') ? text.slice(0, -1) : text;
    if (longerThan(name, MOST_HOST_BYTES)) {
        return ['too_long', MOST_HOST_BYTES];
    }
    if (name === '') {
        return ['empty', 0];
    }
    // Every byte before a fault is ASCII, so a byte's place is its place in the text.
    let start = 0;
    const labels = name.split('.');
    for (const [place, label] of labels.entries()) {
        const wild = rules.wildcard === true && place === 0 && label === '*' && labels.length > 1;
        const fault = wild ? undefined : labelFault(label);
        if (fault !== undefined) {
            return [fault[0], start + fault[1]];
        }
        start += label.length + 1;
    }
    const last = name.slice(name.lastIndexOf('.') + 1);
    return isNumberLabel(last) ? ['numeric', name.length - last.length] : undefined;
}

/** Whether `text` is a host name by the grammar alone: no dot of the root, and no wildcard. */
export function isHostName(text: string): boolean {
    return hostNameFault(text) === undefined;
}

/** Whether `label`, the last of a host, is a number as a URL parser reads one. */
export function isNumberLabel(label: string): boolean {
    return /^(?:\d*|0[xX][\da-fA-F]*)$/.test(label);
}

/** The first fault of `label` and the byte of the label it is at, where it is no label. */
function labelFault(label: string): readonly [HostNameFault, number] | undefined {
    if (label === '') {
        return ['empty_label', 0];
    }
    if (label.startsWith('-')) {
        return ['hyphen', 0];
    }
    // How many characters of a label there are before the first that is none, or the end.
    const run = label.search(/[^A-Za-z0-9-]|$/);
    if (run < label.length && run < MOST_HOST_LABEL_BYTES) {
        return ['character', run];
    }
    if (label.length > MOST_HOST_LABEL_BYTES) {
        return ['label_too_long', MOST_HOST_LABEL_BYTES];
    }
    return label.endsWith('-') ? ['hyphen', label.length - 1] : undefined;
}
