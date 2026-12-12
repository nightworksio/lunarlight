// A token request, as a value: the grant it presents, written for the token endpoint the caller
// names.

import { type HttpRequest, unwritable, withHeaders } from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { secure } from './address.ts';
import { MOST_ANSWER_BYTES } from './answer.ts';
import type { Client } from './client.ts';
import { Failure } from './failure.ts';
import { type Encoding, Form, type Secrets, type Value, order } from './form.ts';
import type { Verifier } from './pkce.ts';
import { type Preview, previewOf } from './preview.ts';

/** The grant a JWT is presented as (RFC 7523, section 2.1). */
export const JWT_BEARER = 'urn:ietf:params:oauth:grant-type:jwt-bearer';

/** The grant one token is exchanged for another by (RFC 8693, section 2.1). */
export const TOKEN_EXCHANGE = 'urn:ietf:params:oauth:grant-type:token-exchange';

/** The types of token a token exchange names (RFC 8693, section 3). */
export const tokenType = {
    /** An OAuth 2.0 access token. */
    ACCESS_TOKEN: 'urn:ietf:params:oauth:token-type:access_token',
    /** An OAuth 2.0 refresh token. */
    REFRESH_TOKEN: 'urn:ietf:params:oauth:token-type:refresh_token',
    /** An OpenID Connect ID token. */
    ID_TOKEN: 'urn:ietf:params:oauth:token-type:id_token',
    /** A SAML 1.1 assertion, in base64url. */
    SAML1: 'urn:ietf:params:oauth:token-type:saml1',
    /** A SAML 2.0 assertion, in base64url. */
    SAML2: 'urn:ietf:params:oauth:token-type:saml2',
    /** A JWT, such as the token a CI job is given for a federated credential. */
    JWT: 'urn:ietf:params:oauth:token-type:jwt',
} as const;

/** A form being built, or the first failure in building it. */
type Built = Form | Failure;

/** `form` changed by `change`, or the failure either holds. */
function tried(form: Built, change: (form: Form) => Form): Built {
    if (form instanceof Failure) {
        return form;
    }
    try {
        return change(form);
    } catch (error) {
        return error as Failure;
    }
}

/** What `built` holds, or the failure it holds, thrown. */
function held(built: Built): Form {
    if (built instanceof Failure) {
        throw built;
    }
    return built;
}

/**
 * What a token exchange presents and asks for (RFC 8693, section 2.1).
 *
 * A CI job's own token, exchanged at a security token service for an access token that a workload
 * identity provider trusts it for, is one: its subject is the job's JWT, of the type
 * {@link tokenType}`.JWT`, and its audience the provider. Each method answers a new exchange.
 */
export class Exchange {
    #form: Built;

    /** An exchange of `subject`, a token of the type `subjectType`. */
    constructor(subject: Secret, subjectType: string) {
        this.#form = tried(new Form(), (empty) =>
            empty.add('subject_token', subject).add('subject_token_type', subjectType),
        );
    }

    /** It, presenting `actor`, of the type `actorType`, as the party that acts for the subject. */
    actor(actor: Secret, actorType: string): Exchange {
        const next = new Exchange(actor, actorType);
        next.#form = tried(this.#form, (form) =>
            form.add('actor_token', actor).add('actor_token_type', actorType),
        );
        return next;
    }

    /** The parameters it sends, in the order RFC 8693 lists them. */
    form(): Form {
        return held(this.#form);
    }
}

/** What a grant is made of. */
interface Parts {
    readonly form: Built;
    readonly added: Built;
    readonly exchange: Exchange | undefined;
    readonly anywhere: boolean;
    readonly order: readonly string[];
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
 * A grant presented at a token endpoint, with the parameters it adds.
 *
 * Each constructor names a grant RFC 6749 or its extensions define; one they do not is
 * {@link Grant.extension} with its own parameters. Each method answers a new grant, and what is
 * wrong with a value is answered by {@link Grant.request}, which writes it.
 *
 * Its body is written in the order RFC 6749 and its extensions list the parameters in, the grant's
 * first and the client's last, as the URL Standard writes a form. A caller that holds the bytes it
 * sends to a record, or a service that reads them in one order, names another with
 * {@link Grant.order} and {@link Grant.encoding}.
 */
export class Grant {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /** A grant of the type `type`, with `fields` after it. */
    static #of(
        type: string,
        fields: readonly (readonly [string, Value])[],
        exchange?: Exchange,
    ): Grant {
        const form = tried(new Form(), (empty) =>
            fields.reduce(
                (form, [name, value]) => form.add(name, value),
                empty.add('grant_type', type),
            ),
        );
        return new Grant({
            form,
            added: new Form(),
            exchange,
            anywhere: false,
            order: [],
            encoding: 'form',
            most: MOST_ANSWER_BYTES,
            agent: undefined,
            refused: undefined,
        });
    }

    /** The client credentials grant: a token for the client itself (RFC 6749, section 4.4). */
    static clientCredentials(): Grant {
        return Grant.#of('client_credentials', []);
    }

    /** A refresh token, for a new access token (RFC 6749, section 6). */
    static refresh(token: Secret): Grant {
        return Grant.#of('refresh_token', [['refresh_token', token]]);
    }

    /**
     * A JWT presented as the grant itself (RFC 7523, section 2.1), such as a service account's
     * signed {@link Assertion}.
     */
    static jwtBearer(assertion: Secret): Grant {
        return Grant.#of(JWT_BEARER, [['assertion', assertion]]);
    }

    /**
     * The code a browser came back with (RFC 6749, section 4.1.3), with the `redirect_uri` the
     * authorization request sent, where it sent one, and the verifier whose challenge it sent (RFC
     * 7636, section 4.5).
     */
    static authorizationCode(code: Secret, redirectUri?: string, verifier?: Verifier): Grant {
        const fields: [string, Value][] = [['code', code]];
        if (redirectUri !== undefined) {
            fields.push(['redirect_uri', redirectUri]);
        }
        if (verifier !== undefined) {
            fields.push(['code_verifier', verifier.secret]);
        }
        return Grant.#of('authorization_code', fields);
    }

    /** A token exchange (RFC 8693, section 2.1). */
    static tokenExchange(exchange: Exchange): Grant {
        return Grant.#of(TOKEN_EXCHANGE, [], exchange);
    }

    /**
     * A grant of a type no constructor here names, such as a device code (RFC 8628), its
     * parameters added with {@link Grant.with}.
     */
    static extension(type: string): Grant {
        return Grant.#of(type, []);
    }

    /** It, asking for a token for the resource `uri`; a token exchange may name several (RFC 8693, section 2.1; RFC 8707). */
    resource(uri: string): Grant {
        return this.#added((added) => added.again('resource', uri));
    }

    /** It, asking for a token for `audience`; a token exchange may name several (RFC 8693, section 2.1). */
    audience(audience: string): Grant {
        return this.#added((added) => added.again('audience', audience));
    }

    /** It, asking for `scope`: the scopes, joined by spaces. */
    scope(scope: string): Grant {
        return this.#added((added) => added.add('scope', scope));
    }

    /** It, asking for a token of `type` (RFC 8693, section 2.1). */
    requestedTokenType(type: string): Grant {
        return this.#added((added) => added.add('requested_token_type', type));
    }

    /** It, with the parameter `name` set to `value`: one a service asks for that OAuth does not define. */
    with(name: string, value: string): Grant {
        return this.#added((added) => added.add(name, value));
    }

    /** It, with the parameter `name` set to the credential `value`, which is shown nowhere. */
    withSecret(name: string, value: Secret): Grant {
        return this.#added((added) => added.add(name, value));
    }

    /**
     * It, written for a token endpoint that may be plain `http` to any host, and not to this
     * machine's alone.
     *
     * Where plain `http` to a host other than this machine is taken, it is a choice to send the
     * credential where whoever is on the way can read it: for a service on a network the caller
     * trusts that serves no TLS, such as one beside it on a private network or one a test starts.
     * A login, a fragment and any other scheme are refused all the same.
     */
    allowingHttp(): Grant {
        return new Grant({ ...this.#parts, anywhere: true });
    }

    /**
     * It, writing its body's parameters in `names`' order: those it names first, each where it is
     * named, and the rest after them in the order they are written without it. A parameter given
     * several times, as a token exchange gives each resource, is written at its place in the order
     * it was given, and a name the body does not send is passed over, so one order serves a client
     * with a secret and one without.
     *
     * The order names the client's parameters too, such as `client_id`, and answers a service that
     * reads a body in an order of its own, or a caller that holds the bytes it sends to a record. A
     * service that follows RFC 6749 reads the parameters in any order. {@link Grant.request} throws
     * `bad_setting` for an order that names a parameter twice, though another is given after it.
     */
    order(names: readonly string[]): Grant {
        try {
            return new Grant({ ...this.#parts, order: order(names) });
        } catch (error) {
            return this.#refused(error as Failure);
        }
    }

    /** It, writing its body, and the client's id and secret where it sends them in HTTP Basic, in `encoding`. */
    encoding(encoding: Encoding): Grant {
        return new Grant({ ...this.#parts, encoding });
    }

    /**
     * It, reading no more than `bytes` of the answer, nor more than {@link MOST_ANSWER_BYTES}, which
     * {@link Token.read} reads at most: for a caller that knows how long an answer its service
     * gives, and bounds what a hostile one makes it hold. {@link Grant.request} throws
     * `bad_setting` for a bound that is no safe integer of 0 or more, which the crate's `usize`
     * cannot hold, though another is given after it: `NaN` or one below 0 is no bound a reader can
     * hold an answer to.
     */
    within(bytes: number): Grant {
        return Number.isSafeInteger(bytes) && bytes >= 0
            ? new Grant({ ...this.#parts, most: Math.min(this.#parts.most, bytes) })
            : this.#refused(new Failure('bad_setting'));
    }

    /**
     * It, saying who sends it by its `User-Agent`, `agent`: many services refuse a request that does
     * not say, and the rest can only complain to a sender they can name. {@link Grant.request}
     * throws `bad_setting` for an agent that http's `unwritable` refuses, one with a control
     * character but a tab, which would end the header or start another, with white space at an end,
     * or with a character past ASCII, which each client sends otherwise; and for one that is empty,
     * though a header may be, since a `User-Agent` names at least one product (RFC 9110, section
     * 10.1.5); though another is given after it.
     */
    identified(agent: string): Grant {
        const sent =
            typeof agent === 'string' &&
            agent !== '' &&
            unwritable('User-Agent', agent) === undefined;
        const identified = new Grant({ ...this.#parts, agent });
        return sent ? identified : identified.#refused(new Failure('bad_setting'));
    }

    /**
     * The request that presents it at the token endpoint `endpoint` as `client`.
     *
     * It is a `POST` of a form, which carries credentials and so is a `Secret`. It asks for JSON and
     * reads at most {@link MOST_ANSWER_BYTES} of the answer, or less where {@link Grant.within}
     * says, which {@link Token.read} reads. Its headers are the `User-Agent` where
     * {@link Grant.identified} names one, the `Content-Type`, the `Accept` and the client's
     * `Authorization` where it sends one, in that order.
     *
     * It throws `bad_url` where `endpoint` is not one a credential may be sent to, plain `http`
     * elsewhere than this machine among them unless {@link Grant.allowingHttp} allows it, and
     * `bad_setting` where a value is empty, a parameter is named twice, its own and the client's
     * together, the order names one twice, or the agent cannot be sent.
     */
    request(endpoint: string, client: Client): HttpRequest {
        return this.#written(endpoint, client, 'sent');
    }

    /**
     * The request {@link Grant.request} writes, with every credential it carries left empty, as a
     * {@link Preview}: for a caller that shows what it would send, as a dry run does, holding no
     * credential or not showing one. A preview is no `HttpRequest`, so no client sends it.
     *
     * A credential is written as an empty value whatever it holds, and one that is empty is taken:
     * the grant's own, a token exchanged, and the client's secret or assertion. Everything else is
     * held as the request holds it, so a preview throws what the request throws but for an empty
     * credential.
     */
    preview(endpoint: string, client: Client): Preview {
        return previewOf(this.#written(endpoint, client, 'emptied'));
    }

    /**
     * The request that presents it at `endpoint` as `client`, with its credentials as `secrets`
     * says. One with its credentials emptied is for a preview alone, and never leaves the package.
     */
    #written(endpoint: string, client: Client, secrets: Secrets): HttpRequest {
        const { form, added, exchange, anywhere, order, encoding, most, agent, refused } =
            this.#parts;
        const url = secure(endpoint, false, anywhere);
        let written = held(form).followedBy(held(added));
        if (refused !== undefined) {
            throw refused;
        }
        if (exchange !== undefined) {
            written = written.followedBy(exchange.form());
        }
        written = written.followedBy(client.form()).with(secrets);
        const authorization = client.authorization(encoding, secrets);
        const bare: HttpRequest = {
            method: 'POST',
            url: SecretText.of(url),
            headers: [],
            body: Secret.of(written.ordered(order).written(encoding)),
            mostBytes: most,
        };
        return withHeaders(bare, [
            ...(agent === undefined ? [] : [['User-Agent', SecretText.of(agent)] as const]),
            ['Content-Type', SecretText.of('application/x-www-form-urlencoded')],
            ['Accept', SecretText.of('application/json')],
            ...(authorization === undefined ? [] : [['Authorization', authorization] as const]),
        ]);
    }

    /** It, refused for `failure`, where it was not refused before. */
    #refused(failure: Failure): Grant {
        return new Grant({ ...this.#parts, refused: this.#parts.refused ?? failure });
    }

    /** It, with `change` made to the parameters it adds. */
    #added(change: (added: Form) => Form): Grant {
        const { form, added } = this.#parts;
        // The first failure is the one answered: nothing is added after it.
        const next = form instanceof Failure ? added : tried(added, change);
        return new Grant({ ...this.#parts, added: next });
    }
}
