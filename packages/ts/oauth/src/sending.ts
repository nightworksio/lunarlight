// How a form is sent to an endpoint of the service: what every request that carries a client's
// proof shares, whatever it asks for.
//
// A token request, a device authorization request and a revocation are each a form posted to an
// endpoint as a client, which proves itself the same way at each (RFC 6749, section 2.3; RFC 8628,
// section 3.1; RFC 7009, section 2.1). So each is written here once: the endpoint held to the rule
// a credential is sent by, the body in an order and an encoding, the bound its answer is read
// within, and the `User-Agent` it names.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import { type HttpRequest, httpRequest, unwritable } from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { secure } from './address.ts';
import { MOST_ANSWER_BYTES } from './answer.ts';
import type { Client } from './client.ts';
import { Failure } from './failure.ts';
import { type Encoding, type Form, type Secrets, order } from './form.ts';

/** What a form is sent with. */
interface Parts {
    readonly anywhere: boolean;
    /** The order the parameters are written in, where one is named. */
    readonly order: readonly string[] | undefined;
    readonly encoding: Encoding;
    readonly most: number;
    readonly agent: string | undefined;
    /**
     * The first order, bound or agent it was given that cannot be sent. It is kept whatever is
     * given after it, as the crate keeps it: a later call that replaces the value does not take
     * back that it was refused.
     */
    readonly refused: Failure | undefined;
}

/**
 * How a form is sent: where its endpoint may be, the order and the encoding its body is written in,
 * the bound its answer is read within, and the agent it names, with the first of these that cannot
 * be sent. Each method answers a new one.
 */
export class Sending {
    /**
     * To an endpoint that is `https` or on this machine, in the order its parameters are given, as
     * the URL Standard writes a form, read within {@link MOST_ANSWER_BYTES}, naming no agent.
     */
    static readonly DEFAULT: Sending = new Sending({
        anywhere: false,
        order: undefined,
        encoding: 'form',
        most: MOST_ANSWER_BYTES,
        agent: undefined,
        refused: undefined,
    });

    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /** It, to an endpoint that may be plain `http` to any host. */
    allowingHttp(): Sending {
        return new Sending({ ...this.#parts, anywhere: true });
    }

    /** It, writing the parameters `names` names first, in its order; or refused, where it names one twice. */
    order(names: readonly string[]): Sending {
        try {
            return new Sending({ ...this.#parts, order: order(names) });
        } catch (error) {
            return this.#refused(thrownAs(error, Failure));
        }
    }

    /** It, written in `encoding`. */
    encoding(encoding: Encoding): Sending {
        return new Sending({ ...this.#parts, encoding });
    }

    /**
     * It, reading no more than `bytes` of the answer; or refused, for a bound that is no safe
     * integer of 0 or more, which the crate's `usize` cannot hold: `NaN` or one below 0 is no bound
     * a reader can hold an answer to.
     */
    within(bytes: number): Sending {
        return Number.isSafeInteger(bytes) && bytes >= 0
            ? new Sending({ ...this.#parts, most: Math.min(this.#parts.most, bytes) })
            : this.#refused(new Failure('bad_setting'));
    }

    /**
     * It, naming `agent` as its `User-Agent`; or refused, where http's `unwritable` refuses it or it
     * is empty, since a `User-Agent` names at least one product (RFC 9110, section 10.1.5).
     */
    identified(agent: string): Sending {
        const sent =
            typeof agent === 'string' &&
            agent !== '' &&
            unwritable('User-Agent', agent) === undefined;
        const identified = new Sending({ ...this.#parts, agent });
        return sent ? identified : identified.#refused(new Failure('bad_setting'));
    }

    /**
     * The request that posts the form `form` makes to `endpoint` as `client`, with its credentials
     * as `secrets` says: a `Secret`, since it carries credentials, asking for JSON, and with the
     * `User-Agent` where it names one, the `Content-Type`, the `Accept` and the client's
     * `Authorization` where it sends one, in that order. The endpoint is read first, then what
     * cannot be sent, then the form. A credential bound to hosts holds the request to them, in the
     * `Authorization` and in the body alike.
     *
     * It throws `bad_url` where `endpoint` is not one a credential may be sent to, and `bad_setting`
     * where the form, the order or the agent cannot be sent, or a credential to be sent is empty.
     */
    written(endpoint: string, client: Client, secrets: Secrets, form: () => Form): HttpRequest {
        const { anywhere, order, encoding, most, agent, refused } = this.#parts;
        const url = secure(endpoint, false, anywhere);
        if (refused !== undefined) {
            throw refused;
        }
        const written = form().with(secrets);
        const authorization = client.authorization(encoding, secrets);
        const request = httpRequest({
            method: 'POST',
            url: SecretText.of(url),
            headers: [
                ...(agent === undefined ? [] : [['User-Agent', SecretText.of(agent)] as const]),
                ['Content-Type', SecretText.of('application/x-www-form-urlencoded')],
                ['Accept', SecretText.of('application/json')],
                ...(authorization === undefined ? [] : [['Authorization', authorization] as const]),
            ],
            body: Secret.of(written.ordered(order).written(encoding)),
            mostBytes: most,
        });
        // The credentials in the body hold the request to the hosts they are bound to, as the one
        // in its `Authorization` does itself.
        return request.with({ carries: written.carried() });
    }

    /** It, refused for `failure`, where it was not refused before. */
    #refused(failure: Failure): Sending {
        return new Sending({ ...this.#parts, refused: this.#parts.refused ?? failure });
    }
}
