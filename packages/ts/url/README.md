# @nightworksio/lunarlight-url

A URL read as the WHATWG URL Standard reads one, as the Rust crate
`lunarlight-url` reads it: parsed on its own or joined against a base, its
host a domain, an IPv4 or an IPv6 address, an opaque host or the empty
host, and its login shown by nothing but a method whose name starts with
`expose`. The shared vectors in `vectors/url`, the web-platform-tests'
cases among them, hold both to the same answers.

```ts
import { Url } from '@nightworksio/lunarlight-url';

const url = Url.parse('HTTPS://user:pa55@EXAMPLE.com:443/a/../b?q#f');
url.exposeHref(); // 'https://user:pa55@example.com/b?q#f'
String(url); // 'https://[REDACTED]@example.com/b?[REDACTED]', as JSON and Node's inspector show it
url.host(); // { kind: 'domain', text: 'example.com' }
url.query(); // 'q'; '' for `a?`, and undefined where there is none
url.join('../c').path(); // '/c'
Url.parse('no scheme'); // throws a UrlError
```

It reads through the platform's own `URL`, which reads by the same
standard, so it carries no parser and no tables: it runs in a Worker as it
does in Node. Where the platform's API runs two things together, it tells
them apart as the crate does: a query or a fragment that is empty and one
that is absent, a host that is empty and none, a path that is opaque.

A text longer than `MOST_URL_BYTES` of UTF-8 is refused before the
platform reads it, as the crate refuses it, with the `kind` `too_long`.
The platform says only that any other text is no URL, so the `kind` of
its `UrlError` is `invalid`, where the crate names why.

Some releases of the platform's `URL`, Node 26's among them, read a host of
ASCII with a label that starts with `xn--` through UTS #46, as the URL
Standard did before it read such a host by lowering its case alone. They
refuse `https://xn--/` or `https://xn--a/` where the standard and the crate
take them.

Others, Node 24's among them, take them. On a release that refuses them, the
vectors that ask for such a host are passed over, each by that reason.
