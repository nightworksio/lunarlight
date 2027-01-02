// A message sent through a list of providers in turn, the next asked where one refuses it for a
// reason another may not share or leaves it unanswered, as the Rust crate's `vendors::InTurn` sends
// it. Nothing here sends:
// each step hands out the request to send and is handed what came of it.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import type { HttpError, HttpRequest, HttpResponse } from '@nightworksio/lunarlight-http';

import type { Message } from '../message.ts';
import type { Sent } from './answer.ts';
import type { Api, Extras } from './api.ts';
import { type Provider, VendorError } from './error.ts';

/** How a turn ends. */
export interface TurnOptions {
    /**
     * Whether the turn ends where a request went unanswered after its connection was made, rather
     * than asking the next provider: the message then arrives at most once, where otherwise it may
     * arrive twice, and it may not arrive at all.
     */
    readonly atMostOnce?: boolean;
}

/** What to do next: send a {@link Waiting}'s request, or nothing, the turn being over. */
export type Next = Waiting | Outcome;

/**
 * The first step of sending `message` with `extras` through `apis` in their order: the request for
 * the first provider that can carry it, or the end, where none can. A provider is passed over where
 * it refuses the message for a reason another may not share ({@link VendorError.elsewhere}), where
 * its request cannot be written, where its answer refuses it and where the request goes unanswered;
 * a refused recipient and an inline part with no HTML end the turn, as every provider refuses them.
 * A request that went unanswered after its connection was made may have been taken all the same, so
 * the next provider may send the message a second time, the lesser harm for most mail, and
 * {@link Outcome.perhapsSent} names each provider that may have sent it; `atMostOnce` ends the turn
 * there instead. An agent that cannot be written as one header throws http's `HeaderError` where
 * its request is made, as {@link Api.request} does.
 */
export function inTurn(
    apis: readonly Api[],
    message: Message,
    extras: Extras = {},
    options: TurnOptions = {},
): Next {
    return from({ apis, message, extras, once: options.atMostOnce === true }, [], 0);
}

/** A turn, before any provider is asked. */
interface Turn {
    readonly apis: readonly Api[];
    readonly message: Message;
    readonly extras: Extras;
    readonly once: boolean;
}

/**
 * The request for the first provider from the one at `at` on that can carry the message, each that
 * cannot refusing it in turn after the `refusals` so far.
 */
function from(turn: Turn, refusals: readonly VendorError[], at: number): Next {
    const refused = [...refusals];
    for (const [place, api] of turn.apis.entries()) {
        if (place < at) {
            continue;
        }
        let request: HttpRequest;
        try {
            request = api.request(turn.message, turn.extras);
        } catch (error) {
            if (!(error instanceof VendorError)) {
                throw error;
            }
            refused.push(error);
            if (!error.elsewhere) {
                return new Outcome(undefined, refused);
            }
            continue;
        }
        return new Waiting(turn, refused, place, api, request);
    }
    return new Outcome(undefined, refused);
}

/** A turn waiting for the answer to the request it handed out. */
export class Waiting {
    readonly #turn: Turn;
    readonly #at: number;
    /** The request to send, which {@link Waiting.api} wrote: an Amazon SES request is signed first. */
    readonly request: HttpRequest;
    /** The API the request is for: its provider, and its base, whose region SES is signed for. */
    readonly api: Api;
    /** The refusals of the providers asked before this one, in turn. */
    readonly refusals: readonly VendorError[];

    /** @internal */
    constructor(
        turn: Turn,
        refusals: readonly VendorError[],
        at: number,
        api: Api,
        request: HttpRequest,
    ) {
        this.#turn = turn;
        this.#at = at;
        this.refusals = refusals;
        this.api = api;
        this.request = request;
    }

    /**
     * The next step, the request having been answered with `response`: the end where the provider
     * took the message or refused it for a reason every provider shares, and otherwise the request
     * for the next provider that can carry it.
     */
    answered(response: HttpResponse): Next {
        let sent: Sent;
        try {
            sent = this.api.read(response);
        } catch (error) {
            // Reading an answer throws its refusal, and nothing else.
            return this.#refused(thrownAs(error, VendorError));
        }
        return new Outcome(sent, this.refusals);
    }

    /**
     * The next step, the request having gone unanswered as the client's `error` says, which is what
     * a sender throws where nothing answered: the request for the next provider that can carry the
     * message, unless the request may have been taken and the turn sends it at most once. The
     * refusal keeps the error, as `answer.unansweredBy`.
     */
    unanswered(error: HttpError): Next {
        const refused = new VendorError('unanswered', this.api.provider, { unansweredBy: error });
        if (refused.perhapsTaken && this.#turn.once) {
            return new Outcome(undefined, [...this.refusals, refused]);
        }
        return this.#refused(refused);
    }

    #refused(refused: VendorError): Next {
        const refusals = [...this.refusals, refused];
        return refused.elsewhere
            ? from(this.#turn, refusals, this.#at + 1)
            : new Outcome(undefined, refusals);
    }
}

/**
 * What came of a turn: the message sent, and the refusals of the providers asked before the one
 * that took it; or every refusal, in turn, the last why the turn ended.
 */
export class Outcome {
    /** The message as the provider that took it names it, where one did. */
    readonly sent: Sent | undefined;
    /** Why each provider asked before, or in place of, the one that took the message did not. */
    readonly refusals: readonly VendorError[];

    /** @internal */
    constructor(sent: Sent | undefined, refusals: readonly VendorError[]) {
        this.sent = sent;
        this.refusals = refusals;
    }

    /**
     * The provider of each request that went unanswered after its connection was made, in the order
     * they were asked: each may have sent the message though it never said so, beside the one that
     * took it, where one did. Where none is named, the message arrived once or not at all, as
     * {@link Outcome.sent} says.
     */
    get perhapsSent(): readonly Provider[] {
        return this.refusals
            .filter((refused) => refused.perhapsTaken)
            .map((refused) => refused.provider);
    }
}
