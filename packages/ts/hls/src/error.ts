// Why a text is not a playlist this package reads, or an address not rewritten, by the name each
// reason has in every language, and the words the Rust crate says it in.

import { Refusal, onLine } from '@nightworksio/lunarlight-lines';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a text is not a playlist this package reads, or an address not rewritten. */
export type Kind =
    | 'too_large'
    | 'too_many_lines'
    | 'too_expanded'
    | 'encoding'
    | 'byte_order_mark'
    | 'control_character'
    | 'not_a_playlist'
    | 'bad_tag'
    | 'bad_attributes'
    | 'repeated_attribute'
    | 'repeated_tag'
    | 'mixed_kinds'
    | 'variant_without_address'
    | 'unquoted_address'
    | 'empty_address'
    | 'bad_define'
    | 'repeated_variable'
    | 'undefined_variable'
    | 'unimported_variable'
    | 'missing_query_parameter'
    | 'bad_query_parameter'
    | 'relative_base'
    | 'bad_replacement';

/**
 * What each kind says, with the limit it passed where it has one, in the order the Rust crate
 * declares them.
 */
const SAID: Readonly<Record<Kind, (limit: number) => Message>> = {
    too_large: messages.kindTooLarge,
    too_many_lines: messages.kindTooManyLines,
    too_expanded: messages.kindTooExpanded,
    encoding: () => messages.kindEncoding(),
    byte_order_mark: () => messages.kindByteOrderMark(),
    control_character: () => messages.kindControlCharacter(),
    not_a_playlist: () => messages.kindNotAPlaylist(),
    bad_tag: () => messages.kindBadTag(),
    bad_attributes: () => messages.kindBadAttributes(),
    repeated_attribute: () => messages.kindRepeatedAttribute(),
    repeated_tag: () => messages.kindRepeatedTag(),
    mixed_kinds: () => messages.kindMixedKinds(),
    variant_without_address: () => messages.kindVariantWithoutAddress(),
    unquoted_address: () => messages.kindUnquotedAddress(),
    empty_address: () => messages.kindEmptyAddress(),
    bad_define: () => messages.kindBadDefine(),
    repeated_variable: () => messages.kindRepeatedVariable(),
    undefined_variable: () => messages.kindUndefinedVariable(),
    unimported_variable: () => messages.kindUnimportedVariable(),
    missing_query_parameter: () => messages.kindMissingQueryParameter(),
    bad_query_parameter: () => messages.kindBadQueryParameter(),
    relative_base: () => messages.kindRelativeBase(),
    bad_replacement: () => messages.kindBadReplacement(),
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` says without where, with `limit` the limit it passed, where it has one. */
export function says(kind: Kind, limit = 0): string {
    return SAID[kind](limit).english;
}

/**
 * Why a text was refused, or an address not rewritten, and where: `line 3: the address is empty`,
 * a line ending at `\n` or `\r\n`. It quotes nothing of the playlist, whose addresses often carry a
 * token.
 *
 * `at` is the byte the line, tag, value or reference that is wrong starts at, where the text passes
 * a limit, or the first byte that is not UTF-8. A base that has no scheme is at 0.
 */
export class PlaylistError extends Refusal<Kind> implements Says {
    override readonly name = 'PlaylistError';
    /** The limit passed, for `too_large`, `too_many_lines` and `too_expanded`. */
    readonly limit: number | undefined;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: Kind, bytes: Uint8Array, at: number, limit?: number) {
        const fault = SAID[kind](limit ?? 0);
        super(kind, fault.english, bytes, at, 'newline');
        this.limit = limit;
        this.said = onLine(this.line, fault).said;
    }
}
