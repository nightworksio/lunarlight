// What Google's words for a refusal mean, as the Rust crate `lunarlight-vendors` lists them for
// every client of Google's: Gmail is one.

/**
 * What a vendor's word for a refusal means, whichever client reads it: a quota spent, which a wait
 * does not cure; a key or a token refused; a rate limit reached, which a wait cures; a service
 * overloaded for now; or one that failed on its side.
 */
export type Meaning = 'quota' | 'unauthorized' | 'rate_limited' | 'overloaded' | 'failed';

/**
 * Google's words, each with what it means: the gRPC status codes its APIs answer with, the `reason`
 * of the `ErrorInfo` in an error's details, and the `reason` of each of the `errors` its older APIs,
 * Gmail's among them, write. Each is compared as Google writes it. `dailyLimitExceeded` is a quota:
 * the limit holds for the rest of the day, so a client that sends again would be refused all day.
 */
export const GOOGLE: ReadonlyMap<string, Meaning> = new Map<string, Meaning>([
    ['BILLING_DISABLED', 'quota'],
    ['dailyLimitExceeded', 'quota'],
    ['quotaExceeded', 'quota'],
    ['API_KEY_INVALID', 'unauthorized'],
    ['keyInvalid', 'unauthorized'],
    ['UNAUTHENTICATED', 'unauthorized'],
    ['PERMISSION_DENIED', 'unauthorized'],
    ['SERVICE_DISABLED', 'unauthorized'],
    ['ACCESS_TOKEN_EXPIRED', 'unauthorized'],
    ['RATE_LIMIT_EXCEEDED', 'rate_limited'],
    ['rateLimitExceeded', 'rate_limited'],
    ['userRateLimitExceeded', 'rate_limited'],
    ['RESOURCE_EXHAUSTED', 'rate_limited'],
    ['UNAVAILABLE', 'overloaded'],
    ['INTERNAL', 'failed'],
    ['DEADLINE_EXCEEDED', 'failed'],
    ['backendError', 'failed'],
]);
