// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
 *
 * `hls.kind.too_large`
 */
export function kindTooLarge(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('hls.kind.too_large', `the playlist is longer than ${limit} byte`, given);
    }
    return new said.Message('hls.kind.too_large', `the playlist is longer than ${limit} bytes`, given);
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
 *
 * `hls.kind.too_many_lines`
 */
export function kindTooManyLines(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('hls.kind.too_many_lines', `the playlist has more than ${limit} line`, given);
    }
    return new said.Message('hls.kind.too_many_lines', `the playlist has more than ${limit} lines`, given);
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A variable is a name in the playlist that stands for a text.
 *
 * `hls.kind.too_expanded`
 */
export function kindTooExpanded(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('hls.kind.too_expanded', `the playlist's variables add more than ${limit} byte to it`, given);
    }
    return new said.Message('hls.kind.too_expanded', `the playlist's variables add more than ${limit} bytes to it`, given);
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. UTF-8 is the name of an encoding.
 *
 * `hls.kind.encoding`
 */
export function kindEncoding(): said.Message {
    return new said.Message('hls.kind.encoding', 'the playlist is not UTF-8');
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A byte order mark is an invisible character that says how a text is encoded.
 *
 * `hls.kind.byte_order_mark`
 */
export function kindByteOrderMark(): said.Message {
    return new said.Message('hls.kind.byte_order_mark', 'the playlist opens with a byte order mark');
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A control character is one that is not shown.
 *
 * `hls.kind.control_character`
 */
export function kindControlCharacter(): said.Message {
    return new said.Message('hls.kind.control_character', 'the playlist holds a control character');
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. `#EXTM3U` is what each one starts with.
 *
 * `hls.kind.not_a_playlist`
 */
export function kindNotAPlaylist(): said.Message {
    return new said.Message('hls.kind.not_a_playlist', 'the text does not open with #EXTM3U');
}

/**
 * A tag is a line of the playlist that starts with `#EXT`.
 *
 * `hls.kind.bad_tag`
 */
export function kindBadTag(): said.Message {
    return new said.Message('hls.kind.bad_tag', "the tag's value is not in its form");
}

/**
 * A tag is a line of the playlist that starts with `#EXT`. An attribute is a name in it with a value.
 *
 * `hls.kind.bad_attributes`
 */
export function kindBadAttributes(): said.Message {
    return new said.Message('hls.kind.bad_attributes', "the tag's attribute list is not well formed");
}

/**
 * A tag is a line of the playlist that starts with `#EXT`. An attribute is a name in it with a value.
 *
 * `hls.kind.repeated_attribute`
 */
export function kindRepeatedAttribute(): said.Message {
    return new said.Message('hls.kind.repeated_attribute', 'the tag names an attribute twice');
}

/**
 * A tag is a line of the playlist that starts with `#EXT`.
 *
 * `hls.kind.repeated_tag`
 */
export function kindRepeatedTag(): said.Message {
    return new said.Message('hls.kind.repeated_tag', 'the tag may appear only once');
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A multivariant playlist lists other playlists, and a media playlist the parts of a stream.
 *
 * `hls.kind.mixed_kinds`
 */
export function kindMixedKinds(): said.Message {
    return new said.Message('hls.kind.mixed_kinds', 'the playlist mixes multivariant and media playlist tags');
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A variant is the stream in one quality.
 *
 * `hls.kind.variant_without_address`
 */
export function kindVariantWithoutAddress(): said.Message {
    return new said.Message('hls.kind.variant_without_address', 'the variant is not followed by its address');
}

/**
 * An address is a URL in the playlist.
 *
 * `hls.kind.unquoted_address`
 */
export function kindUnquotedAddress(): said.Message {
    return new said.Message('hls.kind.unquoted_address', 'the address is not a quoted string');
}

/**
 * An address is a URL in the playlist.
 *
 * `hls.kind.empty_address`
 */
export function kindEmptyAddress(): said.Message {
    return new said.Message('hls.kind.empty_address', 'the address is empty');
}

/**
 * A variable is a name in the playlist that stands for a text. RFC 8216 is the standard for playlists.
 *
 * `hls.kind.bad_define`
 */
export function kindBadDefine(): said.Message {
    return new said.Message('hls.kind.bad_define', 'the variable is not defined as RFC 8216 asks');
}

/**
 * A variable is a name in the playlist that stands for a text.
 *
 * `hls.kind.repeated_variable`
 */
export function kindRepeatedVariable(): said.Message {
    return new said.Message('hls.kind.repeated_variable', 'the variable is defined twice');
}

/**
 * A variable is a name in the playlist that stands for a text.
 *
 * `hls.kind.undefined_variable`
 */
export function kindUndefinedVariable(): said.Message {
    return new said.Message('hls.kind.undefined_variable', 'the variable is not defined before it');
}

/**
 * A variable is a name in the playlist that stands for a text. A multivariant playlist lists other playlists, and defines variables for them.
 *
 * `hls.kind.unimported_variable`
 */
export function kindUnimportedVariable(): said.Message {
    return new said.Message('hls.kind.unimported_variable', 'the variable is not in the multivariant playlist');
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. The parameter is a name after the `?` of its URL.
 *
 * `hls.kind.missing_query_parameter`
 */
export function kindMissingQueryParameter(): said.Message {
    return new said.Message('hls.kind.missing_query_parameter', "the playlist's address has no value for the parameter");
}

/**
 * A variable is a name in the playlist that stands for a text. The parameter is a name after the `?` of a URL.
 *
 * `hls.kind.bad_query_parameter`
 */
export function kindBadQueryParameter(): said.Message {
    return new said.Message('hls.kind.bad_query_parameter', "the parameter's value cannot be a variable's");
}

/**
 * A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A scheme is what a URL starts with, such as `https`.
 *
 * `hls.kind.relative_base`
 */
export function kindRelativeBase(): said.Message {
    return new said.Message('hls.kind.relative_base', "the playlist's address has no scheme");
}

/**
 * An address is a URL in the playlist.
 *
 * `hls.kind.bad_replacement`
 */
export function kindBadReplacement(): said.Message {
    return new said.Message('hls.kind.bad_replacement', 'the new address would not read back as itself');
}
