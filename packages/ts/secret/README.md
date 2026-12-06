# @nightworksio/lunarlight-secret

Secret values that cannot be printed. A secret shows as the same marker as in
the Rust crate `lunarlight-secret`, and the package runs in Node, in a browser
and in a Cloudflare Worker.

```ts
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

const password = Secret.named('CACHE_PASSWORD', process.env.CACHE_PASSWORD ?? '');
const url = SecretText.of('redis://cache:').thenSecret(password).then('@cache.example');

console.log(`${url}`); // redis://cache:[REDACTED:CACHE_PASSWORD]@cache.example
await connect(url.expose()); // the one place the password is written out
```

- A `Secret` is one value, with the name its configuration gives it where it
  has one. Its string, its JSON and what Node's inspector prints are its
  redaction, `[REDACTED]` or `[REDACTED:NAME]`. The value is held in a private
  field, so `Object.entries`, `structuredClone` and the inspector told to show
  what is hidden do not reach it. `expose()` is the only way out.
- A `SecretText` is a text that may carry secrets, such as a URL or a header
  value, kept as its pieces so that showing it never has to find the secret in
  it again. `expose()` writes it with its values.
- `REDACTED` is the marker. One spelling for the whole of Lunarlight, so a scan
  for `[REDACTED` finds every place a value was taken out.
- `sameAs` compares two secrets by their name and every byte of their values,
  whatever the first difference.
