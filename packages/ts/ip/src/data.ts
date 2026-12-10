// IANA's registries of special-purpose addresses, which IANA releases under CC0 1.0: the file
// `crates/lunarlight-ip/data/special.txt`, whose README says what its lines hold, and a test holds
// this copy to it. Take newer registries there, and copy the file in here whole.

/** The registries, a block to a line: its range, five flags and its name, each registry's name and date first. */
export const SPECIAL: string =
    'iana-ipv4-special-registry 2026-12-08\n' +
    'iana-ipv6-special-registry 2025-10-09\n' +
    '0.0.0.0/8 tffft "This network"\n' +
    '0.0.0.0/32 tffft "This host on this network"\n' +
    '10.0.0.0/8 tttff Private-Use\n' +
    '100.64.0.0/10 tttff Shared Address Space\n' +
    '127.0.0.0/8 fffft Loopback\n' +
    '169.254.0.0/16 ttfft Link Local\n' +
    '172.16.0.0/12 tttff Private-Use\n' +
    '192.0.0.0/24 fffff IETF Protocol Assignments\n' +
    '192.0.0.0/29 tttff IPv4 Service Continuity Prefix\n' +
    '192.0.0.8/32 tffff IPv4 dummy address\n' +
    '192.0.0.9/32 ttttf Port Control Protocol Anycast\n' +
    '192.0.0.10/32 ttttf Traversal Using Relays around NAT Anycast\n' +
    '192.0.0.170/32 fffft NAT64/DNS64 Discovery\n' +
    '192.0.0.171/32 fffft NAT64/DNS64 Discovery\n' +
    '192.0.2.0/24 fffff Documentation (TEST-NET-1)\n' +
    '192.31.196.0/24 ttttf AS112-v4\n' +
    '192.52.193.0/24 ttttf AMT\n' +
    '192.88.99.0/24 ----- Deprecated (6to4 Relay Anycast)\n' +
    '192.88.99.2/32 tttff 6a44-relay anycast address\n' +
    '192.168.0.0/16 tttff Private-Use\n' +
    '192.175.48.0/24 ttttf Direct Delegation AS112 Service\n' +
    '198.18.0.0/15 tttff Benchmarking\n' +
    '198.51.100.0/24 fffff Documentation (TEST-NET-2)\n' +
    '203.0.113.0/24 fffff Documentation (TEST-NET-3)\n' +
    '240.0.0.0/4 fffft Reserved\n' +
    '255.255.255.255/32 ftfft Limited Broadcast\n' +
    '::/128 tffft Unspecified Address\n' +
    '::1/128 fffft Loopback Address\n' +
    '::ffff:0.0.0.0/96 fffft IPv4-mapped Address\n' +
    '64:ff9b::/96 ttttf IPv4-IPv6 Translat.\n' +
    '64:ff9b:1::/48 tttff IPv4-IPv6 Translat.\n' +
    '100::/64 tttff Discard-Only Address Block\n' +
    '100:0:0:1::/64 tffff Dummy IPv6 Prefix\n' +
    '2001::/23 fffff IETF Protocol Assignments\n' +
    '2001::/32 ttt-f TEREDO\n' +
    '2001:1::1/128 ttttf Port Control Protocol Anycast\n' +
    '2001:1::2/128 ttttf Traversal Using Relays around NAT Anycast\n' +
    '2001:1::3/128 ttttf DNS-SD Service Registration Protocol Anycast\n' +
    '2001:2::/48 tttff Benchmarking\n' +
    '2001:3::/32 ttttf AMT\n' +
    '2001:4:112::/48 ttttf AS112-v6\n' +
    '2001:10::/28 ----- Deprecated (previously ORCHID)\n' +
    '2001:20::/28 ttttf ORCHIDv2\n' +
    '2001:30::/28 ttttf Drone Remote ID Protocol Entity Tags (DETs) Prefix\n' +
    '2001:db8::/32 fffff Documentation\n' +
    '2002::/16 ttt-f 6to4\n' +
    '2620:4f:8000::/48 ttttf Direct Delegation AS112 Service\n' +
    '3fff::/20 fffff Documentation\n' +
    '5f00::/16 tttff Segment Routing (SRv6) SIDs\n' +
    'fc00::/7 tttff Unique-Local\n' +
    'fe80::/10 ttfft Link-Local Unicast\n';
