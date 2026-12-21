// The keyed elements a value of a file holds, handed out as a copy.

/**
 * @internal A copy of `entries`, each pair a new one, so that a caller that changes what it is
 * given changes nothing the value holds.
 */
export function pairs<K, V>(entries: readonly (readonly [K, V])[]): [K, V][] {
    return entries.map(([key, value]) => [key, value]);
}
