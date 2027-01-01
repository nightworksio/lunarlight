/**
 * HLS playlists (RFC 8216, and its second edition where it is stable) read within bounds, every
 * address in them found and resolved, and the addresses rewritten with nothing else changed, as the
 * Rust crate `lunarlight-hls` reads and rewrites them, answering its vectors.
 *
 * A playlist is a list of addresses: the variants and renditions a multivariant playlist offers,
 * the segments of a media playlist, its key, its initialisation section, its parts and hints, and
 * the interstitials and steering manifests its tags name. A player follows every one of them, so a
 * program that reads a playlist on a player's behalf, checks where it leads or serves it through a
 * proxy must find exactly the addresses the player will, and read each as the player will.
 *
 * - {@link read} reads a playlist of either kind into a {@link Playlist}: its {@link Tag}s with
 *   their {@link Attribute}s, its {@link Address}es, each line it skipped with the {@link Skip}
 *   that says why, and its {@link Variables}. A playlist no line makes one kind or the other, such
 *   as `#EXTM3U` alone, is of kind `either`, and the caller decides.
 * - Tags are matched in the exact case RFC 8216 §4.1 gives them. A line that would be a known tag
 *   in another case is a comment, and is skipped as `tag_case`, so a caller can refuse a playlist a
 *   lenient player might read otherwise. A line with spaces before its `#` is neither a tag nor an
 *   address, and is skipped as `indented`, since a player that trims its lines reads a tag there.
 * - An attribute list is split at the commas outside its quoted strings and held to the grammar of
 *   §4.2. A {@link Value} is kept as written and read as the type the caller asks for.
 * - An address is a line, or an attribute that its tag's section makes one, and nothing else. It is
 *   resolved against the playlist's own address as RFC 3986 §5.2 resolves it, by `http`'s
 *   `resolve`: exactly, so a reader that resolves as a browser's URL parser does cannot send a
 *   player somewhere the playlist did not say.
 * - `EXT-X-DEFINE` defines variables from `VALUE`, from the multivariant playlist through `IMPORT`,
 *   or from the playlist's own address through `QUERYPARAM`, and every reference in an address, a
 *   quoted string or a hexadecimal sequence is replaced once.
 * - {@link Playlist.rewrite} writes the text again with the addresses a caller replaces, such as a
 *   proxy's, and every other byte as it was read.
 * - {@link readEvery} finds every address a player might, in a text that need not be a playlist: each
 *   line, and each `URI` of a tag, known or not, in quotes or not. {@link Every.rewrite} writes the
 *   text again, for a proxy whose player takes what the RFC refuses.
 *
 * Every place is a range of bytes of the text's UTF-8, as in Rust, and its bytes, its lines and
 * what its variables add are bounded by {@link Limits}. A {@link PlaylistError} names its kind and
 * its line, and quotes nothing.
 */

export { KINDS, type Kind, PlaylistError, says } from './error.ts';
export { Every, readEvery } from './every.ts';
export { Limits, MOST_BYTES, MOST_EXPANDED, MOST_LINES } from './limits.ts';
export { Options } from './options.ts';
export {
    Address,
    Attribute,
    PLAYLIST_KINDS,
    Playlist,
    type PlaylistKind,
    ROLES,
    type Role,
    SKIPS,
    type Skip,
    Skipped,
    Tag,
} from './playlist.ts';
export { read } from './read.ts';
export { MOST_DIGITS, Value } from './value.ts';
export { Variables } from './variables.ts';
