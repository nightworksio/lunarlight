// Why a text is not a playlist this package reads, or an address not rewritten, by the name each
// reason has in every language, and the words the Rust crate says it in.

import { RefusedOnLine } from '@nightworksio/lunarlight-bytes';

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

/** `count` of `one`, which is `ones` where it is not one. */
function counted(count: number, one: string, ones: string): string {
    return `${count} ${count === 1 ? one : ones}`;
}

/**
 * What each kind says, with the limit it passed where it has one, in the order the Rust crate
 * declares them.
 */
const WORDS: Readonly<Record<Kind, (limit: number) => string>> = {
    too_large: (limit) => `the playlist is longer than ${counted(limit, 'byte', 'bytes')}`,
    too_many_lines: (limit) => `the playlist has more than ${counted(limit, 'line', 'lines')}`,
    too_expanded: (limit) =>
        `the playlist's variables add more than ${counted(limit, 'byte', 'bytes')} to it`,
    encoding: () => 'the playlist is not UTF-8',
    byte_order_mark: () => 'the playlist opens with a byte order mark',
    control_character: () => 'the playlist holds a control character',
    not_a_playlist: () => 'the text does not open with #EXTM3U',
    bad_tag: () => "the tag's value is not in its form",
    bad_attributes: () => "the tag's attribute list is not well formed",
    repeated_attribute: () => 'the tag names an attribute twice',
    repeated_tag: () => 'the tag may appear only once',
    mixed_kinds: () => 'the playlist mixes multivariant and media playlist tags',
    variant_without_address: () => 'the variant is not followed by its address',
    unquoted_address: () => 'the address is not a quoted string',
    empty_address: () => 'the address is empty',
    bad_define: () => 'the variable is not defined as RFC 8216 asks',
    repeated_variable: () => 'the variable is defined twice',
    undefined_variable: () => 'the variable is not defined before it',
    unimported_variable: () => 'the variable is not in the multivariant playlist',
    missing_query_parameter: () => "the playlist's address has no value for the parameter",
    bad_query_parameter: () => "the parameter's value cannot be a variable's",
    relative_base: () => "the playlist's address has no scheme",
    bad_replacement: () => 'the new address would not read back as itself',
};

/**
 * Every kind, in the order the Rust crate declares them, with what it says where the limit it
 * passed is 0.
 */
export const KINDS: readonly (readonly [Kind, string])[] = Object.entries(WORDS).map(
    ([kind, says]) => [kind as Kind, says(0)],
);

/**
 * Why a text was refused, or an address not rewritten, and where: `line 3: the address is empty`,
 * a line ending at `\n` or `\r\n`. It quotes nothing of the playlist, whose addresses often carry a
 * token.
 *
 * `at` is the byte the line, tag, value or reference that is wrong starts at, where the text passes
 * a limit, or the first byte that is not UTF-8. A base that has no scheme is at 0.
 */
export class PlaylistError extends RefusedOnLine<Kind> {
    override readonly name = 'PlaylistError';
    /** The limit passed, for `too_large`, `too_many_lines` and `too_expanded`. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(kind: Kind, bytes: Uint8Array, at: number, limit?: number) {
        super(kind, WORDS[kind](limit ?? 0), bytes, at, 'newline');
        this.limit = limit;
    }
}
