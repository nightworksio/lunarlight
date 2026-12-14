// Microsoft's Bot Framework: the token it sends with each activity a channel, such as Microsoft
// Teams, posts to a bot, held to the framework's rules as the Rust crate's `openid::BotFramework`
// holds it. The token is the bearer token of the delivery's one `Authorization`, issued by the
// cloud's issuer for the bot's app id, signed with RS256 alone by a key of the framework's set
// endorsed for the channel, its times held give or take five minutes
// (https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication).

import type { Clock } from '@nightworksio/lunarlight-clock';

import type { Received } from './delivery.ts';
import type { IdTokenCheck } from './id-token.ts';
import { bearerOf, setOf } from './openid.ts';

/** A cloud of the Bot Framework, by the name every language gives it. */
export type BotFrameworkCloud = 'public' | 'us_government';

/** What a cloud of the Bot Framework names: who issues its tokens, and where its keys are named. */
export interface BotFrameworkRow {
    /** The issuer each token names. */
    readonly issuer: string;
    /** The address of the metadata document whose `jwks_uri` names the key set. */
    readonly metadata: string;
}

/**
 * Each cloud of the Bot Framework: Microsoft's public cloud, and Azure Government, which Office 365
 * GCC High and the Department of Defense's environment are both served from.
 */
export const BOT_FRAMEWORK_CLOUDS: Readonly<Record<BotFrameworkCloud, BotFrameworkRow>> = {
    public: {
        issuer: 'https://api.botframework.com',
        metadata: 'https://login.botframework.com/v1/.well-known/openidconfiguration',
    },
    us_government: {
        issuer: 'https://api.botframework.us',
        metadata: 'https://login.botframework.azure.us/v1/.well-known/openidconfiguration',
    },
};

/**
 * The claim that names the service the activity a token came with is answered through. It is
 * written in lower case, as the Bot Connector writes it and Microsoft's own SDKs read it
 * (`AuthenticationConstants.ServiceUrlClaim`), though the authentication page spells it
 * `serviceUrl`. A claim's name is compared as it is written, so a token that names `serviceUrl`
 * vouches for no service. The activity's own `serviceUrl` member is spelt as the page spells it.
 */
export const SERVICE_URL = 'serviceurl';

/** How far, in seconds, the Bot Framework's clock and this one may differ: five minutes. */
export const BOT_FRAMEWORK_LEEWAY = 300;

/** An activity a channel posted to a bot, with the token the Bot Framework sent with it. */
export interface BotFrameworkDelivery {
    readonly headers: Received;
    /** What tells the time the token's times are judged against, read once its signature holds. */
    readonly clock: Clock;
    /**
     * The framework's key set, as it publishes it, parsed. It is yours to fetch, from the
     * `jwks_uri` of the cloud's metadata document, and to keep. The token is checked with those of
     * its keys endorsed for {@link BotFrameworkDelivery.channel} alone.
     */
    readonly jwks: unknown;
    /** The channel the activity names as its `channelId`, such as `msteams`. */
    readonly channel: string;
    /** The bot's app id, which the token is issued for. */
    readonly appId: string;
    /** The cloud the bot is registered in: `public`, unless given. */
    readonly cloud?: BotFrameworkCloud | undefined;
}

/** The cloud `given` names, refused where it names none. */
export function cloudOf(given: BotFrameworkCloud | undefined): BotFrameworkCloud {
    const named = given ?? 'public';
    if (!Object.hasOwn(BOT_FRAMEWORK_CLOUDS, named)) {
        throw new TypeError(`${JSON.stringify(named)} is no cloud of the Bot Framework`);
    }
    return named;
}

/**
 * The keys of the framework's set `jwks`, as it publishes them, parsed, that are endorsed for the
 * channel `channel`: those whose `endorsements` list names it, as it is written. A token signed
 * with a key endorsed for other channels alone names a key that is not among them, and is
 * `unknown_key`. The whole set is held to the limits `crypto` reads one within, and one that is
 * not a set is `unusable_key`.
 */
export function endorsed(jwks: unknown, channel: string): { readonly keys: unknown[] } {
    setOf(jwks);
    const listed = (jwks as { readonly keys: readonly unknown[] }).keys;
    return {
        keys: listed.filter((key) => {
            // A key that is no object, which the set passes over, has no endorsements either.
            const named = (key as { readonly endorsements?: unknown } | null | undefined)
                ?.endorsements;
            return Array.isArray(named) && named.includes(channel);
        }),
    };
}

/**
 * The check of an ID token the delivery's token is held to: the bearer token of its one
 * `Authorization`, the keys of its set endorsed for its channel, and the rules of its cloud for the
 * bot, a bearer token of RFC 7519 signed with RS256 alone.
 */
export function botFrameworkCheck(delivery: BotFrameworkDelivery): IdTokenCheck {
    const cloud = BOT_FRAMEWORK_CLOUDS[cloudOf(delivery.cloud)];
    const jwks = endorsed(delivery.jwks, delivery.channel);
    return {
        token: bearerOf(delivery.headers),
        jwks,
        clock: delivery.clock,
        issuers: [cloud.issuer],
        audiences: [delivery.appId],
        profile: 'jwt',
        algorithms: ['RsaPkcs1Sha256'],
        leeway: BOT_FRAMEWORK_LEEWAY,
    };
}
