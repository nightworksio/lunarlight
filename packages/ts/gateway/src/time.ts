// The instants a session is told and names, in milliseconds since 1970.

// The instant a wait ends at, and a date in milliseconds, as every package that waits tells them.
export { millisLater as later, millisOf as millis } from '@nightworksio/lunarlight-shared';

/** The instant `at` names, where it names one. */
export function instant(at: number | undefined): Date | undefined {
    return at === undefined ? undefined : new Date(at);
}
