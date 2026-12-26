# @nightworksio/lunarlight-ip

IP addresses and the ranges they are listed in, each read one way and
written one way, for an allow list, a ban or a rate limit, as the Rust crate
`lunarlight-ip` reads and writes them: the same addresses, the same ranges
and the same refusals by the same names, which the shared vectors in
`vectors/ip` hold. It needs nothing of Node's: it runs in a Worker as it
does in Node.

```ts
import { Address, Range } from '@nightworksio/lunarlight-ip';

const client = Address.read('2001:DB8:1:2::77');
client.toString(); // '2001:db8:1:2::77'
Range.key(client).toString(); // '2001:db8:1:2::/64', the key a rate limit counts by

const office = Range.read('192.0.2.0/24');
office.contains(Address.read('::ffff:192.0.2.9')); // true, the IPv4 host it maps
Range.read('10.0.0.1/8'); // throws an IpError whose kind is 'host_bits'

Address.read('64:ff9b::192.0.2.1').carried()?.form; // 'nat64'
Address.read('192.0.0.9').special(); // the blocks of IANA's registries that hold it
Address.read('::ffff:10.0.0.1').public(); // false: it carries a private IPv4 address
```

- `Address.read` takes IPv4 as four decimal numbers from 0 to 255 with no
  zero before a digit, and IPv6 as RFC 4291 writes it, and refuses any
  other text with an `IpError` whose `kind` is `empty`, `too_long` (past 45
  bytes of UTF-8, refused before it is read), `zone` (an IPv6 address with
  `%` and a zone), or `address`. It is written as RFC 5952 recommends, an
  IPv4-mapped address with its IPv4 part dotted.
- `Range.read` takes CIDR, an address alone being the range of that
  address, and refuses a prefix that is no prefix of its address
  (`prefix`) and a bit set past the prefix (`host_bits`); `Range.around`
  masks those bits on purpose. A range holds an IPv4-mapped address as the
  IPv4 host it maps.
- `Range.key` is the range a client is counted by: an IPv4 address alone,
  an IPv6 address by its `/64`.
- `Address.carried` says which IPv4 address an IPv6 one carries and in
  which form: `mapped`, `compatible`, `translated`, `nat64`, `6to4`,
  `teredo` (with its server) or `isatap`.
- `Address.special` answers every block of IANA's special-purpose address
  registries that holds the address, the widest first, with the
  registry's flags, from a copy of the crate's `data/special.txt`.
- `Address.public` says whether the address is public, one answer from
  IANA's registries: not where a block that holds it says it is not
  globally reachable, not IPv4 multicast, not IPv6 outside `2000::/3` or in
  `3ff0::/12`, and, for an IPv6 address that carries an IPv4 one, not where
  that one is not. Teredo is never public, as all of `2001::/23` is not,
  nor is an IPv4-compatible address, as all of `::/96` lies outside
  `2000::/3`.
- `Range.notPublic` lists the ranges `Address.public` judges by, IPv4's
  first, with none a wider one holds, for a firewall's rules or a list you
  show. An IPv6 address that carries an IPv4 one is judged by the IPv4 one,
  which no range says, so an address is asked of `Address.public`.
- An `IpError` holds its kind and nothing of the text, so it may be
  printed wherever the text may not.
