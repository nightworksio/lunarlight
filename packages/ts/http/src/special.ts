// The names that lead nowhere on the internet, read as the Rust crate `lunarlight-http` reads them:
// IANA's registry of special-use domain names, which IANA releases under CC0 1.0, `internal`, which
// ICANN set aside in 2024 for names a network gives itself, and the customary names of a local
// network, `lan` and `localdomain`, which a caller asks for apart. They are the file
// `crates/lunarlight-http/data/special-use.txt`, whose README says what its lines hold, and a test
// holds this copy to it. Take a newer registry there, and copy the file in here whole.

import { lower, trimmedEnd } from '@nightworksio/lunarlight-shared';

/** The sets of special-use names, a set to a line: its name, then its names. */
export const SPECIAL_USE: string =
    'special-use-domain-names 2026-12-10\n' +
    'registry 10.in-addr.arpa 16.172.in-addr.arpa 168.192.in-addr.arpa 17.172.in-addr.arpa 170.0.0.192.in-addr.arpa 171.0.0.192.in-addr.arpa 18.172.in-addr.arpa 19.172.in-addr.arpa 20.172.in-addr.arpa 21.172.in-addr.arpa 22.172.in-addr.arpa 23.172.in-addr.arpa 24.172.in-addr.arpa 25.172.in-addr.arpa 254.169.in-addr.arpa 26.172.in-addr.arpa 27.172.in-addr.arpa 28.172.in-addr.arpa 29.172.in-addr.arpa 30.172.in-addr.arpa 31.172.in-addr.arpa 6tisch.arpa 8.e.f.ip6.arpa 9.3.3.3.3.eth-addr.arpa 9.e.f.ip6.arpa a.e.f.ip6.arpa alt b.e.f.ip6.arpa eap-noob.arpa eap.arpa example example.com example.net example.org home.arpa invalid ipv4only.arpa local localhost onion resolver.arpa service.arpa test\n' +
    'private internal\n' +
    'customary lan localdomain\n';

/**
 * The names of the sets `sets` of `registry`, a set to a line as {@link SPECIAL_USE} writes them,
 * the longest first.
 *
 * @internal
 */
export function namesOf(
    sets: readonly string[],
    registry: string = SPECIAL_USE,
): readonly string[] {
    // A text split holds one part at least.
    return registry
        .split('\n')
        .map((line) => line.split(' ') as [string, ...string[]])
        .filter(([set]) => sets.includes(set))
        .flatMap(([, ...names]) => names)
        .sort((one, other) => other.length - one.length);
}

/**
 * The names `specialUse` reads: IANA's registry, and the names set aside for a network's own. They
 * are read from the registry once, since an egress check asks for every host.
 */
const SPECIAL = namesOf(['registry', 'private']);

/** The names `customary` reads. */
const CUSTOMARY = namesOf(['customary']);

/**
 * The special-use name `name` is or is under, by IANA's registry and `internal`, in lower case, or
 * `undefined` where it is neither.
 *
 * `name` is any text a host is written as, compared without regard to ASCII case and with any dots
 * after its last label left out: a name has one dot of the root at most, and a resolver asked for
 * `localhost..` may read it as `localhost`. A name is under a listed one where it ends in a dot and
 * that name. A host that is no host name, such as one with an underscore, is answered all the
 * same, so that a check before a request is sent misses no host for being written oddly.
 */
export function specialUse(name: string): string | undefined {
    return listed(name, SPECIAL);
}

/**
 * The customary name of a local network `name` is or is under, `lan` or `localdomain`, read as
 * `specialUse` reads a name, or `undefined` where it is neither. No registry sets these aside, yet
 * a home router answers for them, so only a caller can say whether a name may lead there.
 */
export function customary(name: string): string | undefined {
    return listed(name, CUSTOMARY);
}

/**
 * The longest of `names`, the longest first, that `name` is or is under.
 *
 * @internal
 */
export function listed(name: string, names: readonly string[]): string | undefined {
    const unrooted = lower(trimmedEnd(name, '.'));
    return names.find((one) => unrooted === one || unrooted.endsWith(`.${one}`));
}
