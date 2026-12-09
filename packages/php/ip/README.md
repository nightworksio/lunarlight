# nightworksio/lunarlight-ip

IP addresses and the ranges they are listed in, each read one way and
written one way, for an allow list, a ban or a rate limit. Two spellings of
one range are two bans of it, a range written with a bit past its prefix
matches what its writer did not mean, and a client counted by its whole IPv6
address is a new client with every address it picks. It answers as the Rust
crate `lunarlight-ip` does, and the shared vectors in `vectors/ip` hold both
to that. PHP 8.4, and nothing else: PHP's own `inet_pton` asks the
platform's reader, which differs between systems, so it is not asked.

```php
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Range;

$client = Address::read('2001:DB8:1:2::77');
(string) $client;                   // '2001:db8:1:2::77'
(string) Range::key($client);       // '2001:db8:1:2::/64', the key a rate limit counts by

$office = Range::read('192.0.2.0/24');
$office->contains(Address::read('::ffff:192.0.2.9')); // true, the IPv4 host it maps
Range::read('10.0.0.1/8');          // IpError 'host_bits'

Address::read('64:ff9b::192.0.2.1')->carried()?->form; // Form::Nat64
Address::read('192.0.0.9')->special();  // the blocks of IANA's registries that hold it
```

- `Address::read` takes IPv4 as four decimal numbers from 0 to 255 with no
  zero before a digit, and IPv6 as RFC 4291 writes it, and refuses any
  other text with an `IpError` whose `kind()` is `empty`, `too_long`,
  `zone` (an IPv6 address with `%` and a zone), or `address`. It is written
  as RFC 5952 recommends, an IPv4-mapped address with its IPv4 part dotted.
- `Range::read` takes CIDR, an address alone being the range of that
  address, and refuses a prefix that is no prefix of its address
  (`prefix`) and a bit set past the prefix (`host_bits`); `Range::around`
  masks those bits on purpose. A range holds an IPv4-mapped address as the
  IPv4 host it maps.
- `Range::key` is the range a client is counted by: an IPv4 address alone,
  an IPv6 address by its `/64`.
- `Address::carried` says which IPv4 address an IPv6 one carries and in
  which `Form`: mapped, compatible, translated, NAT64, 6to4, Teredo (with
  its server) or ISATAP.
- `Address::special` answers every block of IANA's special-purpose address
  registries that holds the address, the widest first, with the registry's
  flags. They are read from `data/special.txt`, the crate's file.
- An `IpError` holds its kind and nothing of the text, so it may be printed
  wherever the text may not.
