import { withheldText } from '@nightworksio/lunarlight-secret';

import { nearest } from './clock.ts';
import { Refused } from './refused.ts';

/** A delivery that is its vendor's. */
export interface Verified {
    /**
     * The name of the scheme it was checked under: a vendor's of the catalogue, the header of a
     * scheme the caller described, or `openid` for a token. A reader that takes one service's
     * deliveries alone asks it: a delivery whose proof was presented names no id, and nothing else
     * tells one service's credential from another's.
     */
    readonly scheme: string;
    /**
     * What the vendor proved. `signed`: it signed the body, so it wrote what the delivery
     * says. `presented`: a credential came with the delivery, and nothing signs its body.
     * Anyone who has seen the credential can say anything with it, so ask the vendor whether
     * what the body says happened before you act on it.
     */
    readonly proof: 'signed' | 'presented';
    /**
     * Which delivery it is, with its vendor's name in front: the id the vendor signed, or
     * else a digest of everything it signed. `null` where nothing was signed. An id in a
     * header that is not signed is never used, because a replay would simply carry another.
     */
    readonly id: string | null;
    /** When its signed time stops being accepted, or `null` where it has none. */
    readonly until: Date | null;
}

/**
 * Where the deliveries that were accepted are remembered.
 *
 * Only the application knows what its processes share: a replay is sent to whichever of them
 * did not see the first.
 */
export interface Seen {
    /**
     * Remembers `id` up to and including `until`, and answers whether it was new.
     *
     * Looking and remembering are one step, such as an insert that a unique key refuses. With
     * two steps, two copies that arrive together are both new.
     */
    insert(id: string, until: Date): Promise<boolean>;
}

/**
 * The delivery, unless `seen` was told of it before.
 *
 * It is remembered until `until`, and never for less long than its signed time is accepted.
 * For a vendor that signs no time, a captured delivery is refused for exactly as long as it
 * is remembered.
 *
 * A delivery is remembered before it is handled. A handler that fails has to try again on its
 * own: the vendor's next attempt is refused where its signed id, or all it signs, is the same.
 *
 * @throws {@link Refused} where the delivery was accepted before, where nothing says which
 * delivery it is, and where the store fails: a delivery that may be a replay is not accepted.
 * What a store fails with is the store's to log, because it may name a password.
 */
export async function once(verified: Verified, seen: Seen, until: Date): Promise<Verified> {
    if (verified.id === null) {
        throw new Refused('unidentified');
    }
    const last = Math.max(until.getTime(), verified.until?.getTime() ?? 0);
    // Past what can be named, a delivery is remembered as long as there is time.
    const inserted: unknown = await insert(seen, verified.id, new Date(nearest(last)));
    if (inserted !== true) {
        throw new Refused('replayed');
    }
    return verified;
}

async function insert(seen: Seen, id: string, until: Date): Promise<boolean> {
    try {
        return await seen.insert(id, until);
    } catch (error) {
        throw unkept(error);
    }
}

/**
 * The refusal of a store that threw `error`. A store's error quotes what it connects with, a
 * database's address with its password among them, so what it said is kept as the Rust crate
 * keeps a store's words: as it writes itself, an error its name and its message, without the
 * credentials in them. The error itself, with its stack and its
 * cause, is not kept.
 *
 * @internal
 */
export function unkept(error: unknown): Refused {
    return new Refused('unkept', withheldText(String(error)));
}
