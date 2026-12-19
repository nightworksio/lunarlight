// A host name, read as the Rust crate `lunarlight-http` reads one: the same names, the same
// refusals, at the same byte, by the grammar every package holds a host's name to, with one dot
// after the last label taken as the root. The root's dot is kept, does not count towards the
// length, and is no part of comparing.

import {
    type HostNameFault,
    hostNameFault,
    isNumberLabel,
    lower,
    MOST_HOST_BYTES,
    MOST_HOST_LABEL_BYTES,
} from '@nightworksio/lunarlight-bytes';

import { customary, specialUse } from './special.ts';

/** The most bytes of a name, its root's dot left out (RFC 1035, section 2.3.4). */
export const MOST_BYTES: number = MOST_HOST_BYTES;

/** The most bytes of one label (RFC 1035, section 2.3.4). */
export const MOST_LABEL_BYTES: number = MOST_HOST_LABEL_BYTES;

export type { HostNameFault };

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
        const fault = hostNameFault(text, { rooted: true });
        if (fault !== undefined) {
            throw new HostNameError(fault[0], fault[1]);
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
        return lower(unrooted(this.#written));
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
export const numeric: (label: string) => boolean = isNumberLabel;

/** `text` without the one dot after its last label that stands for the root. */
function unrooted(text: string): string {
    return text.endsWith('.') ? text.slice(0, -1) : text;
}
