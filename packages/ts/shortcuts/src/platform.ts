// Which keyboard a person is at, as far as shortcuts differ by it.

/**
 * The two families of keyboards: Apple's, whose own modifier is Command, and every other, whose own
 * is Control.
 */
export type Platform = 'apple' | 'other';

/** Both platforms: a list of shortcuts is held to its rules on each. */
export const PLATFORMS: readonly Platform[] = ['apple', 'other'];

/** How the name of an Apple platform begins, as a browser writes it. @internal */
export const APPLE: readonly string[] = ['Mac', 'iOS', 'iPad', 'iPhone', 'iPod', 'macOS'];

/**
 * The platform a browser names `platform`, as `navigator.platform` and
 * `navigator.userAgentData.platform` do: `MacIntel`, `iPhone`, `Windows`.
 */
export function platformOf(platform: string): Platform {
    return APPLE.some((name) => platform.startsWith(name)) ? 'apple' : 'other';
}
