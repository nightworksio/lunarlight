# @nightworksio/lunarlight-url

A URL read as the WHATWG URL Standard reads one, as the Rust crate
`lunarlight-url` reads it, state for state. The shared vectors in
`vectors/url`, the web-platform-tests' cases among them, hold both to the
same answers.

```ts
import { Url } from '@nightworksio/lunarlight-url';

const url = Url.parse('HTTPS://user:pa55@EXAMPLE.com:443/a/../b?q#f');
url.exposeHref(); // 'https://user:pa55@example.com/b?q#f'
String(url); // 'https://[REDACTED]@example.com/b?[REDACTED]', as JSON and Node's inspector show it
url.host(); // { kind: 'domain', text: 'example.com' }
url.query(); // 'q'; '' for `a?`, and undefined where there is none
url.slice('before_host', 'after_port'); // 'example.com'
url.origin().toString(); // 'https://example.com'
url.join('../c').path(); // '/c'
Url.parse('http://[::1/'); // throws a UrlError whose kind is 'ipv6'
```

- `Url.parse` and `url.join` read a text on its own or against a base. The
  parser is the standard's, so the answer is the same in every runtime.
- A host is a domain, an IPv4 or an IPv6 address, an opaque host or the
  empty host. A domain past ASCII is read through UTS #46 by `idna`, as a
  browser reads it. `parseHost` and `parseOpaqueHost` read a host alone.
- `slice` and `exposeSlice` take the text between two `Position`s. `slice`
  gives no run that holds a login.
- `origin()` is an `Origin`: a tuple of scheme, host and port, or opaque.
- A `UrlError`'s `kind` names why a text is no URL, by the crate's names.
  For `domain`, its `cause` is the `IdnaError` that says why.

A text longer than `MOST_URL_BYTES` of UTF-8 is refused before it is
read, as the crate refuses it, with the `kind` `too_long`.

A login is shown by nothing but a method whose name starts with `expose`.
The string of a URL writes its login and its query as `[REDACTED]`.
