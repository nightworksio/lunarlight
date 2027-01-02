<?php

// The classes ext-lunarlight registers for `mail` under `Lunarlight\Mail\Vendors\`: a mail
// provider's HTTP API, what a request carries beside a message, a message a provider took, why a
// provider refused, and a message sent through a list of providers in turn. Each request is `http`'s
// `Request`, which the caller's own client sends, and each answer `http`'s `Response`. What holds a
// credential, and what a provider said, is a method. It is never loaded: the extension defines these
// classes. The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Mail\Vendors {
    use Lunarlight\Http\HttpError;
    use Lunarlight\Http\IdempotencyKey;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Mail\Message;
    use Lunarlight\Mail\MessageId;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** A mail provider whose HTTP API a message is sent through, by the name each has in every language. */
    enum Provider: string
    {
        /** Postmark, which takes the message's parts as JSON. */
        case Postmark = 'postmark';

        /** Resend, which takes the message's parts as JSON. */
        case Resend = 'resend';

        /** Mailgun, which takes the message whole as a file of a form. */
        case Mailgun = 'mailgun';

        /** Microsoft Graph's `sendMail`, which takes the message whole in base64. */
        case Graph = 'graph';

        /** Gmail's `users.messages.send`, which takes the message whole as an upload. */
        case Gmail = 'gmail';

        /**
         * Amazon SES's API version 2, which takes the message whole in a JSON request the caller
         * signs.
         */
        case Ses = 'ses';
    }

    /**
     * What went wrong, before a request was sent or in what the provider answered, by the name each has
     * in every language.
     */
    enum Reason: string
    {
        /** The base a request is sent below is not `https`, or plain `http` to this machine. */
        case BadUrl = 'bad_url';

        /** The domain a Mailgun request sends as is not a host name. */
        case BadDomain = 'bad_domain';

        /** The user a request sends as is empty, `.` or `..`. */
        case BadUser = 'bad_user';

        /** A credential holds a character the header it is sent in cannot carry. */
        case BadCredentials = 'bad_credentials';

        /** An address is beyond ASCII, which the provider does not say it takes. */
        case AsciiOnly = 'ascii_only';

        /**
         * The message has blind copies and no `Bcc` field, and the provider reads its recipients
         * from the message's fields alone.
         */
        case BlindUnwritten = 'blind_unwritten';

        /** The message names more recipients than the provider takes. */
        case TooManyRecipients = 'too_many_recipients';

        /** The message is larger than the provider takes, or the provider answered that it is. */
        case TooLarge = 'too_large';

        /** The message carries an inline part and no HTML to show it. */
        case InlineWithoutHtml = 'inline_without_html';

        /** A tag or a metadata entry is one the provider does not take. */
        case BadTag = 'bad_tag';

        /** The thread a message is sent into is not an id the provider gives. */
        case BadThread = 'bad_thread';

        /** The id of a message sent, asked about, is not one the provider gives. */
        case BadId = 'bad_id';

        /** The message holds the boundary of the form it is sent in. */
        case HoldsBoundary = 'holds_boundary';

        /** The request asks for what the provider does not take. */
        case Unsupported = 'unsupported';

        /** The provider refused a recipient of the message. */
        case RejectedRecipient = 'rejected_recipient';

        /** The provider refused for its rate limit or its quota. */
        case RateLimited = 'rate_limited';

        /** The provider did not take the credential, or the credential may not send. */
        case AuthFailed = 'auth_failed';

        /** The provider answered that it is down or failed on its side. */
        case ProviderDown = 'provider_down';

        /** The provider asked to be asked again later. */
        case Transient = 'transient';

        /** The provider refused the request. */
        case Refused = 'refused';

        /** The provider answered with a success that is not what its reference writes. */
        case BadAnswer = 'bad_answer';

        /** The request got no answer, as `$unanswered` says. */
        case Unanswered = 'unanswered';
    }

    /**
     * Why a provider's request was not written, or its answer did not take the message: its reason and
     * provider, and what of the answer is part of it. What the provider said leaves through
     * `answered()` alone, every credential withheld.
     */
    final class VendorError extends RuntimeException implements Explain, Refusal
    {
        /** What went wrong. */
        public readonly Reason $reason;

        /** The provider the request was for. */
        public readonly Provider $provider;

        /** The status the provider answered with, where it answered. */
        public readonly ?int $status;

        /**
         * The provider's own name for the refusal, such as Postmark's `406`, Resend's
         * `validation_error` or Amazon SES's `MessageRejected`, where it named one of ASCII letters,
         * digits and `_`. It is `Exception`'s own property, which PHP lets no class declare again
         * with a type or as `readonly`, so its type and that it is only read are said here.
         *
         * @var ?string
         *
         * @readonly
         */
        public $code;

        /** How many milliseconds the provider asked to be left alone, by its `Retry-After`, where it asked. */
        public readonly ?int $retryAfter;

        /** How many bytes the message is, or how many recipients it names, where its size is the reason. */
        public readonly ?int $count;

        /** How many bytes or recipients it may be, where its size is the reason. */
        public readonly ?int $most;

        /** The client's account of the request nothing answered, its URL without any credential, where nothing did. */
        public readonly ?HttpError $unanswered;

        /**
         * Whether it is about a message sent before, whose `Message-ID` was asked for: that message went
         * out all the same, and only its field is unknown.
         */
        public readonly bool $readBack;

        /** Whether the same request may pass if it is sent again later. */
        public readonly bool $transient;

        /**
         * Whether another provider may take the message this one did not: every reason is this
         * provider's own but a recipient it refused and an inline part with no HTML to show it.
         */
        public readonly bool $elsewhere;

        /**
         * Whether the message may have reached the provider all the same: the request went unanswered
         * after its connection was made.
         */
        public readonly bool $perhapsTaken;

        private function __construct()
        {
        }

        /**
         * At most a few hundred characters of what the provider said, where it answered with a body that
         * was read, with anything that reads as a credential withheld. It may name a recipient's
         * address, so it is no part of the message and no printing shows it.
         */
        public function answered(): ?string
        {
        }

        /** What went wrong. */
        public function reason(): Reason
        {
        }

        /** What went wrong, in `snake_case`, the same in every language. */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * A provider's API at its base, with the credential its requests carry and what the caller sets for
     * every message it sends. Each setting answers a new API. It holds the credential, and shows none.
     * Only its static methods make one.
     */
    final class Api
    {
        /** Postmark's API. */
        public const string POSTMARK_API = 'https://api.postmarkapp.com';

        /** Resend's API. */
        public const string RESEND_API = 'https://api.resend.com';

        /** Mailgun's API in its US region. */
        public const string MAILGUN_API = 'https://api.mailgun.net';

        /** Mailgun's API in its EU region. */
        public const string MAILGUN_EU_API = 'https://api.eu.mailgun.net';

        /** Mailgun's API in its AU region. */
        public const string MAILGUN_AU_API = 'https://api.au.mailgun.net';

        /** Microsoft Graph's global service. */
        public const string GRAPH_API = 'https://graph.microsoft.com';

        /** Gmail's API. */
        public const string GMAIL_API = 'https://gmail.googleapis.com';

        /** The name of Amazon SES's endpoint in a region. */
        public const string SES_ENDPOINT = 'email';

        /** The service an Amazon SES request is signed for. */
        public const string SES_SERVICE = 'ses';

        /** The boundary of the form Mailgun takes a message in, and of Gmail's upload with a thread. */
        public const string FORM_BOUNDARY = '=_form:';

        /** The most bytes of a request Postmark takes. */
        public const int MOST_POSTMARK_BYTES = 10000000;

        /** The most recipients Postmark takes. */
        public const int MOST_POSTMARK_RECIPIENTS = 50;

        /** The most bytes of a request Resend takes. */
        public const int MOST_RESEND_BYTES = 40000000;

        /** The most addresses in Resend's `to`. */
        public const int MOST_RESEND_TO = 50;

        /** The most bytes of a message Mailgun takes. */
        public const int MOST_MAILGUN_BYTES = 25000000;

        /** The most bytes of a message Microsoft Graph takes. */
        public const int MOST_GRAPH_BYTES = 3000000;

        /** The most bytes of a message Gmail's upload takes. */
        public const int MOST_GMAIL_BYTES = 36700160;

        /** The most bytes of a message Amazon SES takes. */
        public const int MOST_SES_BYTES = 30000000;

        /** The most recipients Amazon SES takes. */
        public const int MOST_SES_RECIPIENTS = 50;

        /** The most tags Postmark takes. */
        public const int MOST_POSTMARK_TAGS = 1;

        /** The most characters of a tag Postmark takes. */
        public const int MOST_POSTMARK_TAG = 1000;

        /** The most metadata fields Postmark takes. */
        public const int MOST_POSTMARK_METADATA = 10;

        /** The most characters of a metadata key Postmark takes. */
        public const int MOST_POSTMARK_KEY = 20;

        /** The most characters of a metadata value Postmark takes. */
        public const int MOST_POSTMARK_VALUE = 80;

        /** The most characters of a tag's name or value Resend and Amazon SES take. */
        public const int MOST_NAMED_TAG = 256;

        /** The most tags Mailgun takes. */
        public const int MOST_MAILGUN_TAGS = 3;

        /** The most characters of a tag Mailgun takes. */
        public const int MOST_MAILGUN_TAG = 128;

        /** The most bytes of Mailgun's options and variables. */
        public const int MOST_MAILGUN_OPTIONS = 16384;

        /** The most bytes of an answer that are read. */
        public const int MOST_ANSWER_BYTES = 65536;

        /** The most bytes of a provider's id that is kept. */
        public const int MOST_ID = 256;

        /** The most bytes of a provider's own code for a refusal that is kept. */
        public const int MOST_CODE = 64;

        /** The provider. */
        public readonly Provider $provider;

        /** The base its requests are sent below, and no other URL. */
        public readonly string $base;

        /**
         * Postmark's Email API, sending through the server whose server token is `token`.
         *
         * @throws VendorError of `bad_credentials` where a header cannot carry `token` as it is written
         * @throws ValueError where it is not UTF-8
         */
        public static function postmark(#[SensitiveParameter] Secret $token): self
        {
        }

        /**
         * Resend's API, sending with the API key `key`. Resend refuses a request that names no
         * `User-Agent`, so a caller whose client sends none says who it is with `identified()`.
         *
         * @throws VendorError as `postmark()`
         * @throws ValueError as `postmark()`
         */
        public static function resend(#[SensitiveParameter] Secret $key): self
        {
        }

        /**
         * Mailgun's API, sending as `domain` with the API key `key`. A domain made in another region is
         * reached at its base with `at()`.
         *
         * @throws VendorError of `bad_domain` where `domain` is not a host name, and of
         *                     `bad_credentials` where `key` holds a control character
         * @throws ValueError where `key` is not UTF-8
         */
        public static function mailgun(string $domain, #[SensitiveParameter] Secret $key): self
        {
        }

        /**
         * Microsoft Graph, sending from the mailbox of `user`, its id or its user principal name, with an
         * app's access token `token` granted `Mail.Send`.
         *
         * @throws VendorError of `bad_user` where `user` is empty, `.` or `..`, and as `postmark()` says
         *                     of `token`
         * @throws ValueError as `postmark()`
         */
        public static function graph(string $user, #[SensitiveParameter] Secret $token): self
        {
        }

        /**
         * Microsoft Graph, sending from the mailbox of the user who signed in, `/me`, with that user's
         * access token `token`.
         *
         * @throws VendorError as `postmark()`
         * @throws ValueError as `postmark()`
         */
        public static function graphMe(#[SensitiveParameter] Secret $token): self
        {
        }

        /**
         * Gmail, sending from the mailbox of `user`, its address, with an access token `token` for that
         * user.
         *
         * @throws VendorError as `graph()`
         * @throws ValueError as `postmark()`
         */
        public static function gmail(string $user, #[SensitiveParameter] Secret $token): self
        {
        }

        /**
         * Gmail, sending from the mailbox of the user the access token `token` is for, which Gmail names
         * `me`.
         *
         * @throws VendorError as `postmark()`
         * @throws ValueError as `postmark()`
         */
        public static function gmailMe(#[SensitiveParameter] Secret $token): self
        {
        }

        /**
         * Amazon SES's API version 2 at `base`, the endpoint of a region, such as
         * `https://email.eu-west-1.amazonaws.com`. Its requests carry no credential: the caller signs
         * each for `SES_SERVICE` before it sends it.
         *
         * @throws VendorError of `bad_url` where `base` is not `https`, or plain `http` to this machine
         */
        public static function ses(string $base): self
        {
        }

        /**
         * The same API at `base`: another region, another cloud, or a server on this machine that stands
         * in for the provider in a test.
         *
         * @throws VendorError of `bad_url` where `base` is not `https`, or plain `http` to this machine,
         *                     or has a query, a fragment or a login
         */
        public function at(string $base): self
        {
        }

        /**
         * The same, each request saying it is sent by `agent` in its `User-Agent`. An agent no header
         * carries as it is written is a fault each request names in its headers' `unsendable()`, which
         * no client sends.
         */
        public function identified(string $agent): self
        {
        }

        /**
         * The same, refusing a message of more than `bytes`, in place of the provider's own bound: the
         * request's bytes for Postmark and Resend, and the message's own for the others, before any
         * base64.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function most(int $bytes): self
        {
        }

        /** The same, sending through Postmark's message stream `stream` rather than its default, `outbound`. */
        public function stream(string $stream): self
        {
        }

        /** The same, sending each message through Amazon SES's configuration set `name`. */
        public function configurationSet(string $name): self
        {
        }

        /** The same, Mailgun delivering each message over TLS alone, or not at all. */
        public function requiringTls(): self
        {
        }

        /**
         * The same, asking the provider to track each message's opens and the clicks on its links where
         * `on`, and not to where not, whatever its account says.
         */
        public function tracking(bool $on): self
        {
        }

        /**
         * The request sending `message`, with `extras` where it carries any. It holds the credential,
         * and an Amazon SES request is signed before it is sent.
         *
         * @throws VendorError of what the provider cannot carry, each before anything is written in
         *                     base64: `ascii_only`, `too_many_recipients`, `blind_unwritten`,
         *                     `inline_without_html`, `too_large`, `bad_tag`, `bad_thread`,
         *                     `holds_boundary` and `unsupported`
         */
        public function request(Message $message, ?Extras $extras = null): Request
        {
        }

        /**
         * The request asking Resend for the message it sent as `id`, the `$id` its answer gave, whose
         * answer `readMessageId()` reads: Resend writes each message's `Message-ID` itself.
         *
         * @throws VendorError of `unsupported` where the provider is not Resend, and of `bad_id` where
         *                     `id` is not one it gives
         */
        public function messageIdRequest(string $id): Request
        {
        }

        /**
         * What `response`, the answer to a request it wrote, says: the message sent, with the provider's
         * id for it where it gave one.
         *
         * @throws VendorError for any status but a success, with the status, the provider's own code and
         *                     the wait it asked for: `rejected_recipient`, `rate_limited`, `too_large`,
         *                     `auth_failed`, `provider_down`, `transient` or `refused`
         */
        public function read(Response $response): Sent
        {
        }

        /**
         * The `Message-ID` Resend wrote into the message it sent, as `response`, the answer to
         * `messageIdRequest()`, names it, and `null` where it names none.
         *
         * @throws VendorError whose `$readBack` is true: `unsupported` where the provider is not Resend,
         *                     `bad_answer` where a success is not what Resend writes, and any other
         *                     refusal as `read()` names one
         */
        public function readMessageId(Response $response): ?MessageId
        {
        }
    }

    /**
     * What a request carries beside the message, where its provider takes it: tags, metadata, an
     * idempotency key, and the thread it goes into. A provider asked for what it does not take refuses
     * the request rather than send it without. Each setting answers new extras.
     */
    final class Extras
    {
        /** Nothing beside the message. */
        public function __construct()
        {
        }

        /** The same, with the tag `tag`, a label the provider counts the message under. */
        public function tag(string $tag): self
        {
        }

        /**
         * The same, with `value` under `key`, data the provider keeps with the message and hands back
         * with its events.
         */
        public function metadata(string $key, string $value): self
        {
        }

        /** The same, sent once by a provider that receives it twice under `key`. */
        public function idempotent(IdempotencyKey $key): self
        {
        }

        /**
         * The same, sent into the thread of the sender's mailbox the provider names `thread`: the
         * `$thread` of a message sent before. Gmail adds it to the thread only where the message also
         * answers one of the thread's and has the same subject.
         */
        public function thread(string $thread): self
        {
        }
    }

    /**
     * A message a provider took: the provider, and its id for the message and the thread it filed it in,
     * where it gave them.
     */
    final class Sent
    {
        /** The provider that took it. */
        public readonly Provider $provider;

        /**
         * The provider's id for the message, at most `Api::MOST_ID` bytes of printable ASCII, where it
         * gave one: Microsoft Graph gives none.
         */
        public readonly ?string $id;

        /**
         * The thread of the sender's mailbox the provider filed it in, where it gave one: Gmail's
         * `threadId`, which a reply is sent into with `Extras::thread()`.
         */
        public readonly ?string $thread;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }
    }

    /**
     * A message, the extras sent beside it, and the providers it is sent through, the first first,
     * before any is asked. A refusal of a recipient, and an inline part with no HTML, end the turn,
     * since every provider refuses them alike.
     */
    final class InTurn
    {
        /**
         * `message` with `extras`, or none, sent through `apis` in their order. With no API at all, the
         * turn is over before it starts, the message unsent.
         *
         * @param list<Api> $apis
         *
         * @throws TypeError where one of `apis` is no `Api`
         */
        public function __construct(array $apis, Message $message, ?Extras $extras = null)
        {
        }

        /**
         * The same, ending the turn where a request went unanswered after its connection was made,
         * rather than asking the next provider: the message then arrives at most once, and it may not
         * arrive at all.
         */
        public function atMostOnce(): self
        {
        }

        /**
         * The first step: a `Waiting` with the request for the first provider that can carry the
         * message, or the `Outcome`, where none can.
         */
        public function first(): Waiting|Outcome
        {
        }
    }

    /**
     * A turn waiting for the answer to the request it handed out, which holds the provider's
     * credential, so it leaves through `request()` alone.
     */
    final class Waiting
    {
        /** The API the request is for: its provider, and its base, whose region an Amazon SES request is signed for. */
        public readonly Api $api;

        /**
         * The refusals of the providers asked before this one, in turn.
         *
         * @var list<VendorError>
         */
        public readonly array $refusals;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The request to send: an Amazon SES request is signed first. */
        public function request(): Request
        {
        }

        /**
         * The next step, the request having been answered with `response`: the `Outcome` where the
         * provider took the message or refused it for a reason every provider shares, and otherwise a
         * `Waiting` with the request for the next provider that can carry it.
         */
        public function answered(Response $response): Waiting|Outcome
        {
        }

        /**
         * The next step, the request having gone unanswered as the client's `error` says: the request
         * for the next provider that can carry the message, unless the request may have been taken and
         * the turn sends it at most once.
         */
        public function unanswered(HttpError $error): Waiting|Outcome
        {
        }
    }

    /**
     * What came of a turn: the message sent, and the refusals of the providers asked before the one that
     * took it; or every refusal, in turn.
     */
    final class Outcome
    {
        /** The message as the provider that took it names it, where one did. */
        public readonly ?Sent $sent;

        /**
         * Why each provider asked before, or in place of, the one that took the message did not, in the
         * order they were asked: the last is why the turn ended, where none took it.
         *
         * @var list<VendorError>
         */
        public readonly array $refusals;

        /**
         * The provider of each request that went unanswered after its connection was made, in the order
         * they were asked: each may have sent the message though it never said so.
         *
         * @var list<Provider>
         */
        public readonly array $perhapsSent;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }
    }
}
