# @nightworksio/lunarlight-merge

A three-way merge of two maps by their keys, and of two texts by their lines,
each with its conflicts named.

Two copies of one thing are changed apart, and are to be one again. What both
started from tells a change from what was always so: what one side changed is
taken, and what both changed to something else is a conflict for somebody to
settle. Nothing is guessed.

It answers as the Rust crate `lunarlight-merge` does, and the shared vectors
in `vectors/merge` hold both to that, in Node and inside workerd.

```ts
import { EQUAL, merge, mergeText } from '@nightworksio/lunarlight-merge';

const base = new Map([
    ['host', 'a.example'],
    ['port', '80'],
]);
const ours = new Map([
    ['host', 'b.example'],
    ['port', '80'],
]);
const theirs = new Map([
    ['host', 'a.example'],
    ['port', '443'],
]);
merge(base, ours, theirs, EQUAL).merged; // host: b.example, port: 443

const merged = mergeText('a\nb\n', 'a\nours\n', 'a\ntheirs\n');
merged.clean; // false
merged.written({ ours: 'HEAD', theirs: 'incoming' });
// 'a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> incoming\n'
```

- `merge` settles each key any of the three maps holds. A key one side
  changed is as that side holds it, whether it edited the value, added the
  key or removed it. A key both changed is settled where both removed it or
  both came to the same value.
- Any other key both changed is a `Conflict` of the kind `both_edited`,
  `both_added` or `edited_and_deleted`, with what each map holds for it. It
  is left out of the merged map until somebody chooses.
- A `Judge` says whether a side changed a key and whether two values are the
  same. `EQUAL` compares values of JSON as they are. Where the base holds a
  digest of each value, the caller's judge compares the digest of a side's
  value with it.
- A map holds no `undefined`: that is how a judge is told a key is not held.
  Keys are settled, and conflicts named, in the order of the keys' bytes of
  UTF-8, as the crate orders them.
- `mergeText` merges line by line. A line is its characters up to and with
  its line end, `\n` or `\r\n`, so every line of the merge is a line of one
  of the three texts as it was written.
- Changes of the two sides with a line both kept between them are both
  taken. Changes that share a line of the base, or that touch, are a
  conflict, unless both sides have the same lines there.
- `TextMerge.written` writes each conflict between `git`'s markers with the
  labels it is given, the base's lines where a label for them is. A marker
  ends as the first line of the merge does, with `\r\n` or `\n`.
- `Limits` bound the lines of a text and the lines a side may differ from
  the base by, since finding the shortest difference grows with its length.
  Texts past one are a `MergeError` whose `kind` is `too_many_lines` or
  `too_many_edits`, with the `version` it is about and the limit as `most`.
- A `TextMerge` keeps its parts behind `hunks()`, so it shows none of a text
  when it is inspected, and a `MergeError` holds nothing of a text.
