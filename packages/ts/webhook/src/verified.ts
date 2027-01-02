import { nearest } from '@nightworksio/lunarlight-openid/token';
import { withheldText } from '@nightworksio/lunarlight-secret';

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
    /**
     * The id of the key that held, or `null` where it has none. An application that takes one
     * vendor's deliveries for several of its accounts gives each its key's id, and tells them
     * apart by it: the scheme is the same for both.
     */
    readonly key: string | null;
    /**
     * The SHA-256 of the body it was checked with, in lower-case hex, signed or not, or `null` for
     * a token, which covers no body. A reader holds the bytes it reads to it, so that a `Verified`
     * kept or handed on vouches for no other body.
     */
    readonly digest: string | null;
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

    /**
     * Forgets `id`, so that the next delivery that carries it is new: one whose handling failed,
     * which its sender sends again. An id that is not remembered, or no longer, is forgotten
     * already, and that is no error.
     */
    release(id: string): Promise<void>;
}

/**
 * The delivery, unless `seen` was told of it before.
 *
 * It is remembered until `until`, and never for less long than its signed time is accepted.
 * For a vendor that signs no time, a captured delivery is refused for exactly as long as it
 * is remembered.
 *
 * A delivery is remembered before it is handled. Where handling fails, {@link release} forgets it,
 * so the vendor's next attempt is accepted; until then, that attempt is refused where its signed
 * id, or all it signs, is the same.
 *
 * @throws {@link Refused} where the delivery was accepted before, where nothing says which
 * delivery it is, and where the store fails: a delivery that may be a replay is not accepted.
 * What a store fails with is the store's to log, because it may name a password.
 */
export async function once(
    verified: Verified,
    seen: Pick<Seen, 'insert'>,
    until: Date,
): Promise<Verified> {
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

/**
 * Forgets the delivery in `seen`, which {@link once} remembered, so that the vendor's next attempt
 * is accepted: for a delivery whose handling failed before anything it did was kept. One released
 * after that is handled twice. A delivery that names no id was never remembered, and nothing is
 * asked of the store.
 *
 * @throws {@link Refused} of kind `unkept` where the store fails: the delivery may still be
 * remembered, and the vendor's next attempt refused as a replay.
 */
export async function release(verified: Verified, seen: Pick<Seen, 'release'>): Promise<void> {
    if (verified.id === null) {
        return;
    }
    try {
        await seen.release(verified.id);
    } catch (error) {
        throw unkept(error);
    }
}

async function insert(seen: Pick<Seen, 'insert'>, id: string, until: Date): Promise<boolean> {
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
