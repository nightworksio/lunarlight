# @nightworksio/lunarlight-said

What was said to a person, before it is put into a language: a message's id
with its typed arguments, and its English. The Rust crate `lunarlight-said`
answers the same way, and the shared vectors in `vectors/said` hold both to
that. It runs in Node, in a browser and in a Cloudflare Worker.

```ts
import { Message, privately, publicly, text, whole } from '@nightworksio/lunarlight-said';

const long = new Message('acme.name.too_long', 'the name is longer than 128 bytes', [
    publicly('most', whole(128)),
    privately('name', text('Robert')),
]);
String(long); // 'the name is longer than 128 bytes'
JSON.stringify(long.said);
// '{"id":"acme.name.too_long","arguments":{"most":128,"name":null}}'
```

An error that is written into a sentence where it arises can be shown in one
language. One that carries its id and its arguments beside the English can be
shown in any, and whoever shows it decides last.

- `Said` is an id with its arguments, in no language. As JSON it is what a
  problem document holds beside its texts, each private argument `null`, and
  `shown()` is the same for a reader the private ones are not for.
- `fields()` is what was said as the fields of a line of a log and the
  attributes of a span: `message.id` and each public argument, each `Field`
  as the JSON writes it. A private one is left out.
- An `Argument` is of a closed set, each made by the function of its kind:
  `text`, `phrase`, the application's own words, `whole`, `decimal`,
  `instant`, `lasting`, `bytes`, `list`, `name` and `nested`, another
  message. None is made of whatever has a `toString`,
  so a type that holds a credential is no argument.
- `publicly` and `privately` say whether whoever reads the message may see an
  argument. A private one is no property an inspector lists.
- `Message` is a `Said` with its English, and `Says` what a value that has
  one implements.
- `KindedError` is what every component's error extends: its `kind`, by the
  name it has in every language, and what it `said`. `kindsOf` lists the
  kinds of a table of messages, and `saysOf` says each.
- `Sentence` is a `Message` with no private argument, a nested message's
  neither, for what leaves in English. It throws where it is given one.
- `one` and `many` say how English counts a number, and `grouped`, `lasted`, `sized`, `listed` and `quoted` write a value in an
  English sentence.

The functions that make a package's messages are written by
`lunarlight-catalog` from the crate's `messages/en.toml`, and never by hand,
so a package says a thing in its crate's words, under its crate's id.

What several packages say alike is said by this package's own messages, once,
so that it is put into each language one way: `joined` joins what a package
said to why, or to where, such as `joined.atByte(what, 12)`; `refused` holds
the refusals every reader of a text gives, such as `refused.tooDeep(64)`; and
`explained` what a problem says of them.
