# @nightworksio/lunarlight-textmark

A name put around a text so that nothing of it is seen, and the names a
text holds read back with where each is. It answers as the Rust crate
`lunarlight-textmark` does, and the shared vectors in `vectors/textmark`
hold both to that.

```ts
import { mark, read } from '@nightworksio/lunarlight-textmark';

const page = `Error: ${mark('Sign in failed', 'auth.failed')}.`;
const { plain, marks } = read(page);
plain; // 'Error: Sign in failed.'
marks[0]?.name; // 'auth.failed'
marks[0]?.said; // 'Sign in failed'
```

- `mark(text, name)` puts the name around the text, in characters that are
  drawn as nothing, within the white space it begins and ends with.
- `markEach(text, name, parts)` puts it around each part of a message that
  says one of several texts, as `{0} None|[1,*] Some` does. A part is the
  first of its bytes in UTF-8 and the one after its last.
- `read(text)` answers the text without any marker (`plain`), its `marks`,
  and its `faults`: a marker that was `cut`, one that was `changed`, and an
  end that is `unstarted`. None of the three is taken for a name. A mark
  whose end is missing goes on to the end of the text, and its `whole` is
  `false`.
- A name is text of 1 to `MOST_NAME` bytes. Any other, and a part out of
  its place, is a `NotMarked` of its kind.

Escaping, NFC and NFKC, a trim, a change of case and the folding of white
space leave a marked text as it was. It is longer: a name of `n` ASCII signs
adds `2n + 26` to its `length`, and one grapheme where it begins a text. The
[crate's README](../../../crates/lunarlight-textmark/README.md) says how a
marker is written and what else becomes of it.
