import { RefusedAt } from '../../bytes/src/index.ts';
import type { SecretText } from '../../secret/src/index.ts';
import type { HttpRequest } from './flow.ts';
/** What makes a header one that cannot be written as one header, by its name in every language. */
export type HeaderKind = 'name' | 'value';
/**
 * Why a header cannot be written as one header, the byte of its name or its value the fault is at,
 * and the name of the secret the fault is in, where it is in one that has a name. It holds neither
 * the header's name nor its value: the value may be a credential, and the name be made of one. A
 * secret's name is no secret: it is what the secret is shown as wherever it would be, and it tells
 * whoever reads the refusal which credential to mend.
 */
export declare class HeaderError extends RefusedAt<HeaderKind> {
    readonly name = "HeaderError";
    /**
     * The name of the secret the fault is in, where the value was given as a `SecretText` and the
     * byte the fault is at is one of a secret that has a name: nothing where the fault is in plain
     * text, in a secret with no name, or in a header's name, and nothing from {@link unwritable},
     * which is given the value as text.
     */
    readonly secretName: string | undefined;
    /** @internal */
    constructor(kind: HeaderKind, at: number, secret?: string);
}
/**
 * Why the header `name: value` cannot be written as one header, or nothing where it can, as the Rust
 * crate's `Headers::unwritable` says: the rule every header is held to, for whatever else writes
 * one.
 *
 * The name is a token of RFC 9110 (section 5.6.2). The value is a field-value of it (section 5.5)
 * in ASCII: no control character but a tab, no space or tab at either end, and no character past
 * ASCII. A carriage return, a line feed or a NUL may end the header in a client that writes it as
 * it is; another control character is refused by one client and sent by another; a space at an end
 * is trimmed by one and kept by another; and a character past ASCII is sent as its UTF-8 by one, as
 * one byte of Latin-1 by another, and refused by a third. So a value past ASCII is encoded first,
 * as the header's own grammar says it is, by whoever writes it. The name is read first, and the
 * fault is at the first character that breaks the rule. Every character before a fault is one
 * byte, so its place is its byte.
 */
export declare function unwritable(name: string, value: string): HeaderError | undefined;
/**
 * Why `name: value` is no header of RFC 9110 at all, or nothing where it is one, as the Rust crate's
 * `Headers::malformed` says: the rule of {@link unwritable} without its bound to ASCII, for whatever
 * reads a header that was received, as a recording of a response is read.
 *
 * A character past ASCII is obs-text, which RFC 9110 lets a message carry and its recipient keep,
 * so a server may answer one and a recording of its answer hold it; no client here sends one. The
 * name is read first, and the fault is at the first character that breaks the rule, its place
 * counted in UTF-8.
 */
export declare function malformed(name: string, value: string): HeaderError | undefined;
/**
 * Why `request` cannot be sent, or nothing where it can: the first of its headers that cannot be
 * written as one header. A request given its headers through `withHeader` and `replacing` holds
 * none, but one written as a value may; `run` sends none, and a client of the caller's asks this
 * first.
 */
export declare function unsendable(request: HttpRequest): HeaderError | undefined;
/**
 * Why the header `name: value` cannot be written, as {@link unwritable} says, naming the secret of
 * `value` the fault is in, where it is in one that has a name.
 *
 * @internal
 */
export declare function unwritableText(name: string, value: SecretText): HeaderError | undefined;
