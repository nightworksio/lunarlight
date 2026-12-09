// The bounds of what is read from a stranger and asked of a push service, as the Rust crate's
// `tables.json` holds them.

/** The most bytes an endpoint is read from: twice the longest a push service hands out. */
export const MOST_ENDPOINT_BYTES = 2048;

/** The most bytes a subscription's JSON is read from: a browser writes well under one. */
export const MOST_SUBSCRIPTION_BYTES = 4096;

/** The most characters a topic has, as RFC 8030 has it. */
export const MOST_TOPIC_CHARS = 32;

/** The longest TTL a push service reads, in seconds: RFC 8030 has it take anything longer as this. */
export const MOST_TTL: number = 2 ** 31;

/** The most bytes of a push service's answer a request reads: it answers with headers and little else. */
export const MOST_ANSWER_BYTES: number = 16 * 1024;
