// The draw a session spreads its waits by, as the Rust crate takes it from `lunarlight-rand`.

import { HOST_RANDOM, type Random } from '@nightworksio/lunarlight-bytes';

/**
 * Two random bytes from `random`, the host's own where none is given, read as a big-endian number
 * from 0 to 65,535; or nothing where it has none to give: a draw only spreads a wait, so a session
 * that cannot draw waits all of it rather than stopping.
 */
export function draw(random: Random = HOST_RANDOM): number | undefined {
    const bytes = new Uint8Array(2);
    try {
        random(bytes);
    } catch {
        return undefined;
    }
    return new DataView(bytes.buffer).getUint16(0);
}
