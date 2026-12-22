import type { Clock } from '../../clock/src/index.ts';
import type { Received } from './delivery.ts';
import type { IdTokenCheck } from './id-token.ts';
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
export declare const BOT_FRAMEWORK_CLOUDS: Readonly<Record<BotFrameworkCloud, BotFrameworkRow>>;
/**
 * The claim that names the service the activity a token came with is answered through. It is
 * written in lower case, as the Bot Connector writes it and Microsoft's own SDKs read it
 * (`AuthenticationConstants.ServiceUrlClaim`), though the authentication page spells it
 * `serviceUrl`. A claim's name is compared as it is written, so a token that names `serviceUrl`
 * vouches for no service. The activity's own `serviceUrl` member is spelt as the page spells it.
 */
export declare const SERVICE_URL = "serviceurl";
/** How far, in seconds, the Bot Framework's clock and this one may differ: five minutes. */
export declare const BOT_FRAMEWORK_LEEWAY = 300;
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
export declare function cloudOf(given?: BotFrameworkCloud): BotFrameworkCloud;
/**
 * The keys of the framework's set `jwks`, as it publishes them, parsed, that are endorsed for the
 * channel `channel`: those whose `endorsements` list names it, as it is written. A token signed
 * with a key endorsed for other channels alone names a key that is not among them, and is
 * `unknown_key`. The whole set is held to the limits `crypto` reads one within, and one that is
 * not a set is `unusable_key`.
 */
export declare function endorsed(jwks: unknown, channel: string): {
    readonly keys: unknown[];
};
/**
 * The keys of the Bot Framework's key set endorsed for one channel, and the ids of those it
 * publishes that are not, as `botFrameworkEndorsement` answers them.
 *
 * A token signed with a key of neither is signed with one the framework does not publish, or not
 * yet: the sign to fetch the set again, now and then. One signed with a key passed over is signed
 * with one the framework publishes for other channels alone, and no fetch changes that.
 */
export declare class BotFrameworkEndorsement {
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
    constructor(endorsed: readonly (string | null)[], passedOver: readonly string[]);
    /**
     * Whether `keyId` names a key the set publishes for other channels alone: a token that names
     * one, as `screenIdToken` reads its `keyId`, is `unknown_key` for the channel, and is not
     * the sign to fetch the set again.
     */
    passesOver(keyId: string): boolean;
}
/**
 * The keys of the framework's set `jwks`, as it publishes them, parsed, that are endorsed for the
 * channel `channel`, as {@link endorsed} keeps them, and the ids of the keys it publishes for other
 * channels alone, or for none.
 *
 * @throws `Refused` of kind `unusable_key` where the set is not one, as {@link endorsed} does.
 */
export declare function endorsement(jwks: unknown, channel: string): BotFrameworkEndorsement;
/**
 * The check of an ID token the delivery's token is held to: the bearer token of its one
 * `Authorization`, the keys of its set endorsed for its channel, and the rules of its cloud for the
 * bot, a bearer token of RFC 7519 signed with RS256 alone.
 */
export declare function botFrameworkCheck(delivery: BotFrameworkDelivery): IdTokenCheck;
