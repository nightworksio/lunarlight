<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use Lunarlight\Mail\Internal\Awaiting;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * One SMTP session, written without input or output (RFC 5321).
 *
 * The server speaks first, so a caller connects, reads, and hands what it read to
 * {@see self::receive()}, and then does what each {@see Step} says until {@see Next::Quit}. Where
 * {@see self::receive()} throws, the server sent what is no dialogue, and the caller closes the
 * connection and says nothing more.
 *
 * It greets with `EHLO`, upgrades to TLS where its {@see Opening} says so and refuses a server
 * that does not offer it, says `EHLO` again after TLS, signs in where it is given an {@see Auth},
 * and sends one message to every recipient of its envelope or to none: where a server refuses one
 * recipient, nothing is sent, so a message never reaches some of those it names and not the
 * others. It names each failure by its stage and the server's codes alone.
 */
final class Dialogue
{
    /** What a client says to end a session, whatever came before: the bytes a caller writes on {@see Next::Quit}. */
    public const string QUIT = "QUIT\r\n";

    private ?Auth $auth = null;

    private bool $cleartext = false;

    private ?Envelope $envelope = null;

    private int $length = 0;

    private string $data = '';

    private Replies $replies;

    /** What the session waits for a reply to, or null where it waits for TLS or has ended. */
    private ?Awaiting $awaiting = Awaiting::Greeting;

    private bool $upgrading = false;

    /** The recipient whose `RCPT TO` waits for its reply. */
    private int $recipient = 0;

    /** @var list<string> */
    private array $offered = [];

    private ?Reply $last = null;

    private function __construct(#[SensitiveParameter] private readonly string $hello, private Opening $opening)
    {
        $this->replies = new Replies();
    }

    /**
     * A session greeting as `hello`, over a connection opened as `opening`, sending `message` in
     * `envelope`.
     *
     * @throws MailError {@see Kind::BadHello} where `hello` is neither a host name nor an address
     *                   literal, and why `message` cannot be sent, as {@see Mail::stuffed()} says
     */
    public static function sending(
        #[SensitiveParameter]
        string $hello,
        Opening $opening,
        Envelope $envelope,
        #[SensitiveParameter]
        string $message,
    ): self {
        $data = Mail::stuffed($message);
        $dialogue = self::probing($hello, $opening);
        $dialogue->envelope = $envelope;
        $dialogue->length = \strlen(Characters::text($message));
        $dialogue->data = $data;

        return $dialogue;
    }

    /**
     * A session greeting as `hello`, over a connection opened as `opening`, that signs in, where
     * it is given an {@see Auth}, and ends before `MAIL FROM`, sending nothing: whether a server
     * takes a sign-in, asked without a message.
     *
     * @throws MailError {@see Kind::BadHello} where `hello` is neither a host name nor an address literal
     */
    public static function probing(#[SensitiveParameter] string $hello, Opening $opening): self
    {
        $literal = preg_match('/^\[[A-Za-z0-9.:]+\]$/D', $hello) === 1;
        if (!Characters::hostName($hello) && !$literal) {
            throw new MailError(Kind::BadHello);
        }

        return new self($hello, $opening);
    }

    /** The same session, signing in as `auth` says once the connection is secured. */
    public function signingIn(Auth $auth): self
    {
        $this->auth = $auth;

        return $this;
    }

    /**
     * The same session, sending its credential over a connection that is not secured, as a test
     * server or a relay behind the same wall is reached. Anyone on the way reads it.
     */
    public function cleartextAllowed(): self
    {
        $this->cleartext = true;

        return $this;
    }

    /**
     * What to do after `bytes`, the next the server sent.
     *
     * @throws MailError where the server sent what is no dialogue: {@see Kind::UnreadableReply}
     *                   and {@see Kind::ReplyTooLong} as {@see Replies} reads them, {@see Kind::Injected} where
     *                   it sent more after its answer to STARTTLS, before TLS began (RFC 3207 §6), and
     *                   {@see Kind::OutOfTurn} where it sent more than its reply to what was said, which the
     *                   client did not ask for: the dialogue does not pipeline. {@see Kind::Unasked} where the
     *                   dialogue waits for TLS or has ended. The caller closes the connection without a word.
     */
    public function receive(#[SensitiveParameter] string $bytes): Step
    {
        $awaiting = $this->awaiting;
        if ($awaiting === null) {
            throw new MailError(Kind::Unasked);
        }
        $this->replies->take($bytes);
        try {
            $reply = $this->replies->reply();
        } catch (MailError $error) {
            $this->awaiting = null;

            throw $error;
        }
        if ($reply === null) {
            return Step::receive();
        }
        $step = $this->next($reply, $awaiting);
        if ($this->replies->pending() && ($step->next === Next::StartTls || $step->next === Next::Send)) {
            $this->awaiting = null;
            $this->upgrading = false;

            throw new MailError($step->next === Next::StartTls ? Kind::Injected : Kind::OutOfTurn);
        }
        if ($step->next === Next::Quit) {
            $this->awaiting = null;
        }

        return $step;
    }

    /**
     * What to do once TLS has begun on the connection, as {@see Next::StartTls} asked: greet the
     * server again, as RFC 3207 §4.2 says, forgetting what it offered in the clear.
     *
     * @throws MailError {@see Kind::Unasked} where the dialogue did not ask for TLS
     */
    public function secured(): Step
    {
        if (!$this->upgrading) {
            throw new MailError(Kind::Unasked);
        }
        $this->upgrading = false;
        $this->opening = Opening::Tls;

        return $this->ehlo();
    }

    private function next(Reply $reply, Awaiting $awaiting): Step
    {
        $this->last = $reply;

        return match ($awaiting) {
            Awaiting::Greeting => $reply->code === 220 ? $this->ehlo() : self::failed($reply, Stage::Greeting),
            Awaiting::Hello => $this->hello($reply),
            Awaiting::StartingTls => $reply->code === 220 ? $this->upgrade() : self::failed($reply, Stage::StartTls),
            Awaiting::Authenticating => $this->authenticated($reply),
            Awaiting::LoggingIn => $this->loggedIn($reply),
            Awaiting::Proving => $reply->code === 235 ? $this->mail() : self::failed($reply, Stage::Auth),
            Awaiting::Mail => $reply->code === 250 ? $this->recipient(0) : self::failed($reply, Stage::Mail),
            Awaiting::Recipient => $this->recipientAnswered($reply),
            Awaiting::Data => $reply->code === 354 ? $this->data() : self::failed($reply, Stage::Data),
            Awaiting::Sent => $reply->code === 250 ? $this->done() : self::failed($reply, Stage::Message),
        };
    }

    /** The session ended with what was asked done, on the last reply. */
    private function done(): Step
    {
        $last = $this->last ?? new MailError(Kind::Unasked);
        $this->last = null;

        return Step::quit($last);
    }

    private function upgrade(): Step
    {
        $this->awaiting = null;
        $this->upgrading = true;

        return Step::startTls();
    }

    private function data(): Step
    {
        $this->awaiting = Awaiting::Sent;

        return Step::send(SecretText::of($this->data));
    }

    private function ehlo(): Step
    {
        $this->awaiting = Awaiting::Hello;
        $this->offered = [];

        return Step::send(SecretText::of("EHLO {$this->hello}\r\n"));
    }

    private function hello(Reply $reply): Step
    {
        if ($reply->code !== 250) {
            return self::failed($reply, Stage::Hello);
        }
        $this->offered = array_map(strtoupper(...), \array_slice($reply->lines, 1));
        if ($this->opening === Opening::StartTls) {
            if (!$this->offers('STARTTLS')) {
                return Step::quit(new MailError(Kind::NoStartTls, Stage::Hello));
            }
            $this->awaiting = Awaiting::StartingTls;

            return Step::send(SecretText::of("STARTTLS\r\n"));
        }

        return $this->authenticate();
    }

    private function offers(#[SensitiveParameter] string $keyword): bool
    {
        foreach ($this->offered as $line) {
            if (explode(' ', $line)[0] === $keyword) {
                return true;
            }
        }

        return false;
    }

    /** Whether the server offers `mechanism` in an `AUTH` or an `AUTH=` line. */
    private function offersMechanism(Mechanism $mechanism): bool
    {
        foreach ($this->offered as $line) {
            if (str_starts_with($line, 'AUTH ') || str_starts_with($line, 'AUTH=')) {
                if (\in_array($mechanism->value, explode(' ', substr($line, 5)), true)) {
                    return true;
                }
            }
        }

        return false;
    }

    /**
     * The most bytes the server takes in one message, where its `SIZE` names a bound (RFC 1870
     * §4); `SIZE 0` names none. A bound beyond what PHP counts to is as good as none, and is
     * held as the most PHP counts to, so the size is still named.
     */
    private function size(): ?int
    {
        foreach ($this->offered as $line) {
            $words = explode(' ', $line);
            if ($words[0] !== 'SIZE') {
                continue;
            }
            $number = preg_match('/^\+?([0-9]+)$/D', $words[1] ?? '', $digits) === 1 ? ltrim($digits[1], '0') : '';
            // Zero names no bound, and beyond 64 bits a bound is no number the Rust crate reads.
            if (
                $number === ''
                || \strlen($number) > 20
                || (\strlen($number) === 20 && strcmp($number, '18446744073709551615') > 0)
            ) {
                continue;
            }

            // PHP reads a number beyond what it counts to as the most it counts to.
            return (int) $number;
        }

        return null;
    }

    private function authenticate(): Step
    {
        if ($this->auth === null) {
            return $this->mail();
        }
        if ($this->opening === Opening::Plain && !$this->cleartext) {
            return Step::quit(new MailError(Kind::Cleartext, Stage::Auth));
        }
        if (!$this->offersMechanism($this->auth->mechanism)) {
            return Step::quit(new MailError(Kind::NoMechanism, Stage::Hello));
        }
        $this->awaiting = $this->auth->mechanism === Mechanism::Plain ? Awaiting::Proving : Awaiting::Authenticating;

        return Step::send($this->auth->first());
    }

    private function authenticated(Reply $reply): Step
    {
        $auth = $this->auth;
        \assert($auth !== null, 'only a session that signs in waits for an answer to it');
        if ($reply->code === 235) {
            return $this->mail();
        }
        $mechanism = $auth->mechanism;
        if ($mechanism === Mechanism::Login && $reply->code === 334) {
            $this->awaiting = Awaiting::LoggingIn;

            return Step::send($auth->usernameLine());
        }
        // A server that refuses a token answers 334 with what it refused, and waits for an
        // empty line before its 535.
        if ($mechanism === Mechanism::Xoauth2 && $reply->code === 334) {
            $this->awaiting = Awaiting::Proving;

            return Step::send(SecretText::of("\r\n"));
        }

        return self::failed($reply, Stage::Auth);
    }

    private function loggedIn(Reply $reply): Step
    {
        $auth = $this->auth;
        \assert($auth !== null, 'only a session that signs in waits for an answer to it');
        if ($reply->code === 334) {
            $this->awaiting = Awaiting::Proving;

            return Step::send($auth->passwordLine());
        }

        return self::failed($reply, Stage::Auth);
    }

    private function mail(): Step
    {
        if ($this->envelope === null) {
            return $this->done();
        }
        $most = $this->size();
        if ($most !== null && $this->length > $most) {
            return Step::quit(MailError::tooLarge($this->length, $most));
        }
        $utf8 = $this->envelope->needsUtf8();
        if ($utf8 && !$this->offers('SMTPUTF8')) {
            return Step::quit(new MailError(Kind::NoSmtpUtf8, Stage::Hello));
        }
        $line = "MAIL FROM:<{$this->envelope->from}>" . ($utf8 ? ' SMTPUTF8' : '')
            . ($most === null ? '' : " SIZE={$this->length}") . "\r\n";
        $this->awaiting = Awaiting::Mail;

        return Step::send(SecretText::of($line));
    }

    private function recipient(int $index): Step
    {
        $envelope = $this->envelope;
        \assert($envelope !== null, 'only a session that sends a message names its recipients');
        $to = $envelope->to[$index] ?? null;
        if ($to !== null) {
            $this->recipient = $index;
            $this->awaiting = Awaiting::Recipient;

            return Step::send(SecretText::of("RCPT TO:<{$to}>\r\n"));
        }
        $this->awaiting = Awaiting::Data;

        return Step::send(SecretText::of("DATA\r\n"));
    }

    private function recipientAnswered(Reply $reply): Step
    {
        if ($reply->code === 250 || $reply->code === 251) {
            return $this->recipient($this->recipient + 1);
        }
        $step = self::failed($reply, Stage::Recipient);

        return Step::quit(($step->error ?? new MailError(Kind::Unasked))->recipientAt($this->recipient));
    }

    /**
     * Ends the session for `reply`, not the one asked for at `stage`: a transient failure where it
     * is one, a refusal else.
     */
    private static function failed(Reply $reply, Stage $stage): Step
    {
        $kind = $reply->transient() ? Kind::Transient : Kind::Refused;

        return Step::quit((new MailError($kind, $stage))->answered($reply->code, $reply->enhanced));
    }
}
