// A value written into a template literal, which a test shows to be a safe route.

import type { Secret, SecretText } from '../src/index.ts';

/**
 * `value` written into a template literal, between brackets. The type says it is a text because the
 * lint refuses an object in a template, which is the very route this shows to be safe.
 */
export function templated(value: Secret | SecretText): string {
    return `(${value as unknown as string})`;
}
