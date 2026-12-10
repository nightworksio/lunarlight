// A host name, read as the Rust crate `lunarlight-http` reads one: the same names, the same
// refusals, at the same byte.
//
// It is the grammar of RFC 952 as RFC 1123 (section 2.1) relaxes it: labels of 1 to 63 ASCII
// letters, digits and hyphens, none beginning or ending with a hyphen, parted by dots, at most 253
// bytes in all. The last label is not a number, all digits or `0x` and hexadecimal digits: a URL
// parser reads any host whose last label is one as an IPv4 address, so `10.1` and `api.0x7f` are
// refused rather than read as a name and reached as an address.
//
// A name in another script is written in its ASCII form, its IDNA A-labels, and taken as written:
// nothing is mapped, decoded or normalised. One dot after the last label is the root; it is kept,
// does not count towards the length, and is no part of comparing.

import { longerThan } from '@nightworksio/lunarlight-bytes';

import { customary, specialUse } from './special.ts';

/** The most bytes of a name, its root's dot left out (RFC 1035, section 2.3.4). */
export const MOST_BYTES = 253;

/** The most bytes of one label (RFC 1035, section 2.3.4). */
export const MOST_LABEL_BYTES = 63;

/** What is wrong with a text that is no host name, by its name in every language. */
export type HostNameFault =
    'empty' | 'too_long' | 'empty_label' | 'label_too_long' | 'character' | 'hyphen' | 'numeric';

/** What each fault says, as a sentence without its full stop. */
const SAYS: Readonly<Record<HostNameFault, string>> = {
    empty: 'is empty',
    too_long: 'is longer than a name is',
    empty_label: 'has an empty label',
    label_too_long: 'has a label longer than a label is',
    character: 'holds a character other than a letter, digit, hyphen or dot',
    hyphen: 'has a label that begins or ends with a hyphen',
    numeric: 'ends in a number, which is read as an address',
};

/** Why a text is no host name: the first fault from the left, and the byte it is at. */
export class HostNameError extends Error {
    override readonly name = 'HostNameError';
    /** The fault's name, the same in every language. */
    readonly kind: HostNameFault;
    /** The byte the fault is at, counted from 0 in the text's UTF-8. */
    readonly at: number;

    /** @internal */
    constructor(kind: HostNameFault, at: number) {
        super(`the host name ${SAYS[kind]}, at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}

/**
 * A host name, such as `api.example`, kept as it was written; its case is folded only to compare.
 */
export class HostName {
    readonly #written: string;

    private constructor(written: string) {
        this.#written = written;
    }

    /**
     * `text`, where it is a host name.
     *
     * @throws {HostNameError} naming the first fault from the left and the byte it is at; a text
     * longer than any name is refused by its length before it is read
     */
    static of(text: string): HostName {
        const name = unrooted(text);
        if (longerThan(name, MOST_BYTES)) {
            throw new HostNameError('too_long', MOST_BYTES);
        }
        if (name === '') {
            throw new HostNameError('empty', 0);
        }
        // Every byte before a fault is ASCII, so a byte's place is its place in the text.
        let start = 0;
        const labels = name.split('.');
        for (const label of labels) {
            const fault = labelFault(label);
            if (fault !== undefined) {
                throw new HostNameError(fault[0], start + fault[1]);
            }
            start += label.length + 1;
        }
        const last = name.slice(name.lastIndexOf('.') + 1);
        if (numeric(last)) {
            throw new HostNameError('numeric', name.length - last.length);
        }
        return new HostName(text);
    }

    /** Whether `text` is a host name. */
    static is(text: string): boolean {
        try {
            HostName.of(text);
            return true;
        } catch {
            return false;
        }
    }

    /** The name as it was written, with its root's dot where it has one. */
    toString(): string {
        return this.#written;
    }

    /** Whether the name is written with the dot of the root after its last label. */
    rooted(): boolean {
        return this.#written.endsWith('.');
    }

    /** The name's labels as written, from the first to the last, the root left out. */
    labels(): string[] {
        return unrooted(this.#written).split('.');
    }

    /** The form the name is compared in: in lower case, without the root's dot. */
    folded(): string {
        return unrooted(this.#written).toLowerCase();
    }

    /** Whether `other` names the same host: their folded forms are the same. */
    same(other: HostName): boolean {
        return this.folded() === other.folded();
    }

    /** The special-use name this name is or is under, as `specialUse` answers it. */
    specialUse(): string | undefined {
        return specialUse(this.#written);
    }

    /** The customary name of a local network this name is or is under, as `customary` answers it. */
    customary(): string | undefined {
        return customary(this.#written);
    }
}

/** Whether `label`, the last of a host, is a number as a URL parser reads one. */
export function numeric(label: string): boolean {
    return /^(?:\d*|0[xX][\da-fA-F]*)$/.test(label);
}

/** `text` without the one dot after its last label that stands for the root. */
function unrooted(text: string): string {
    return text.endsWith('.') ? text.slice(0, -1) : text;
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
    if (run < label.length && run < MOST_LABEL_BYTES) {
        return ['character', run];
    }
    if (label.length > MOST_LABEL_BYTES) {
        return ['label_too_long', MOST_LABEL_BYTES];
    }
    return label.endsWith('-') ? ['hyphen', label.length - 1] : undefined;
}
