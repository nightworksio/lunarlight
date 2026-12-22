/** The most bytes an endpoint is read from: twice the longest a push service hands out. */
export declare const MOST_ENDPOINT_BYTES = 2048;
/** The most bytes a subscription's JSON is read from: a browser writes well under one. */
export declare const MOST_SUBSCRIPTION_BYTES = 4096;
/** The most characters a topic has, as RFC 8030 has it. */
export declare const MOST_TOPIC_CHARS = 32;
/** The longest TTL a push service reads, in seconds: RFC 8030 has it take anything longer as this. */
export declare const MOST_TTL: number;
/** The most bytes of a push service's answer a request reads: it answers with headers and little else. */
export declare const MOST_ANSWER_BYTES: number;
