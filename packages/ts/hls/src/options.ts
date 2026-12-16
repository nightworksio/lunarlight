// How much of a playlist is read, where it was fetched from, and the variables it may import.

import { SecretText } from '@nightworksio/lunarlight-secret';

import { Limits } from './limits.ts';
import type { Variables } from './variables.ts';

/**
 * What a playlist is read within, where it was fetched from, and what it may import. Its fields
 * are private, so neither Node's inspector nor its JSON shows the address, which may carry a
 * credential.
 */
export class Options {
    readonly #limits: Limits;
    readonly #address: SecretText | undefined;
    readonly #imported: Variables | undefined;

    /**
     * Options of `given`, each left out its default: the default {@link Limits}, no address and
     * nothing to import.
     *
     * `address` is the address the playlist was fetched from: every relative address in it is
     * resolved against it, and a `QUERYPARAM` variable is read from its query. A playlist fetched by
     * redirect was fetched from where the redirect led, as §4.4.2.3 of the second edition says. It
     * must have a scheme. It may carry a credential, as a signed address does in its query, so it is
     * held as a `SecretText`. RFC 3986 carries its user and password into a relative address, and
     * its query into an empty one: a caller that must not pass them on takes them off first.
     *
     * `imported` is the variables of the multivariant playlist this media playlist was reached
     * from, which its `EXT-X-DEFINE:IMPORT` tags read. Without them, an `IMPORT` is refused, as
     * §4.4.2.3 asks of a media playlist that was not loaded from a multivariant one.
     */
    constructor(
        given: {
            readonly limits?: Limits;
            readonly address?: string | SecretText;
            readonly imported?: Variables;
        } = {},
    ) {
        this.#limits = given.limits ?? new Limits();
        this.#address = given.address === undefined ? undefined : SecretText.of(given.address);
        this.#imported = given.imported;
    }

    /** The limits the playlist is read, and rewritten, within. */
    limits(): Limits {
        return this.#limits;
    }

    /** The address the playlist was fetched from, where it was given. */
    address(): SecretText | undefined {
        return this.#address;
    }

    /** The variables of the multivariant playlist, where they were given. */
    imported(): Variables | undefined {
        return this.#imported;
    }
}
