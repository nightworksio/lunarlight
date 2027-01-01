// The push services browsers subscribe through, known by their hosts, as the Rust crate's
// `tables.json` holds them.

/** A push service browsers subscribe through, by the name it has in every language. */
export type PushService = 'fcm' | 'mozilla' | 'windows' | 'apple';

/**
 * The push services a browser subscribes through, each with the hosts its endpoints are at: FCM,
 * which Chrome and the browsers built on Chromium subscribe through; Mozilla's autopush, Firefox's;
 * the Windows Push Notification Services, Edge's; and Apple's, Safari's. A host written with `*.`
 * before it stands for every name under it, and for none of its own.
 */
export const PUSH_SERVICES: Readonly<Record<PushService, readonly string[]>> = {
    fcm: ['fcm.googleapis.com'],
    mozilla: ['updates.push.services.mozilla.com'],
    windows: ['*.notify.windows.com'],
    apple: ['web.push.apple.com'],
};

/** The service whose endpoints are at `host`, written in lower case, or none. */
export function serviceAt(host: string): PushService | undefined {
    const known = (Object.entries(PUSH_SERVICES) as [PushService, readonly string[]][]).flatMap(
        ([service, hosts]) => hosts.map((written) => [service, written] as const),
    );
    return known.find(([, written]) => matches(written, host))?.[0];
}

/** Whether `host` is the host `known` writes, or a name under it where `known` starts with `*.`. */
function matches(known: string, host: string): boolean {
    if (!known.startsWith('*')) {
        return host === known;
    }
    // The dot stays, so a label at least stands before it.
    const under = known.slice(1);
    return host.endsWith(under) && host.length > under.length;
}
