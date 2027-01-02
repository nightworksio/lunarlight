// Microsoft's Bot Framework: the token it sends with each activity a channel, such as Microsoft
// Teams, posts to a bot, held to the framework's rules as the Rust crate's `openid::BotFramework`
// holds it, which are rules of the openid package. The token is the bearer token of the delivery's one `Authorization`, issued by the
// cloud's issuer for the bot's app id, signed with RS256 alone by a key of the framework's set
// endorsed for the channel, its times held give or take five minutes
// (https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication).

import type { Clock } from '@nightworksio/lunarlight-clock';
import type { IdTokenCheck } from '@nightworksio/lunarlight-openid';

import type { Received } from './delivery.ts';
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

/** The cloud `given` names, `public` where none is given, refused where it names none. */
export function cloudOf(given: BotFrameworkCloud = 'public'): BotFrameworkCloud {
    if (!Object.hasOwn(BOT_FRAMEWORK_CLOUDS, given)) {
        throw new TypeError(`${JSON.stringify(given)} is no cloud of the Bot Framework`);
    }
    return given;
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
    return { keys: listed.filter((key) => endorses(key, channel)) };
}

/** Whether the key `key`, as the set lists it, is endorsed for `channel`. */
function endorses(key: unknown, channel: string): boolean {
    // A key that is no object, which the set passes over, has no endorsements either.
    const named = (key as { readonly endorsements?: unknown } | null | undefined)?.endorsements;
    return Array.isArray(named) && named.includes(channel);
}

/** The `kid` of the key `key`, as the set lists it, where it names one in text. */
function idOf(key: unknown): string | undefined {
    const id = (key as { readonly kid?: unknown } | null | undefined)?.kid;
    return typeof id === 'string' ? id : undefined;
}

/**
 * The keys of the Bot Framework's key set endorsed for one channel, and the ids of those it
 * publishes that are not, as `botFrameworkEndorsement` answers them.
 *
 * A token signed with a key of neither is signed with one the framework does not publish, or not
 * yet: the sign to fetch the set again, now and then. One signed with a key passed over is signed
 * with one the framework publishes for other channels alone, and no fetch changes that.
 */
export class BotFrameworkEndorsement {
    /**
     * The `kid` of each key endorsed for the channel that was read, in the order the set lists
     * them, `null` for one that names none: the keys a token from the channel is checked with.
     */
    readonly endorsed: readonly (string | null)[];
    /**
     * The `kid` of each key the set publishes that is not endorsed for the channel, each once, in
     * the order the set lists them. An id that a key endorsed for the channel has as well is not
     * among them, and a key with no id is not named.
     */
    readonly passedOver: readonly string[];

    constructor(endorsed: readonly (string | null)[], passedOver: readonly string[]) {
        this.endorsed = endorsed;
        this.passedOver = passedOver;
    }

    /**
     * Whether `keyId` names a key the set publishes for other channels alone: a token that names
     * one, as the openid package's `screenIdToken` reads its `keyId`, is `unknown_key` for the
     * channel, and is not the sign to fetch the set again.
     */
    passesOver(keyId: string): boolean {
        return this.passedOver.includes(keyId);
    }
}

/**
 * The keys of the framework's set `jwks`, as it publishes them, parsed, that are endorsed for the
 * channel `channel`, as {@link endorsed} keeps them, and the ids of the keys it publishes for other
 * channels alone, or for none.
 *
 * @throws `Refused` of kind `unusable_key` where the set is not one, as {@link endorsed} does.
 */
export function endorsement(jwks: unknown, channel: string): BotFrameworkEndorsement {
    const kept = endorsed(jwks, channel);
    const listed = (jwks as { readonly keys: readonly unknown[] }).keys;
    // An id is named once, and not where a key endorsed for the channel has it too: the token that
    // names it may be signed by that key.
    const named = new Set(kept.keys.map(idOf));
    const passedOver: string[] = [];
    for (const key of listed) {
        const id = idOf(key);
        if (!endorses(key, channel) && id !== undefined && !named.has(id)) {
            named.add(id);
            passedOver.push(id);
        }
    }
    const read = setOf(kept)
        .keys()
        .map((key) => key.id() ?? null);
    return new BotFrameworkEndorsement(read, passedOver);
}

/**
 * The check of an ID token, as the openid package states one, that the delivery's token is held to:
 * the bearer token of its one `Authorization`, the keys of its set endorsed for its channel, and
 * the rules of its cloud for the bot, a bearer token of RFC 7519 signed with RS256 alone.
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
