// One SMTP session as values (RFC 5321): it hands out the bytes to send, reads the bytes
// received, and asks for TLS where it needs it, so any stream on any runtime carries it.

import { byteLength, upper } from '@nightworksio/lunarlight-shared';
import { SecretText } from '@nightworksio/lunarlight-secret';

import type { Auth, Mechanism } from './auth.ts';
import { isHostName, wellFormed } from './characters.ts';
import { MailError, type Stage } from './error.ts';
import { stuffed } from './mail.ts';
import type { Envelope } from './message.ts';
import { type Reply, Replies } from './reply.ts';

/** What a client says to end a session, whatever came before: the bytes a caller writes on a `quit` step. */
export const QUIT = 'QUIT\r\n';

/** How a connection to a server is secured. */
export type Opening = 'tls' | 'starttls' | 'plain';

/**
 * The port a server takes `opening` on where none is named: 465 for TLS from the first byte, 587
 * for submission upgraded in place (RFC 8314 §3.3, RFC 6409 §3.1), and 25 for a plain session.
 */
export function port(opening: Opening): number {
    return { tls: 465, starttls: 587, plain: 25 }[opening];
}

/**
 * What a dialogue asks for next.
 *
 * - `receive`: read more of what the server sends, and hand it to {@link Dialogue.receive}.
 * - `send`: write `line`, then read what the server sends and hand it to {@link Dialogue.receive}.
 *   A line that carries a credential holds it as a secret: the bytes leave through
 *   {@link SecretText.expose}.
 * - `starttls`: begin TLS on the connection, in place, checking the server's certificate for its
 *   host, and then call {@link Dialogue.secured}. Nothing more is read before TLS begins.
 * - `quit`: the dialogue is over: write {@link QUIT}, read its reply if it is wanted, whatever it
 *   is, and close the connection. Its `outcome` is the server's last reply to what was asked, or
 *   why it was refused.
 */
export type Step =
    | { readonly next: 'receive' }
    | { readonly next: 'send'; readonly line: SecretText }
    | { readonly next: 'starttls' }
    | { readonly next: 'quit'; readonly outcome: Reply | MailError };

/**
 * Every name a {@link Step} gives what comes next, in the order the Rust crate lists them, so that
 * a caller that names its cases by them has one for each.
 */
export const NEXTS: readonly Step['next'][] = ['receive', 'send', 'starttls', 'quit'];

/**
 * A sign-in under way, and the {@link Auth} it signs in with: a session waits for these only once
 * it signs in, so each holds what it sends next.
 */
interface Signing {
    readonly signing: 'authenticating' | 'logging-in';
    readonly auth: Auth;
}

/** What a session waits for a reply to. */
type Awaiting =
    | 'greeting'
    | 'hello'
    | 'starting-tls'
    | Signing
    | 'proving'
    | 'mail'
    | 'recipient'
    | 'data'
    | 'sent';

const RECEIVE: Step = { next: 'receive' };

/** A step that writes `line`, which carries no credential. */
function send(line: string | SecretText): Step {
    return { next: 'send', line: SecretText.of(line) };
}

/**
 * One SMTP session, written without input or output (RFC 5321).
 *
 * The server speaks first, so a caller connects, reads, and hands what it read to
 * {@link Dialogue.receive}, and then does what each {@link Step} says until `quit`. Where
 * {@link Dialogue.receive} throws, the server sent what is no dialogue, and the caller closes the
 * connection and says nothing more.
 *
 * It greets with `EHLO`, upgrades to TLS where its {@link Opening} says so and refuses a server
 * that does not offer it, says `EHLO` again after TLS, signs in where it is given an {@link Auth},
 * and sends one message to every recipient of its envelope or to none: where a server refuses one
 * recipient, nothing is sent, so a message never reaches some of those it names and not the
 * others. It names each failure by its stage and the server's codes alone.
 */
export class Dialogue {
    readonly #hello: string;
    #opening: Opening;
    #auth: Auth | undefined;
    #cleartext = false;
    #envelope: Envelope | undefined;
    #length = 0;
    // The message is set with the envelope, and read once the envelope is sent.
    #data!: string;
    readonly #replies = new Replies();
    #awaiting: Awaiting | undefined = 'greeting';
    #upgrading = false;
    #recipient = 0;
    // What the server offers is read from its answer to EHLO, before anything asks for it.
    #offered!: readonly string[];

    private constructor(hello: string, opening: Opening) {
        this.#hello = hello;
        this.#opening = opening;
    }

    /**
     * A session greeting as `hello`, over a connection opened as `opening`, sending `message` in
     * `envelope`. It throws a `bad_hello` {@link MailError} where `hello` is neither a host name nor
     * an address literal, and why `message` cannot be sent, as {@link stuffed} says.
     */
    static sending(hello: string, opening: Opening, envelope: Envelope, message: string): Dialogue {
        const data = stuffed(message);
        const dialogue = Dialogue.probing(hello, opening);
        dialogue.#envelope = envelope;
        dialogue.#length = byteLength(wellFormed(message));
        dialogue.#data = data;
        return dialogue;
    }

    /**
     * A session greeting as `hello`, over a connection opened as `opening`, that signs in, where it
     * is given an {@link Auth}, and ends before `MAIL FROM`, sending nothing: whether a server takes
     * a sign-in, asked without a message. It throws a `bad_hello` {@link MailError} where `hello`
     * is neither a host name nor an address literal.
     */
    static probing(hello: string, opening: Opening): Dialogue {
        if (!isHostName(hello) && !/^\[[A-Za-z0-9.:]+\]$/.test(hello)) {
            throw new MailError('bad_hello');
        }
        return new Dialogue(hello, opening);
    }

    /** The same session, signing in as `auth` says once the connection is secured. */
    signingIn(auth: Auth): this {
        this.#auth = auth;
        return this;
    }

    /**
     * The same session, sending its credential over a connection that is not secured, as a test
     * server or a relay behind the same wall is reached. Anyone on the way reads it.
     */
    cleartextAllowed(): this {
        this.#cleartext = true;
        return this;
    }

    /**
     * What to do after `bytes`, the next the server sent.
     *
     * It throws a {@link MailError} where the server sent what is no dialogue: `unreadable_reply`
     * and `reply_too_long` as {@link Replies} reads them, `injected` where it sent more after its
     * answer to STARTTLS, before TLS began (RFC 3207 §6), and `out_of_turn` where it sent more
     * than its reply to what was said, which the client did not ask for: the dialogue does not
     * pipeline. It throws `unasked` where the dialogue waits for TLS or has ended. The caller
     * closes the connection without a word.
     */
    receive(bytes: Uint8Array): Step {
        const awaiting = this.#awaiting;
        if (awaiting === undefined) {
            throw new MailError('unasked');
        }
        this.#replies.take(bytes);
        let reply: Reply | undefined;
        try {
            reply = this.#replies.reply();
        } catch (error) {
            this.#awaiting = undefined;
            throw error;
        }
        if (reply === undefined) {
            return RECEIVE;
        }
        const step = this.#next(reply, awaiting);
        if (this.#replies.pending && (step.next === 'starttls' || step.next === 'send')) {
            this.#awaiting = undefined;
            this.#upgrading = false;
            throw new MailError(step.next === 'starttls' ? 'injected' : 'out_of_turn');
        }
        if (step.next === 'quit') {
            this.#awaiting = undefined;
        }
        return step;
    }

    /**
     * What to do once TLS has begun on the connection, as a `starttls` step asked: greet the server
     * again, as RFC 3207 §4.2 says, forgetting what it offered in the clear. It throws an `unasked`
     * {@link MailError} where the dialogue did not ask for TLS.
     */
    secured(): Step {
        if (!this.#upgrading) {
            throw new MailError('unasked');
        }
        this.#upgrading = false;
        this.#opening = 'tls';
        return this.#ehlo();
    }

    /** What follows `reply` to a step of signing in. */
    #signed(reply: Reply, { signing, auth }: Signing): Step {
        return signing === 'authenticating'
            ? this.#authenticated(reply, auth)
            : this.#loggedIn(reply, auth);
    }

    #next(reply: Reply, awaiting: Awaiting): Step {
        if (typeof awaiting === 'object') {
            return this.#signed(reply, awaiting);
        }
        switch (awaiting) {
            case 'greeting':
                return reply.code === 220 ? this.#ehlo() : failed(reply, 'greeting');
            case 'hello':
                return this.#helloAnswered(reply);
            case 'starting-tls':
                if (reply.code !== 220) {
                    return failed(reply, 'starttls');
                }
                this.#awaiting = undefined;
                this.#upgrading = true;
                return { next: 'starttls' };
            case 'proving':
                return reply.code === 235 ? this.#mail(reply) : failed(reply, 'auth');
            case 'mail':
                return reply.code === 250 ? this.#to(0) : failed(reply, 'mail');
            case 'recipient':
                return this.#recipientAnswered(reply);
            case 'data':
                if (reply.code !== 354) {
                    return failed(reply, 'data');
                }
                this.#awaiting = 'sent';
                return send(this.#data);
            case 'sent':
                return reply.code === 250 ? this.#done(reply) : failed(reply, 'message');
        }
    }

    /** The session ended with what was asked done, on `last`, the last reply. */
    #done(last: Reply): Step {
        return { next: 'quit', outcome: last };
    }

    #ehlo(): Step {
        this.#awaiting = 'hello';
        return send(`EHLO ${this.#hello}\r\n`);
    }

    #helloAnswered(reply: Reply): Step {
        if (reply.code !== 250) {
            return failed(reply, 'hello');
        }
        // What it offers replaces what it offered before TLS began.
        this.#offered = reply.lines.slice(1).map((line) => upper(line));
        if (this.#opening === 'starttls') {
            if (!this.#offers('STARTTLS')) {
                return { next: 'quit', outcome: new MailError('no_starttls', { stage: 'hello' }) };
            }
            this.#awaiting = 'starting-tls';
            return send('STARTTLS\r\n');
        }
        return this.#authenticate(reply);
    }

    #offers(keyword: string): boolean {
        return this.#offered.some((line) => line.split(' ')[0] === keyword);
    }

    #offersMechanism(mechanism: Mechanism): boolean {
        return this.#offered.some(
            (line) =>
                (line.startsWith('AUTH ') || line.startsWith('AUTH=')) &&
                line.slice(5).split(' ').includes(mechanism),
        );
    }

    /**
     * The most bytes the server takes in one message, where its `SIZE` names a bound (RFC 1870 §4);
     * `SIZE 0` names none. A bound beyond what a number holds exactly is as good as none, and is
     * held as the most it holds, so the size is still named.
     */
    #size(): number | undefined {
        for (const line of this.#offered) {
            // The bound is the word after `SIZE`, digits with a sign or not; zeros in front of
            // them say nothing, and are read off as the number is read. Matching them apart from
            // the digits would make a long run of zeros take as long as its square.
            const digits = /^SIZE \+?(\d+)(?: |$)/.exec(line)?.[1];
            const bound = digits === undefined ? undefined : BigInt(digits);
            // Zero names no bound, and beyond 64 bits a bound is no number the Rust crate reads.
            if (bound !== undefined && bound !== 0n && bound <= 0xff_ff_ff_ff_ff_ff_ff_ffn) {
                return Math.min(Number(bound), Number.MAX_SAFE_INTEGER);
            }
        }
        return undefined;
    }

    /** Signs in, or sends the mail, after `reply`, the server's answer to its greeting. */
    #authenticate(reply: Reply): Step {
        const auth = this.#auth;
        if (auth === undefined) {
            return this.#mail(reply);
        }
        if (this.#opening === 'plain' && !this.#cleartext) {
            return { next: 'quit', outcome: new MailError('cleartext', { stage: 'auth' }) };
        }
        if (!this.#offersMechanism(auth.mechanism)) {
            return { next: 'quit', outcome: new MailError('no_mechanism', { stage: 'hello' }) };
        }
        // PLAIN sends its whole credential in its first line, so every answer but 235 refuses it,
        // as one refuses the last line of the others.
        this.#awaiting = { signing: 'authenticating', auth };
        return send(auth.first());
    }

    #authenticated(reply: Reply, auth: Auth): Step {
        if (reply.code === 235) {
            return this.#mail(reply);
        }
        if (auth.mechanism === 'LOGIN' && reply.code === 334) {
            this.#awaiting = { signing: 'logging-in', auth };
            return send(auth.usernameLine());
        }
        // A server that refuses a token answers 334 with what it refused, and waits for an empty
        // line before its 535.
        if (auth.mechanism === 'XOAUTH2' && reply.code === 334) {
            this.#awaiting = 'proving';
            return send('\r\n');
        }
        return failed(reply, 'auth');
    }

    #loggedIn(reply: Reply, auth: Auth): Step {
        if (reply.code === 334) {
            this.#awaiting = 'proving';
            return send(auth.passwordLine());
        }
        return failed(reply, 'auth');
    }

    /** Sends the envelope after `reply`, the last answer, or ends there where there is none to send. */
    #mail(reply: Reply): Step {
        const envelope = this.#envelope;
        if (envelope === undefined) {
            return this.#done(reply);
        }
        const most = this.#size();
        if (most !== undefined && this.#length > most) {
            return {
                next: 'quit',
                outcome: new MailError('too_large', { sizes: [this.#length, most] }),
            };
        }
        const utf8 = envelope.needsUtf8;
        if (utf8 && !this.#offers('SMTPUTF8')) {
            return { next: 'quit', outcome: new MailError('no_smtputf8', { stage: 'hello' }) };
        }
        this.#awaiting = 'mail';
        const size = most === undefined ? '' : ` SIZE=${this.#length}`;
        return send(`MAIL FROM:<${envelope.from.toString()}>${utf8 ? ' SMTPUTF8' : ''}${size}\r\n`);
    }

    #to(index: number): Step {
        const to = this.#envelope?.to[index];
        if (to !== undefined) {
            this.#recipient = index;
            this.#awaiting = 'recipient';
            return send(`RCPT TO:<${to.toString()}>\r\n`);
        }
        this.#awaiting = 'data';
        return send('DATA\r\n');
    }

    #recipientAnswered(reply: Reply): Step {
        if (reply.code === 250 || reply.code === 251) {
            return this.#to(this.#recipient + 1);
        }
        return {
            next: 'quit',
            outcome: refusal(reply, 'recipient').with({ recipient: this.#recipient }),
        };
    }
}

/** Ends the session for `reply`, not the one asked for at `stage`. */
function failed(reply: Reply, stage: Stage): Step {
    return { next: 'quit', outcome: refusal(reply, stage) };
}

/** Why `reply` at `stage` ends the session: a transient failure where it is one, a refusal else. */
function refusal(reply: Reply, stage: Stage): MailError {
    return new MailError(Math.floor(reply.code / 100) === 4 ? 'transient' : 'refused', {
        stage,
        code: reply.code,
        enhanced: reply.enhanced,
    });
}
