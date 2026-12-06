<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Webhook\Internal\Algorithm;
use Lunarlight\Webhook\Internal\Carried;
use Lunarlight\Webhook\Internal\Part;
use Lunarlight\Webhook\Internal\Time;

/**
 * The catalogue: the vendors whose deliveries can be verified, by the name each has in every
 * language.
 *
 * Every row follows the vendor's own documentation.
 */
enum Vendor: string
{
    case Calendly = 'calendly';

    /** Interactions and webhook events. The key is the application's public key. */
    case Discord = 'discord';

    /**
     * Forgejo and Gitea, which sign alike, each in a header of its own name. Forgejo sends Gitea's
     * header beside its own, so its own is read where it is there.
     */
    case ForgejoGitea = 'forgejo_gitea';
    case GitHub = 'github';

    /** With a signing token. */
    case GitLab = 'gitlab';

    /** With the older secret token, which signs nothing. */
    case GitLabToken = 'gitlab_token';

    /** Lead forms, which send the form's key in the body and sign nothing. */
    case GoogleAds = 'google_ads';

    /** The third signature. It signs the address it sends to, so a {@see Sent} is needed. */
    case HubSpot = 'hubspot';
    case Leat = 'leat';

    /** The key is the app's client secret. */
    case LinkedIn = 'linkedin';

    /** Webhooks that were made with a signing secret. */
    case Mailchimp = 'mailchimp';

    /**
     * A Matrix homeserver calling an application service. The key is the `hs_token` of the service's
     * registration, which the homeserver sends as a bearer token and which signs nothing. The
     * `access_token` in the query is not read: since version 1.4 of the specification the header is
     * required.
     */
    case MatrixAppservice = 'matrix_appservice';

    /** Facebook, Instagram and WhatsApp. The key is the app secret. */
    case Meta = 'meta';

    /**
     * Webhooks with a signing secret. The classic ones, which carry an id and nothing else, are not
     * signed.
     */
    case Mollie = 'mollie';

    /**
     * Sends the user name and password it was given and signs nothing. The key is
     * `<user name>:<password>`.
     */
    case Pipedrive = 'pipedrive';

    /** The key is the app's client secret. */
    case Shopify = 'shopify';
    case Slack = 'slack';

    /** Signed with a shared secret (`whsec_…`). */
    case StandardWebhooks = 'standard_webhooks';

    /**
     * Signed with the vendor's private key (`v2a`). The key is the public one (`whpk_…`), and its id
     * the endpoint id the vendor gave with it, which the signature covers.
     */
    case StandardWebhooksAsymmetric = 'standard_webhooks_asymmetric';
    case Stripe = 'stripe';
    case Tally = 'tally';
    case Trengo = 'trengo';

    /**
     * It signs the address it sends to, so a {@see Sent} is needed. The key is the account's auth
     * token, or a shared key with its id.
     */
    case Twilio = 'twilio';
    case Typeform = 'typeform';

    /** Sends the webhook's nonce and signs nothing. */
    case Weeztix = 'weeztix';
    case WooCommerce = 'woocommerce';

    /** Connection webhooks. */
    case Zapier = 'zapier';

    /** How the vendor proves that a delivery is its own. */
    public function scheme(): Scheme
    {
        $name = $this->value;

        return match ($this) {
            // Its documentation gives a delivery three minutes.
            self::Calendly => Scheme::timed($name, 'calendly-webhook-signature', time: new Time(tolerance: 180)),
            self::Discord => new Scheme(
                $name,
                'x-signature-ed25519',
                algorithm: Algorithm::Ed25519,
                key: Encoding::Hex,
                content: [Part::Time, Part::Body],
                time: new Time('x-signature-timestamp'),
            ),
            self::ForgejoGitea => new Scheme(
                $name,
                'x-forgejo-signature',
                carried: Carried::Either,
                or: 'x-gitea-signature',
            ),
            self::GitHub, self::Meta => new Scheme($name, 'x-hub-signature-256', 'sha256='),
            self::GitLab, self::StandardWebhooks, self::Zapier => Scheme::standard($name),
            self::GitLabToken => Scheme::shown($name, 'x-gitlab-token'),
            self::GoogleAds => Scheme::shown($name, 'google_key', carried: Carried::Field),
            self::HubSpot => new Scheme(
                $name,
                'x-hubspot-signature-v3',
                encoding: Encoding::Base64,
                content: [Part::Method, Part::DecodedUrl, Part::Body, Part::Time],
                time: new Time('x-hubspot-request-timestamp', perSecond: 1_000),
            ),
            self::Leat => new Scheme($name, 'signature'),
            self::LinkedIn => new Scheme($name, 'x-li-signature', content: ['hmacsha256=', Part::Body]),
            self::Mailchimp => Scheme::timed($name, 'x-mailchimp-signature'),
            self::MatrixAppservice => Scheme::shown($name, 'authorization', 'Bearer '),
            self::Mollie => new Scheme($name, 'x-mollie-signature', 'sha256=', Carried::Several),
            self::Pipedrive => Scheme::shown($name, 'authorization', 'Basic ', encoding: Encoding::Base64),
            self::Shopify => new Scheme($name, 'x-shopify-hmac-sha256', encoding: Encoding::Base64),
            self::Slack => new Scheme(
                $name,
                'x-slack-signature',
                'v0=',
                content: ['v0:', Part::Time, ':', Part::Body],
                time: new Time('x-slack-request-timestamp'),
            ),
            self::StandardWebhooksAsymmetric => new Scheme(
                $name,
                'webhook-signature',
                'v2a,',
                Carried::Labelled,
                Encoding::Base64,
                Algorithm::Ed25519OfSha256,
                Encoding::Base64,
                'whpk_',
                [Part::KeyId, '.', Part::Id, '.', Part::Time, '.', Part::Body],
                new Time('webhook-timestamp'),
                'webhook-id',
            ),
            self::Stripe => Scheme::timed($name, 'stripe-signature'),
            self::Tally => new Scheme($name, 'tally-signature', encoding: Encoding::Base64),
            self::Trengo => Scheme::timed($name, 'trengo-signature', Carried::Paired),
            self::Twilio => new Scheme(
                $name,
                'x-twilio-signature',
                encoding: Encoding::Base64,
                algorithm: Algorithm::HmacSha1,
                content: [Part::Url, Part::Fields],
                settings: 'x-twilio-webhooks-signature-settings',
            ),
            self::Typeform => new Scheme($name, 'typeform-signature', 'sha256=', encoding: Encoding::Base64),
            self::Weeztix => Scheme::shown($name, 'openticket-identifier'),
            self::WooCommerce => new Scheme($name, 'x-wc-webhook-signature', encoding: Encoding::Base64),
        };
    }
}
