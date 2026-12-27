// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.kindTooLarge(1),
        'the playlist is longer than 1 byte',
        'hls.kind.too_large',
        { limit: 1 },
    ],
    [
        messages.kindTooLarge(2),
        'the playlist is longer than 2 bytes',
        'hls.kind.too_large',
        { limit: 2 },
    ],
    [
        messages.kindTooManyLines(1),
        'the playlist has more than 1 line',
        'hls.kind.too_many_lines',
        { limit: 1 },
    ],
    [
        messages.kindTooManyLines(2),
        'the playlist has more than 2 lines',
        'hls.kind.too_many_lines',
        { limit: 2 },
    ],
    [
        messages.kindTooExpanded(1),
        "the playlist's variables add more than 1 byte to it",
        'hls.kind.too_expanded',
        { limit: 1 },
    ],
    [
        messages.kindTooExpanded(2),
        "the playlist's variables add more than 2 bytes to it",
        'hls.kind.too_expanded',
        { limit: 2 },
    ],
    [messages.kindEncoding(), 'the playlist is not UTF-8', 'hls.kind.encoding', {}],
    [
        messages.kindByteOrderMark(),
        'the playlist opens with a byte order mark',
        'hls.kind.byte_order_mark',
        {},
    ],
    [
        messages.kindControlCharacter(),
        'the playlist holds a control character',
        'hls.kind.control_character',
        {},
    ],
    [
        messages.kindNotAPlaylist(),
        'the text does not open with #EXTM3U',
        'hls.kind.not_a_playlist',
        {},
    ],
    [messages.kindBadTag(), "the tag's value is not in its form", 'hls.kind.bad_tag', {}],
    [
        messages.kindBadAttributes(),
        "the tag's attribute list is not well formed",
        'hls.kind.bad_attributes',
        {},
    ],
    [
        messages.kindRepeatedAttribute(),
        'the tag names an attribute twice',
        'hls.kind.repeated_attribute',
        {},
    ],
    [messages.kindRepeatedTag(), 'the tag may appear only once', 'hls.kind.repeated_tag', {}],
    [
        messages.kindMixedKinds(),
        'the playlist mixes multivariant and media playlist tags',
        'hls.kind.mixed_kinds',
        {},
    ],
    [
        messages.kindVariantWithoutAddress(),
        'the variant is not followed by its address',
        'hls.kind.variant_without_address',
        {},
    ],
    [
        messages.kindUnquotedAddress(),
        'the address is not a quoted string',
        'hls.kind.unquoted_address',
        {},
    ],
    [messages.kindEmptyAddress(), 'the address is empty', 'hls.kind.empty_address', {}],
    [
        messages.kindBadDefine(),
        'the variable is not defined as RFC 8216 asks',
        'hls.kind.bad_define',
        {},
    ],
    [
        messages.kindRepeatedVariable(),
        'the variable is defined twice',
        'hls.kind.repeated_variable',
        {},
    ],
    [
        messages.kindUndefinedVariable(),
        'the variable is not defined before it',
        'hls.kind.undefined_variable',
        {},
    ],
    [
        messages.kindUnimportedVariable(),
        'the variable is not in the multivariant playlist',
        'hls.kind.unimported_variable',
        {},
    ],
    [
        messages.kindMissingQueryParameter(),
        "the playlist's address has no value for the parameter",
        'hls.kind.missing_query_parameter',
        {},
    ],
    [
        messages.kindBadQueryParameter(),
        "the parameter's value cannot be a variable's",
        'hls.kind.bad_query_parameter',
        {},
    ],
    [
        messages.kindRelativeBase(),
        "the playlist's address has no scheme",
        'hls.kind.relative_base',
        {},
    ],
    [
        messages.kindBadReplacement(),
        'the new address would not read back as itself',
        'hls.kind.bad_replacement',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
