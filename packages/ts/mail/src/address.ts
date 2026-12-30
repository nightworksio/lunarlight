// An address, `local@domain`, a mailbox, an address with the name it is shown by, and a message's
// id, each read from what a person or a configuration writes.

import {
    byteLength,
    holdsControl,
    lower as lowered,
    trimmedWhite,
} from '@nightworksio/lunarlight-shared';
import { dotAtom } from '@nightworksio/lunarlight-ident';

import { ascii, isHostName, wellFormed, whitespace } from './characters.ts';
import { MOST_ADDRESS, MOST_LOCAL, MOST_MESSAGE_ID, MOST_NAME, MailError } from './error.ts';

export { MOST_MESSAGE_ID };

/**
 * An address, `local@domain`, as it is written in a header and in an envelope: a dot-atom local
 * part (RFC 5322 §3.4.1), never the quoted form RFC 5321 §4.1.2 says to avoid, and an ASCII domain
 * of host-name labels.
 *
 * It holds no space, control character, comma, quote or angle bracket, so it can be written whole
 * wherever an address stands, and no text read as one can add a field or a recipient.
 */
export class Address {
    /** The part before the `@`. */
    readonly local: string;
    /** The part after the `@`. */
    readonly domain: string;

    private constructor(local: string, domain: string) {
        this.local = local;
        this.domain = domain;
    }

    /**
     * The address `text` writes, in ASCII alone. It throws a {@link MailError} that says why `text`
     * is not such an address, `empty`, `too_long`, `unaddressed`, `bad_local` or `bad_domain`, and
     * never repeats the text.
     */
    static parse(text: string): Address {
        return Address.parsedAs(wellFormed(text), false);
    }

    /**
     * The address `text` writes, as one is written with SMTPUTF8 (RFC 6531): its local part may
     * hold characters beyond ASCII, none of them a control, a space or one that hides or reorders
     * text; its domain is ASCII still, an international one in its `xn--` form.
     */
    static parseUtf8(text: string): Address {
        return Address.parsedAs(wellFormed(text), true);
    }

    /** @internal `text` read as an address, beyond ASCII where `utf8` says so. */
    static parsedAs(text: string, utf8: boolean): Address {
        if (text === '') {
            throw new MailError('empty');
        }
        if (byteLength(text) > MOST_ADDRESS) {
            throw new MailError('too_long');
        }
        const at = text.lastIndexOf('@');
        if (at < 0) {
            throw new MailError('unaddressed');
        }
        const local = text.slice(0, at);
        const domain = text.slice(at + 1);
        if (!dotAtom(local, utf8 ? 'utf8' : 'ascii') || byteLength(local) > MOST_LOCAL) {
            throw new MailError('bad_local');
        }
        if (!isHostName(domain)) {
            throw new MailError('bad_domain');
        }
        return new Address(local, domain);
    }

    /** Whether it is ASCII alone, as every address is without SMTPUTF8. */
    get isAscii(): boolean {
        return ascii(this.local);
    }

    /** Whether `other` names the same mailbox: the local part as written, the domain in any case (RFC 5321 §2.4). */
    same(other: Address): boolean {
        return this.local === other.local && lowered(this.domain) === lowered(other.domain);
    }

    /** `local@domain`. */
    toString(): string {
        return `${this.local}@${this.domain}`;
    }
}

/** A mailbox: an address and the display name it is shown by, if any. */
export class Mailbox {
    /** The display name, where it has one. */
    readonly name: string | undefined;
    /** The address. */
    readonly address: Address;

    private constructor(name: string | undefined, address: Address) {
        this.name = name;
        this.address = address;
    }

    /**
     * `address` shown as `name`, where `name` is one that is written; a name of whitespace alone,
     * or none, shows none. It throws a `bad_name` {@link MailError} where `name` is longer than
     * {@link MOST_NAME} bytes or holds a character that would end a line, close a quoted string or
     * stand for an address.
     */
    static of(name: string | undefined, address: Address): Mailbox {
        const shown = name === undefined ? '' : trimmedWhite(wellFormed(name));
        if (shown === '') {
            return new Mailbox(undefined, address);
        }
        if (
            byteLength(shown) > MOST_NAME ||
            holdsControl(shown) ||
            /[\u2028\u2029"\\<>]/.test(shown)
        ) {
            throw new MailError('bad_name');
        }
        return new Mailbox(shown, address);
    }

    /**
     * The mailbox `text` writes, `local@domain` or `Name <local@domain>`, the name in double quotes
     * or not, its address in ASCII alone.
     *
     * It reads one mailbox and no list, group or comment: a comma, a second address or text after
     * the angle brackets is refused, so no text read as one mailbox names two.
     */
    static parse(text: string): Mailbox {
        return Mailbox.parsedAs(text, false);
    }

    /** The mailbox `text` writes, as {@link Mailbox.parse} reads one, its address read as {@link Address.parseUtf8} reads one. */
    static parseUtf8(text: string): Mailbox {
        return Mailbox.parsedAs(text, true);
    }

    private static parsedAs(given: string, utf8: boolean): Mailbox {
        const whole = wellFormed(given);
        if (holdsControl(whole)) {
            throw new MailError('control');
        }
        // An empty text is refused as the empty address it would hold.
        const text = trimmedWhite(whole);
        if (!text.endsWith('>')) {
            if (/[<>]/.test(text) || whitespace(text)) {
                throw new MailError('unaddressed');
            }
            return Mailbox.of(undefined, Address.parsedAs(text, utf8));
        }
        const angled = text.slice(0, -1);
        const at = angled.lastIndexOf('<');
        if (at < 0) {
            throw new MailError('unaddressed');
        }
        const address = Address.parsedAs(angled.slice(at + 1), utf8);
        let name = trimmedWhite(angled.slice(0, at));
        if (name.length >= 2 && name.startsWith('"') && name.endsWith('"')) {
            name = name.slice(1, -1);
        }
        return Mailbox.of(name, address);
    }

    /**
     * The mailbox as a person writes it, which {@link Mailbox.parse} reads back:
     * `Name <local@domain>`, or its address alone. A header writes it otherwise, quoted or encoded
     * as its name needs.
     */
    written(): string {
        return this.name === undefined
            ? this.address.toString()
            : `${this.name} <${this.address.toString()}>`;
    }
}

/** A message's id (RFC 5322 §3.6.4), written between angle brackets. */
export class MessageId {
    /** The id as written inside its angle brackets. */
    readonly id: string;

    private constructor(id: string) {
        this.id = id;
    }

    /**
     * The id `left@domain`: `left` a dot-atom of ASCII and `domain` a host name, so the id is the
     * `dot-atom-text` form every reader takes. Which `left` is unique is the caller's. It throws a
     * `bad_message_id` {@link MailError} where it is no such id, or is longer than
     * {@link MOST_MESSAGE_ID} bytes.
     */
    static of(left: string, domain: string): MessageId {
        const id = identity(left, domain);
        if (id === undefined) {
            throw new MailError('bad_message_id');
        }
        return new MessageId(id);
    }

    /** The id `text` writes, with its angle brackets or without them. */
    static parse(text: string): MessageId {
        const id = identified(text);
        if (id === undefined) {
            throw new MailError('bad_message_id');
        }
        return new MessageId(id);
    }

    /** The id between its angle brackets. */
    toString(): string {
        return `<${this.id}>`;
    }
}

/**
 * The id `left@domain`, where `left` is a dot-atom of ASCII, `domain` a host name, and the two at
 * most {@link MOST_MESSAGE_ID} bytes: a message id and a content id alike.
 */
function identity(left: string, domain: string): string | undefined {
    const id = `${wellFormed(left)}@${wellFormed(domain)}`;
    return dotAtom(wellFormed(left), 'ascii') &&
        isHostName(wellFormed(domain)) &&
        byteLength(id) <= MOST_MESSAGE_ID
        ? id
        : undefined;
}

/** @internal The id `text` writes, with its angle brackets or without them, as {@link identity} takes one. */
export function identified(text: string): string | undefined {
    // No text of one character both opens and closes an angle bracket.
    const inside = text.startsWith('<') && text.endsWith('>') ? text.slice(1, -1) : text;
    const at = inside.lastIndexOf('@');
    // An id with nothing before its `@` is none, as one without an `@` is not.
    return at < 1 ? undefined : identity(inside.slice(0, at), inside.slice(at + 1));
}
