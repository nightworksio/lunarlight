/** The sets of special-use names, a set to a line: its name, then its names. */
export declare const SPECIAL_USE: string;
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
export declare function specialUse(name: string): string | undefined;
/**
 * The customary name of a local network `name` is or is under, `lan` or `localdomain`, read as
 * `specialUse` reads a name, or `undefined` where it is neither. No registry sets these aside, yet
 * a home router answers for them, so only a caller can say whether a name may lead there.
 */
export declare function customary(name: string): string | undefined;
/**
 * The longest name of the sets `sets` of `registry`, a set to a line as {@link SPECIAL_USE} writes
 * them, that `name` is or is under.
 *
 * @internal
 */
export declare function listed(name: string, sets: readonly string[], registry?: string): string | undefined;
