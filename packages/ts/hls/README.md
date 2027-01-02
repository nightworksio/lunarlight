# @nightworksio/lunarlight-hls

HLS playlists (RFC 8216, and its second edition where it is stable)
read within bounds, every address in them found and resolved, and the
addresses rewritten with nothing else changed. It reads and rewrites
them as the Rust crate `lunarlight-hls` does, and the shared vectors in
`vectors/hls` hold both to that.

```ts
import { Options, read } from '@nightworksio/lunarlight-hls';

const text = `#EXTM3U
#EXT-X-DEFINE:NAME="cdn",VALUE="https://cdn.example"
# three variants
#ext-x-session-key:URI="elsewhere"
#EXT-X-STREAM-INF:BANDWIDTH=1280000,CODECS="avc1.4d401f,mp4a.40.2",RESOLUTION=640x360
{$cdn}/low.m3u8
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aac",NAME="English, described",URI="audio/en.m3u8"
`;
const playlist = read(text, new Options({ address: 'https://origin.example/show/main.m3u8' }));
playlist.kind; // 'multivariant'
playlist.addresses.map((address) => address.resolved);
// ['https://cdn.example/low.m3u8', 'https://origin.example/show/audio/en.m3u8']
playlist.skipped.map((skipped) => skipped.reason); // ['comment', 'tag_case']
playlist.tags[2]?.attribute('RESOLUTION')?.asResolution(); // [640n, 360n]

playlist.rewrite((address) => `https://proxy.example/fetch?line=${address.line}`);
```

Nothing is fetched: the caller fetches each playlist and hands over its
bytes, the address it was fetched from, and, for a media playlist, the
variables of the multivariant playlist it was reached from.

- `read` reads a playlist of either kind into a `Playlist`: its `Tag`s
  with their `Attribute`s, its `Address`es, each line it skipped with
  the reason, and its `Variables`. A playlist no line makes one kind or
  the other, such as `#EXTM3U` alone, is of kind `either`, and the caller
  decides.
- Tags are matched in the exact case RFC 8216 §4.1 gives them. A line
  that would be a known tag in another case is a comment, skipped as
  `tag_case`, so a caller can refuse a playlist a lenient player might
  read otherwise. A line with spaces before its `#` is neither a tag nor
  an address, and is skipped as `indented`, since a player that trims its
  lines reads a tag there. A tag it does not know is skipped, as a client skips
  it, and so is one with an attribute starting with `REQ-` it does not
  know.
- An attribute list is split at the commas outside its quoted strings
  and held to the grammar of §4.2. A `Value` is kept as written and read
  as the type the caller asks for: a quoted or enumerated string, a
  decimal integer as a `bigint`, a hexadecimal sequence, a decimal float,
  a resolution.
- An address is a line, or an attribute that its tag's section makes
  one (`EXT-X-DATERANGE` by its `CLASS`), and nothing else. It is
  resolved against the playlist's own address as RFC 3986 §5.2 resolves
  it, by `http`'s `resolve`, and given as written, not checked.
- `EXT-X-DEFINE` defines variables from `VALUE`, from the multivariant
  playlist through `IMPORT`, or from the playlist's own address through
  `QUERYPARAM`, and every reference in an address, a quoted string or a
  hexadecimal sequence is replaced once.
- `Playlist.rewrite` writes the text again with the addresses a caller
  replaces, such as a proxy's, and every other byte as it was read. A
  new address that would not read back as itself in its place is
  refused.
- `readEvery` finds every address a player might, in a text that need not
  be a playlist: each line that is no tag and no comment, each `URI` or
  `…-URI` of a tag, known or not, in quotes or not, and the whole value of
  an `EXT-X-PREFETCH`. It is for a proxy whose player takes what the RFC
  refuses, and `Every.rewrite` writes the text again. It finds none in a
  comment, a title, or an attribute of another name, such as `tvg-logo`.

A playlist that breaks a rule of how it is written is refused with a
`PlaylistError`, as §4 of the second edition asks a client to:

- no `#EXTM3U` first;
- text that is not UTF-8 or opens with a byte order mark;
- a control character, a tab among them;
- a known tag's value out of its form;
- an attribute or a once-only tag written twice;
- both kinds' tags in one playlist;
- a variant with no address after it;
- an address that is not quoted or is empty;
- a variable defined twice or not at all.

Its `kind` is the name every language gives it. It names its line and its
byte, and quotes nothing.

Every place, a tag's or an address's `span` and an error's `at`, is a
range or a byte of the text's UTF-8, as in Rust. `Limits` bound the
bytes of a playlist, its lines, and the bytes its variable references
add when replaced, which is how a small playlist asks for a large one; a
rewrite is held to the same bytes.

A signed address carries its token in its query, in the playlist and in
the address it was fetched from. The address is held as a `SecretText`,
and what Node's inspector and JSON show of a `Playlist`, a `Tag`, an
`Address`, a `Value` and `Variables` says where and what a thing is, and
never what it says.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone, and it brings only the components below it. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
