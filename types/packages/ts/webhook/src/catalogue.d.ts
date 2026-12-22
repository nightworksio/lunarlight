/** How one vendor proves that a delivery is its own. `verify` reads it. */
export interface Row {
    readonly carried: Carried;
    readonly encoding: 'text' | 'hex' | 'base64';
    readonly algorithm: Algorithm;
    readonly key: KeyForm;
    /** What was signed, in order. */
    readonly content: readonly Part[];
    readonly time?: Time;
    /** The header the signed id of the delivery is in. */
    readonly id?: string;
    /** The header that names the key and the algorithm, where a customer may choose them. */
    readonly settings?: string;
    /** The most signatures a delivery may carry, where the caller bounds them. */
    readonly mostSignatures?: number;
}
/** What proves a delivery. A `token` is the key itself, sent along. */
export type Algorithm = 'SHA-1' | 'SHA-256' | 'Ed25519' | 'Ed25519 of SHA-256' | 'token';
/** Where in a delivery the proof is. */
export type Carried = 
/** One, after `prefix`. */
{
    readonly as: 'whole';
    readonly header: string;
    readonly prefix: string;
}
/**
 * One, after `prefix`, in `header`, or in `or` where the delivery carries no `header`: two
 * vendors that sign alike, each in a header of its own name.
 */
 | {
    readonly as: 'either';
    readonly header: string;
    readonly or: string;
    readonly prefix: string;
}
/**
 * One or more, each after `prefix`, in as many copies of the header or separated by
 * commas: HTTP says the two are the same.
 */
 | {
    readonly as: 'several';
    readonly header: string;
    readonly prefix: string;
}
/** One or more, separated by spaces, each after its version. Another version is passed over. */
 | {
    readonly as: 'labelled';
    readonly header: string;
    readonly prefix: string;
}
/**
 * `t=<time>,<label>=<signature>`, with further signatures of the label while a key is
 * replaced. Every other entry is passed over, as vendors ask.
 */
 | {
    readonly as: 'stamped';
    readonly header: string;
    readonly label: string;
}
/** `<time>;<signature>`. */
 | {
    readonly as: 'paired';
    readonly header: string;
}
/**
 * The token68 of the credentials of the auth-scheme `name` in the one `Authorization`, read as
 * `http` reads credentials: the scheme in any case (RFC 9110), and space around the whole
 * passed over. What it holds is the scheme's name, and never a credential.
 */
 | {
    readonly as: 'auth_scheme';
    readonly header: 'authorization';
    readonly name: string;
}
/** A field of the body, which is JSON. */
 | {
    readonly as: 'field';
    readonly header: string;
};
/** How a vendor writes its keys. Its users may have left out the prefix of a base64 one. */
export type KeyForm = 'text' | 'hex' | {
    readonly prefix: string;
};
/**
 * One piece of what was signed. `fields` are those of a form, sorted; or nothing where the
 * URL holds the hash of the body, which is then checked instead.
 */
export type Part = 'body' | 'time' | 'id' | 'key id' | 'method' | 'url' | 'decoded url' | 'fields' | {
    readonly text: string;
};
/** The signed time, and how many milliseconds it may be from now to either side. */
export interface Time {
    /** The header it is in, where that is not the signature's own. */
    readonly header?: string;
    readonly unit: 'seconds' | 'milliseconds';
    readonly tolerance: number;
}
/** A scheme of a vendor that is not in the catalogue, which usually is one of these. */
export type Scheme = 
/**
 * An HMAC of the body, keyed by a shared secret and written in `header` after `prefix`.
 *
 * No time is signed, so a delivery that was captured stays valid for as long as its key
 * does. {@link once} refuses it the second time.
 */
{
    readonly kind: 'body';
    readonly header: string;
    readonly prefix: string;
    readonly hash: 'sha1' | 'sha256';
    readonly encoding: 'hex' | 'base64';
}
/**
 * An HMAC-SHA256 over `<unix seconds>.<body>`, written as `t=<unix seconds>,<label>=<hex>`,
 * the label `v1` where it is left out, or `sha256` as a sender that names its signatures by
 * their hash writes it.
 *
 * A label is a name and not a value: one that is empty, is `t`, or holds a `,` or a `=` names
 * no signature a delivery can carry, so every delivery is refused under it.
 */
 | {
    readonly kind: 'stamped';
    readonly header: string;
    readonly label?: string;
}
/**
 * A token both sides know, sent in `header` as it is.
 *
 * Nothing is signed. Whoever reads one delivery can write the next, so ask the vendor
 * whether what it says happened before you act on it.
 */
 | {
    readonly kind: 'token';
    readonly header: string;
};
/** The name of a vendor of the catalogue. */
export type Vendor = 'booking_experts' | 'calendly' | 'discord' | 'forgejo_gitea' | 'github' | 'gitlab' | 'gitlab_token' | 'google_ads' | 'hubspot' | 'leat' | 'linkedin' | 'mailchimp' | 'matrix_appservice' | 'meta' | 'mollie' | 'pipedrive' | 'plug_and_pay' | 'resos' | 'shopify' | 'slack' | 'standard_webhooks' | 'standard_webhooks_asymmetric' | 'stripe' | 'tally' | 'trengo' | 'twilio' | 'typeform' | 'webinargeek' | 'weeztix' | 'woocommerce' | 'zapier';
/** Every vendor of the catalogue, to check a name from a configuration against. */
export declare const vendors: readonly Vendor[];
/** The name `scheme` has, and its row. */
export declare function row(scheme: Vendor | Scheme): [string, Row];
