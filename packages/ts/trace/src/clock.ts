// The time a tracer, a meter and a logger read, from the host's clock.

import type { Clock } from '@nightworksio/lunarlight-clock';

/**
 * The time `clock` reads now, in nanoseconds since the Unix epoch, to the millisecond a `Date` holds:
 * none before it, which no host's clock reads, nor for an Invalid Date, which is no instant.
 */
export function nanos(clock: Clock): bigint {
    const milliseconds = Math.max(clock.now().getTime(), 0);
    return Number.isNaN(milliseconds) ? 0n : BigInt(milliseconds) * 1_000_000n;
}
