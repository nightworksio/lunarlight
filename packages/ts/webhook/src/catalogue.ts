// How each known vendor proves that a delivery is its own, as data. Every row follows the
// vendor's own documentation, which `.docs/webhook-vendors.md` links.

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
    | { readonly as: 'whole'; readonly header: string; readonly prefix: string }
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
    | { readonly as: 'several'; readonly header: string; readonly prefix: string }
    /** One or more, separated by spaces, each after its version. Another version is passed over. */
    | { readonly as: 'labelled'; readonly header: string; readonly prefix: string }
    /**
     * `t=<time>,<label>=<signature>`, with further signatures of the label while a key is
     * replaced. Every other entry is passed over, as vendors ask.
     */
    | { readonly as: 'stamped'; readonly header: string; readonly label: string }
    /** `<time>;<signature>`. */
    | { readonly as: 'paired'; readonly header: string }
    /**
     * The token68 of the credentials of the auth-scheme `name` in the one `Authorization`, read as
     * `http` reads credentials: the scheme in any case (RFC 9110), and space around the whole
     * passed over. What it holds is the scheme's name, and never a credential.
     */
    | { readonly as: 'auth_scheme'; readonly header: 'authorization'; readonly name: string }
    /** A field of the body, which is JSON. */
    | { readonly as: 'field'; readonly header: string };

/** How a vendor writes its keys. Its users may have left out the prefix of a base64 one. */
export type KeyForm = 'text' | 'hex' | { readonly prefix: string };

/**
 * One piece of what was signed. `fields` are those of a form, sorted; or nothing where the
 * URL holds the hash of the body, which is then checked instead.
 */
export type Part =
    | 'body'
    | 'time'
    | 'id'
    | 'key id'
    | 'method'
    | 'url'
    | 'decoded url'
    | 'fields'
    | { readonly text: string };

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
    | {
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
    | { readonly kind: 'stamped'; readonly header: string; readonly label?: string }
    /**
     * A token both sides know, sent in `header` as it is.
     *
     * Nothing is signed. Whoever reads one delivery can write the next, so ask the vendor
     * whether what it says happened before you act on it.
     */
    | { readonly kind: 'token'; readonly header: string };

const FIVE_MINUTES = 300_000;
const SENT_AT = { unit: 'seconds', tolerance: FIVE_MINUTES } as const;

const whole = (header: string, prefix = ''): Carried => ({ as: 'whole', header, prefix });
const authScheme = (name: string): Carried => ({
    as: 'auth_scheme',
    header: 'authorization',
    name,
});

/** An HMAC-SHA256 of the body in hex, which most of the rows begin from. */
const SIGNED = {
    encoding: 'hex',
    algorithm: 'SHA-256',
    key: 'text',
    content: ['body'],
} as const;

/** The same of a time and the body. */
const STAMPED = { ...SIGNED, content: ['time', { text: '.' }, 'body'], time: SENT_AT } as const;

/** The key itself, which signs nothing. */
const TOKEN = { ...SIGNED, encoding: 'text', algorithm: 'token', content: [] } as const;

const signed = (header: string, prefix?: string): Row => ({
    ...SIGNED,
    carried: whole(header, prefix),
});

const inBase64 = (header: string, prefix?: string): Row => ({
    ...signed(header, prefix),
    encoding: 'base64',
});

/** What the signatures of a stamped scheme are named, where nothing else is asked. */
const STAMP_LABEL = 'v1';

const stamped = (header: string, label = STAMP_LABEL): Row => ({
    ...STAMPED,
    carried: { as: 'stamped', header, label },
});

const token = (header: string): Row => ({ ...TOKEN, carried: whole(header) });

const github = signed('x-hub-signature-256', 'sha256=');

const standardWebhooks: Row = {
    carried: { as: 'labelled', header: 'webhook-signature', prefix: 'v1,' },
    encoding: 'base64',
    algorithm: 'SHA-256',
    key: { prefix: 'whsec_' },
    content: ['id', { text: '.' }, 'time', { text: '.' }, 'body'],
    time: { ...SENT_AT, header: 'webhook-timestamp' },
    id: 'webhook-id',
};

/** The name of a vendor of the catalogue. */
export type Vendor =
    | 'booking_experts'
    | 'calendly'
    | 'discord'
    | 'forgejo_gitea'
    | 'github'
    | 'gitlab'
    | 'gitlab_token'
    | 'google_ads'
    | 'hubspot'
    | 'leat'
    | 'linkedin'
    | 'mailchimp'
    | 'matrix_appservice'
    | 'meta'
    | 'mollie'
    | 'pipedrive'
    | 'plug_and_pay'
    | 'resos'
    | 'shopify'
    | 'slack'
    | 'standard_webhooks'
    | 'standard_webhooks_asymmetric'
    | 'stripe'
    | 'tally'
    | 'trengo'
    | 'twilio'
    | 'typeform'
    | 'webinargeek'
    | 'weeztix'
    | 'woocommerce'
    | 'zapier';

const CATALOGUE: Readonly<Record<Vendor, Row>> = {
    /** Webhooks and commands alike, as GitHub signs. The key is the app's client secret. */
    booking_experts: signed('x-be-signature', 'sha256='),
    /** Its documentation gives a delivery three minutes. */
    calendly: {
        ...stamped('calendly-webhook-signature'),
        time: { unit: 'seconds', tolerance: 180_000 },
    },
    /** Interactions and webhook events. The key is the application's public key. */
    discord: {
        ...signed('x-signature-ed25519'),
        algorithm: 'Ed25519',
        key: 'hex',
        content: ['time', 'body'],
        time: { ...SENT_AT, header: 'x-signature-timestamp' },
    },
    /**
     * Forgejo and Gitea, which sign alike, each in a header of its own name. Forgejo sends
     * Gitea's header beside its own, so its own is read where it is there.
     */
    forgejo_gitea: {
        ...SIGNED,
        carried: {
            as: 'either',
            header: 'x-forgejo-signature',
            or: 'x-gitea-signature',
            prefix: '',
        },
    },
    github,
    /** With a signing token. */
    gitlab: standardWebhooks,
    /** With the older secret token, which signs nothing. */
    gitlab_token: token('x-gitlab-token'),
    /** Lead forms, which send the form's key in the body and sign nothing. */
    google_ads: { ...TOKEN, carried: { as: 'field', header: 'google_key' } },
    /** The third signature. It signs the address it sends to. */
    hubspot: {
        ...inBase64('x-hubspot-signature-v3'),
        content: ['method', 'decoded url', 'body', 'time'],
        time: {
            header: 'x-hubspot-request-timestamp',
            unit: 'milliseconds',
            tolerance: FIVE_MINUTES,
        },
    },
    leat: signed('signature'),
    /** The key is the app's client secret. */
    linkedin: { ...signed('x-li-signature'), content: [{ text: 'hmacsha256=' }, 'body'] },
    /** Webhooks that were made with a signing secret. */
    mailchimp: stamped('x-mailchimp-signature'),
    /**
     * A Matrix homeserver calling an application service. The key is the `hs_token` of the
     * service's registration, which the homeserver sends as a bearer token and which signs
     * nothing. The `access_token` in the query is not read: since version 1.4 of the
     * specification the header is required.
     */
    matrix_appservice: { ...TOKEN, carried: authScheme('Bearer') },
    /** Facebook, Instagram and WhatsApp. The key is the app secret. */
    meta: github,
    /** With a signing secret. Classic webhooks, which carry an id alone, are not signed. */
    mollie: {
        ...SIGNED,
        carried: { as: 'several', header: 'x-mollie-signature', prefix: 'sha256=' },
    },
    /** It sends what it was given and signs nothing. The key is `<user name>:<password>`. */
    pipedrive: {
        ...TOKEN,
        carried: authScheme('Basic'),
        encoding: 'base64',
    },
    /** For a rule that was given a webhook key. A rule without one signs nothing. */
    plug_and_pay: signed('x-signature'),
    /**
     * As Stripe signs, with five minutes. Resos asks that a header with any entry beside `t` and
     * `v1` be refused; such an entry is passed over, as Stripe asks, since nobody signs it.
     */
    resos: stamped('resos-signature'),
    /** The key is the app's client secret. */
    shopify: inBase64('x-shopify-hmac-sha256'),
    slack: {
        ...signed('x-slack-signature', 'v0='),
        content: [{ text: 'v0:' }, 'time', { text: ':' }, 'body'],
        time: { ...SENT_AT, header: 'x-slack-request-timestamp' },
    },
    /** Signed with a shared secret (`whsec_…`). */
    standard_webhooks: standardWebhooks,
    /**
     * Signed with the vendor's private key (`v2a`). The key is the public one (`whpk_…`), and
     * its id the endpoint id the vendor gave with it, which the signature covers.
     */
    standard_webhooks_asymmetric: {
        ...standardWebhooks,
        carried: { as: 'labelled', header: 'webhook-signature', prefix: 'v2a,' },
        algorithm: 'Ed25519 of SHA-256',
        key: { prefix: 'whpk_' },
        content: ['key id', { text: '.' }, ...standardWebhooks.content],
    },
    stripe: stamped('stripe-signature'),
    tally: inBase64('tally-signature'),
    trengo: { ...STAMPED, carried: { as: 'paired', header: 'trengo-signature' } },
    /** It signs the address it sends to. The key is the auth token, or a shared key with its id. */
    twilio: {
        ...inBase64('x-twilio-signature'),
        algorithm: 'SHA-1',
        content: ['url', 'fields'],
        settings: 'x-twilio-webhooks-signature-settings',
    },
    typeform: inBase64('typeform-signature', 'sha256='),
    /** For a webhook that was given a secret. Its `ID` header is not signed, so it is no id. */
    webinargeek: signed('signature', 'sha256='),
    /** It sends the webhook's nonce and signs nothing. */
    weeztix: token('openticket-identifier'),
    woocommerce: inBase64('x-wc-webhook-signature'),
    /** Connection webhooks. */
    zapier: standardWebhooks,
};

/** Every vendor of the catalogue, to check a name from a configuration against. */
export const vendors: readonly Vendor[] = Object.keys(CATALOGUE) as Vendor[];

/** The name `scheme` has, and its row. */
export function row(scheme: Vendor | Scheme): [string, Row] {
    if (typeof scheme === 'string') {
        // A name from a configuration may be one that every object has.
        if (Object.hasOwn(CATALOGUE, scheme)) {
            return [scheme, CATALOGUE[scheme]];
        }
        throw new TypeError(`${scheme} is no vendor of the catalogue`);
    }
    return [scheme.header, described(scheme)];
}

function described(scheme: Scheme): Row {
    switch (scheme.kind) {
        case 'body':
            return {
                ...signed(scheme.header, scheme.prefix),
                algorithm: scheme.hash === 'sha1' ? 'SHA-1' : 'SHA-256',
                encoding: scheme.encoding,
            };
        case 'stamped':
            return stamped(scheme.header, scheme.label);
        case 'token':
            return token(scheme.header);
    }
}
