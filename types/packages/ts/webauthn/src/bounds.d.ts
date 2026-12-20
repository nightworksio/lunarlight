/** The bytes of a challenge drawn here. */
export declare const CHALLENGE_LENGTH = 32;
/** The fewest bytes of a challenge read back: Web Authentication asks for at least 16 random ones. */
export declare const FEWEST_CHALLENGE_BYTES = 16;
/** The most bytes of a challenge read back: Web Authentication's own example of ES512 is issued 128. */
export declare const MOST_CHALLENGE_BYTES = 256;
/** The fewest seconds a challenge stands for: a person needs that long to touch a key or look at a phone. */
export declare const FEWEST_LIFETIME = 30;
/** The most seconds a challenge stands for. */
export declare const MOST_LIFETIME = 600;
/** The seconds a challenge stands for unless the relying party says otherwise. */
export declare const LIFETIME = 300;
/** The most bytes of a relying party's or a user's name: an authenticator keeps 64 and cuts the rest. */
export declare const MOST_NAME_BYTES = 1024;
/** The most bytes a configuration's JSON is read from: room for the hundreds of roots of every certified model. */
export declare const MOST_CONFIGURATION_BYTES: number;
/** The algorithms a relying party takes unless it says otherwise, by their COSE numbers, preferred first. */
export declare const ALGORITHMS: readonly number[];
/**
 * The most bytes of an App ID: a Team ID, a dot, and a bundle ID of at most 244 bytes, room for any
 * bundle ID an app is given.
 */
export declare const MOST_APP_ID_BYTES = 255;
/** The most bytes of a passkey's id, which Web Authentication has a relying party refuse more than. */
export declare const MOST_ID_BYTES = 1023;
/** The most bytes of a user's handle. */
export declare const MOST_USER_BYTES = 64;
/** The most transports kept of a passkey. */
export declare const MOST_TRANSPORTS = 8;
/** The most characters of a transport's name. */
export declare const MOST_TRANSPORT_CHARS = 32;
/** The most bytes a record's JSON is read from. */
export declare const MOST_RECORD_BYTES: number;
/**
 * The most seconds a ceremony may have been issued ahead of the moment it is checked at: the clocks
 * of a relying party's servers differ by a few, and one issued further ahead would stand for longer
 * than its lifetime.
 */
export declare const MOST_SKEW = 60;
/** The most passkeys a ceremony names. */
export declare const MOST_LISTED = 64;
/** The most bytes a ceremony's JSON is read from. */
export declare const MOST_CEREMONY_BYTES: number;
/** The most bytes of client data read: a browser writes a few hundred. */
export declare const MOST_CLIENT_DATA_BYTES = 4096;
/** The most bytes of the extensions an authenticator answers with. */
export declare const MOST_EXTENSION_BYTES = 4096;
/** The most bytes of a response's JSON read: an attestation with its certificates, with room to spare. */
export declare const MOST_RESPONSE_BYTES: number;
/**
 * The most statements a `compound` attestation carries: room for one of each kind of key an
 * authenticator may hold, with every statement's chain checked, and no more.
 */
export declare const MOST_STATEMENTS = 4;
