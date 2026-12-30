<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\IdempotencyKey;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Mail\Address;
use Lunarlight\Mail\Attachment;
use Lunarlight\Mail\Auth;
use Lunarlight\Mail\Dialogue;
use Lunarlight\Mail\Envelope;
use Lunarlight\Mail\Mail;
use Lunarlight\Mail\Mailbox;
use Lunarlight\Mail\MailError;
use Lunarlight\Mail\Message;
use Lunarlight\Mail\MessageId;
use Lunarlight\Mail\Next;
use Lunarlight\Mail\Opening;
use Lunarlight\Mail\Recipients;
use Lunarlight\Mail\Replies;
use Lunarlight\Mail\Vendors;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Every vector of `vectors/mail/`, answered by the extension's classes as the crate's own runner
 * answers it: addresses, mailboxes and message ids read, each part of a message written alone and
 * the message written whole, a server's replies read, an SMTP dialogue driven by a scripted server,
 * and a message handed to a provider's HTTP API, its answers read, and sent through providers in
 * turn. The shapes are written at the head of `crates/lunarlight-mail/tests/vectors.rs`. A dialogue
 * carried over a connection, `vectors/mail/conversation/`, is the crate's alone, as its
 * `CRATE-ONLY.md` says. Every field of a case is read before anything is made of them, as a refusal
 * ends the case.
 *
 * @phpstan-type Attached array{filename: string, type: string, content: string, content_id: ?string}
 * @phpstan-type Letter array{
 *     from: string, to: list<string>, cc: list<string>, bcc: list<string>, reply_to: ?string,
 *     subject: ?string, text: ?string, html: ?string, id: string, date: string, in_reply_to: ?string,
 *     references: list<string>, fields: list<array{string, string}>, bcc_written: bool,
 *     attachments: list<Attached>, most: ?int,
 * }
 * @phpstan-type Setting array{
 *     provider: string, credential: ?string, base: ?string, domain: ?string, user: ?string,
 *     agent: ?string, most: ?int, stream: ?string, configuration_set: ?string, require_tls: bool,
 *     tracking: ?bool,
 * }
 * @phpstan-type Beside array{
 *     tags: list<string>, metadata: list<array{string, string}>, idempotency_key: ?string, thread: ?string,
 * }
 * @phpstan-type Answered array{status: int, headers: list<array{string, string}>, body: ?string}
 */
final class MailVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'mail';

    /** The credential every provider but Amazon SES is given where a case names none. */
    private const string CREDENTIAL = 'test-key';

    /** Mailgun's domain where a case names none. */
    private const string DOMAIN = 'mg.example.org';

    /** Where Amazon SES is asked. */
    private const string SES = 'https://email.us-east-1.amazonaws.com';

    /** The case being answered, below `vectors/mail/` and without `.json`. */
    private string $case = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $case = substr($path, \strlen(Files::repository('vectors/' . self::COMPONENT) . '/'));
        $this->case = substr($case, 0, -\strlen('.json'));
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $parts = explode('/', $this->case);
        if ($parts[0] === 'vendors') {
            return self::vendors($parts[1] === 'message-id' ? "message-id/{$parts[2]}" : $parts[1], $input);
        }
        $made = match ($parts[0]) {
            'address' => self::address($input->text('text'), $input->any('utf8') === true),
            'host' => static fn(): bool => Address::isHostName($input->text('text')),
            'mailbox' => self::mailbox($input->text('text'), $input->any('utf8') === true),
            'message-id' => self::messageId($input->text('text')),
            'header' => self::header($input->text('name'), $input->maybe('text'), $input->has('mailboxes')
                ? $input->texts('mailboxes') : null),
            'body' => self::body($input->text('text')),
            'date' => self::date($input->text('time')),
            'message' => self::message(self::letter($input)),
            'attachment' => self::attachment(self::attached($input)),
            'stuffing' => self::stuffing($input->text('message')),
            'reply' => self::reply($input->texts('received')),
            'dialogue' => self::dialogue($input),
            default => throw new RuntimeException("no kind of case {$parts[0]}"),
        };
        try {
            return ['ok' => $made()];
        } catch (MailError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** @return callable(): array<string, mixed> */
    private static function address(string $text, bool $utf8): callable
    {
        return static function () use ($text, $utf8): array {
            $address = $utf8 ? Address::parseUtf8($text) : Address::parse($text);

            return ['local' => $address->local, 'domain' => $address->domain, 'ascii' => $address->ascii];
        };
    }

    /** @return callable(): array<string, mixed> */
    private static function mailbox(string $text, bool $utf8): callable
    {
        return static function () use ($text, $utf8): array {
            $mailbox = $utf8 ? Mailbox::parseUtf8($text) : Mailbox::parse($text);

            $address = (string) $mailbox->address;

            return ['name' => $mailbox->name, 'address' => $address, 'written' => $mailbox->written()];
        };
    }

    /** @return callable(): array<string, mixed> */
    private static function messageId(string $text): callable
    {
        return static fn(): array => ['id' => (string) MessageId::parse($text)];
    }

    /**
     * @param list<string>|null $mailboxes
     *
     * @return callable(): array<string, mixed>
     */
    private static function header(string $name, ?string $text, ?array $mailboxes): callable
    {
        return static fn(): array => ['field' => match (true) {
            $text !== null && $mailboxes === null => Mail::unstructuredField($name, $text),
            $text === null && $mailboxes !== null => Mail::addressField($name, self::mailboxes($mailboxes)),
            default => throw new RuntimeException('a header case has `text` or `mailboxes`'),
        }];
    }

    /** @return callable(): array<string, mixed> */
    private static function body(string $text): callable
    {
        return static fn(): array => ['encoded' => Mail::quotedPrintable($text)];
    }

    /** @return callable(): array<string, mixed> */
    private static function date(string $time): callable
    {
        return static fn(): array => ['date' => Mail::date(new DateTimeImmutable($time))];
    }

    /**
     * @param Letter $letter
     *
     * @return callable(): array<string, mixed>
     */
    private static function message(array $letter): callable
    {
        return static function () use ($letter): array {
            $written = self::made($letter)->written($letter['most'] ?? PHP_INT_MAX);

            return [
                'message' => $written->text(),
                'sender' => (string) $written->envelope->from,
                'recipients' => array_map(strval(...), $written->envelope->to),
            ];
        };
    }

    /**
     * @param Attached $attached
     *
     * @return callable(): array<string, mixed>
     */
    private static function attachment(array $attached): callable
    {
        return static function () use ($attached): array {
            $attachment = self::attachmentOf($attached);
            $url = $attachment->url();

            return $url === null ? ['part' => $attachment->part()] : ['part' => $attachment->part(), 'url' => $url];
        };
    }

    /** @return callable(): array<string, mixed> */
    private static function stuffing(string $message): callable
    {
        return static fn(): array => ['data' => Mail::stuffed($message)];
    }

    /**
     * @param list<string> $received
     *
     * @return callable(): array<string, mixed>
     */
    private static function reply(array $received): callable
    {
        return static function () use ($received): array {
            $replies = new Replies();
            $read = [];
            foreach ($received as $piece) {
                $replies->take($piece);
                while (($reply = $replies->reply()) !== null) {
                    $read[] = ['code' => $reply->code, 'enhanced' => $reply->enhanced, 'lines' => $reply->lines()];
                }
            }

            return ['replies' => $read, 'pending' => $replies->pending()];
        };
    }

    /** @return callable(): array<string, mixed> */
    private static function dialogue(Input $input): callable
    {
        [$hello, $opening, $server] = [$input->text('hello'), $input->text('opening'), $input->texts('server')];
        $credentials = null;
        if ($input->has('auth')) {
            $auth = $input->object('auth');
            $credentials = [$auth->text('mechanism'), $auth->text('username'), $auth->text('password')];
        }
        $cleartext = $input->any('cleartext') === true;
        $envelope = null;
        if ($input->has('envelope')) {
            $enveloped = $input->object('envelope');
            $envelope = [$enveloped->text('from'), $enveloped->texts('to')];
        }
        $message = $input->maybe('message');

        $errand = [$envelope, $message];

        return static function () use ($hello, $opening, $server, $credentials, $cleartext, $errand): array {
            [$envelope, $message] = $errand;
            $opened = Opening::from($opening);
            $dialogue = match (true) {
                $envelope !== null && $message !== null => Dialogue::sending(
                    $hello,
                    $opened,
                    new Envelope(Address::parseUtf8($envelope[0]), array_map(Address::parseUtf8(...), $envelope[1])),
                    $message,
                ),
                $envelope === null && $message === null => Dialogue::probing($hello, $opened),
                default => throw new RuntimeException('a dialogue case has `envelope` and `message`, or neither'),
            };
            if ($credentials !== null) {
                $dialogue = $dialogue->signingIn(self::auth(...$credentials));
            }
            if ($cleartext) {
                $dialogue = $dialogue->cleartextAllowed();
            }

            return self::driven($dialogue, $server);
        };
    }

    /** How a session signs in as `username` with `password`, by `mechanism`. */
    private static function auth(string $mechanism, string $username, string $password): Auth
    {
        $password = Secret::named('PASSWORD', $password);

        return match ($mechanism) {
            'plain' => Auth::plain($username, $password),
            'login' => Auth::login($username, $password),
            'xoauth2' => Auth::xoauth2($username, $password),
            default => throw new RuntimeException("no mechanism {$mechanism}"),
        };
    }

    /**
     * `dialogue` driven by a server that sends each of `server` after the client spoke.
     *
     * @param list<string> $server
     *
     * @return array<string, mixed>
     */
    private static function driven(Dialogue $dialogue, array $server): array
    {
        $said = [];
        foreach ($server as $piece) {
            try {
                $step = $dialogue->receive($piece);
            } catch (MailError $refused) {
                return self::ended($said, 'closed', null, $refused);
            }
            while (true) {
                if ($step->next === Next::StartTls) {
                    $said[] = '[tls]';
                    $step = $dialogue->secured();
                    continue;
                }
                if ($step->next === Next::Quit) {
                    return self::ended($said, 'quit', $step->reply?->code, $step->error);
                }
                if ($step->next === Next::Send) {
                    $said[] = ($step->line() ?? throw new RuntimeException('a step that sends holds its line'))
                        ->expose();
                }
                break;
            }
        }

        throw new RuntimeException('the server closed the connection before the session ended');
    }

    /**
     * A dialogue that ended `how`, with the code of its last reply, or `error`.
     *
     * @param list<string> $said
     *
     * @return array<string, mixed>
     */
    private static function ended(array $said, string $how, ?int $last, ?MailError $error): array
    {
        return [
            'said' => $said,
            'ended' => $how,
            'last' => $error === null ? $last : null,
            'error' => $error?->kind(),
            'stage' => $error?->stage?->value,
            'code' => $error?->code,
            'enhanced' => $error?->enhanced,
            'recipient' => $error?->recipient,
        ];
    }

    /**
     * A `vendors/` case of `kind`: a request, an answer read, a message's id asked and read, or a turn.
     *
     * @return array<string, mixed>
     */
    private static function vendors(string $kind, Input $input): array
    {
        $made = match ($kind) {
            'request' => self::request(
                self::letter($input->object('message')),
                self::beside($input),
                self::setting($input),
            ),
            'answer' => self::read($input->text('provider'), self::answered($input)),
            'message-id/request' => self::idRequest($input->text('id'), self::setting($input)),
            'message-id/answer' => self::idRead(self::setting($input), self::answered($input)),
            'turn' => self::turn($input),
            default => throw new RuntimeException("no kind of case vendors/{$kind}"),
        };
        try {
            return $made();
        } catch (Vendors\VendorError $refused) {
            return self::refused($refused);
        } catch (MailError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /**
     * The request sending a message, or why it is none: a message whose parts are refused is
     * refused by its own kind, before the API is made, as the crate's runner refuses it.
     *
     * @param Letter $letter
     * @param Beside $beside
     * @param Setting $setting
     *
     * @return callable(): array<string, mixed>
     */
    private static function request(array $letter, array $beside, array $setting): callable
    {
        return static function () use ($letter, $beside, $setting): array {
            $message = self::made($letter);
            $extras = self::extras($beside);

            return self::written(self::configured($setting)->request($message, $extras));
        };
    }

    /**
     * @param Answered $answered
     *
     * @return callable(): array<string, mixed>
     */
    private static function read(string $provider, array $answered): callable
    {
        return static function () use ($provider, $answered): array {
            $sent = self::api($provider, null, null, null)->read(self::response($answered));
            $read = ['id' => $sent->id];
            if ($sent->thread !== null) {
                $read['thread'] = $sent->thread;
            }

            return ['ok' => $read];
        };
    }

    /**
     * @param Setting $setting
     *
     * @return callable(): array<string, mixed>
     */
    private static function idRequest(string $id, array $setting): callable
    {
        return static fn(): array => self::written(self::configured($setting)->messageIdRequest($id));
    }

    /**
     * @param Setting $setting
     * @param Answered $answered
     *
     * @return callable(): array<string, mixed>
     */
    private static function idRead(array $setting, array $answered): callable
    {
        return static function () use ($setting, $answered): array {
            $id = self::configured($setting)->readMessageId(self::response($answered));

            return ['ok' => ['message_id' => $id === null ? null : (string) $id]];
        };
    }

    /** @return callable(): array<string, mixed> */
    private static function turn(Input $input): callable
    {
        [$letter, $beside] = [self::letter($input->object('message')), self::beside($input)];
        $settings = array_map(self::setting(...), $input->objects('apis'));
        $answers = array_map(
            static fn(Input $came): array|string => $came->has('unanswered')
                ? $came->text('unanswered') : self::answered($came),
            $input->objects('answers'),
        );
        $once = $input->any('at_most_once') === true;

        return static function () use ($letter, $beside, $settings, $answers, $once): array {
            $apis = array_map(self::configured(...), $settings);
            $turn = new Vendors\InTurn($apis, self::made($letter), self::extras($beside));
            $next = ($once ? $turn->atMostOnce() : $turn)->first();
            $asked = [];
            // A loop on `instanceof Waiting` leaves the analysis unsure of the type after it: the break
            // on an outcome is where it knows the turn is over.
            while (true) {
                if ($next instanceof Vendors\Outcome) {
                    break;
                }
                $url = $next->request()->url();
                $asked[] = $url->expose();
                $came = array_shift($answers) ?? throw new RuntimeException('an answer for each request');
                $next = \is_string($came)
                    ? $next->unanswered(HttpError::of(UnansweredKind::from($came), $url, 'nothing answered'))
                    : $next->answered(self::response($came));
            }
            if ($answers !== []) {
                throw new RuntimeException('every answer is used');
            }
            $refusals = array_map(static function (Vendors\VendorError $error): array {
                $refusal = [...self::refused($error), 'provider' => $error->provider->value];
                if ($error->unanswered !== null) {
                    $refusal['unanswered'] = $error->unanswered->unanswered->value;
                }

                return $refusal;
            }, $next->refusals);

            return ['ok' => [
                'asked' => $asked,
                'sent' => $next->sent === null
                    ? null
                    : ['provider' => $next->sent->provider->value, 'id' => $next->sent->id],
                'refusals' => $refusals,
                'perhaps_sent' => array_map(
                    static fn(Vendors\Provider $provider): string => $provider->value,
                    $next->perhapsSent,
                ),
            ]];
        };
    }

    /**
     * `error` as a vector writes a refusal: its kind, and the places it names.
     *
     * @return array<string, mixed>
     */
    private static function refused(Vendors\VendorError $error): array
    {
        $refused = ['error' => $error->kind()];
        if ($error->status !== null) {
            $refused['status'] = $error->status;
        }
        if ($error->code !== null) {
            $refused['code'] = $error->code;
        }
        if ($error->retryAfter !== null) {
            $refused['wait_ms'] = $error->retryAfter;
        }
        if ($error->count !== null) {
            $refused['count'] = $error->count;
            $refused['most'] = $error->most;
        }

        return $refused;
    }

    /**
     * `request` as a vector writes it, or the fault of a header of it no client sends.
     *
     * @return array<string, mixed>
     */
    private static function written(Request $request): array
    {
        $fault = $request->headers()->unsendable();
        if ($fault !== null) {
            return ['error' => $fault->kind(), 'at' => $fault->at];
        }
        $headers = [];
        $json = false;
        foreach ($request->headers()->pairs() as [$name, $value]) {
            $headers[] = "{$name}: {$value->expose()}";
            $json = $json || (strtolower($name) === 'content-type' && $value->expose() === 'application/json');
        }
        $body = $request->payload()->expose();

        return ['ok' => [
            'method' => $request->method->value,
            'url' => $request->url()->expose(),
            'headers' => $headers,
            'body' => $json ? json_decode($body, flags: JSON_THROW_ON_ERROR) : $body,
            'repeatable' => $request->repeatable,
        ]];
    }

    /**
     * Every member of a `message/` case's input, read.
     *
     * @return Letter
     */
    private static function letter(Input $input): array
    {
        return [
            'from' => $input->text('from'),
            'to' => $input->texts('to'),
            'cc' => $input->texts('cc'),
            'bcc' => $input->texts('bcc'),
            'reply_to' => $input->maybe('reply_to'),
            'subject' => $input->maybe('subject'),
            'text' => $input->maybe('text'),
            'html' => $input->maybe('html'),
            'id' => $input->text('id'),
            'date' => $input->text('date'),
            'in_reply_to' => $input->maybe('in_reply_to'),
            'references' => $input->texts('references'),
            'fields' => array_map(self::pair(...), $input->list('fields')),
            'bcc_written' => $input->any('bcc_written') === true,
            'attachments' => array_map(self::attached(...), $input->objects('attachments')),
            'most' => $input->has('most') ? $input->number('most') : null,
        ];
    }

    /**
     * The message `letter` describes, not yet written.
     *
     * @param Letter $letter
     */
    private static function made(array $letter): Message
    {
        $recipients = new Recipients(
            self::mailboxes($letter['to']),
            self::mailboxes($letter['cc']),
            self::mailboxes($letter['bcc']),
        );
        $message = new Message(
            Mailbox::parseUtf8($letter['from']),
            $recipients,
            MessageId::parse($letter['id']),
            new DateTimeImmutable($letter['date']),
        );
        if ($letter['reply_to'] !== null) {
            $message = $message->replyTo(Mailbox::parseUtf8($letter['reply_to']));
        }
        if ($letter['subject'] !== null) {
            $message = $message->subject($letter['subject']);
        }
        if ($letter['text'] !== null) {
            $message = $message->text($letter['text']);
        }
        if ($letter['html'] !== null) {
            $message = $message->html($letter['html']);
        }
        if ($letter['in_reply_to'] !== null) {
            $earlier = array_map(MessageId::parse(...), $letter['references']);
            $message = $message->inReplyTo(MessageId::parse($letter['in_reply_to']), $earlier);
        }
        foreach ($letter['fields'] as [$name, $value]) {
            $message = $message->field($name, $value);
        }
        if ($letter['bcc_written']) {
            $message = $message->bccWritten();
        }
        foreach ($letter['attachments'] as $attached) {
            $message = $message->attach(self::attachmentOf($attached));
        }

        return $message;
    }

    /**
     * Every member of an `attachment/` case's input, read, its bytes decoded.
     *
     * @return Attached
     */
    private static function attached(Input $input): array
    {
        $content = base64_decode($input->text('content_base64'), true);

        return [
            'filename' => $input->text('filename'),
            'type' => $input->text('type'),
            'content' => $content === false ? throw new RuntimeException('the content is base64') : $content,
            'content_id' => $input->maybe('content_id'),
        ];
    }

    /** @param Attached $attached */
    private static function attachmentOf(array $attached): Attachment
    {
        $attachment = new Attachment($attached['filename'], $attached['type'], $attached['content']);

        return $attached['content_id'] === null ? $attachment : $attachment->inline($attached['content_id']);
    }

    /**
     * @param list<string> $texts
     *
     * @return list<Mailbox>
     */
    private static function mailboxes(array $texts): array
    {
        return array_map(Mailbox::parseUtf8(...), $texts);
    }

    /**
     * Every setting of an API a case may name, read.
     *
     * @return Setting
     */
    private static function setting(Input $input): array
    {
        $tracking = $input->any('tracking');

        return [
            'provider' => $input->text('provider'),
            'credential' => $input->maybe('credential'),
            'base' => $input->maybe('base'),
            'domain' => $input->maybe('domain'),
            'user' => $input->maybe('user'),
            'agent' => $input->maybe('agent'),
            'most' => $input->has('most') ? $input->number('most') : null,
            'stream' => $input->maybe('stream'),
            'configuration_set' => $input->maybe('configuration_set'),
            'require_tls' => $input->any('require_tls') === true,
            'tracking' => \is_bool($tracking) ? $tracking : null,
        ];
    }

    /**
     * What a request carries beside the message, read.
     *
     * @return Beside
     */
    private static function beside(Input $input): array
    {
        return [
            'tags' => $input->texts('tags'),
            'metadata' => array_map(self::pair(...), $input->list('metadata')),
            'idempotency_key' => $input->maybe('idempotency_key'),
            'thread' => $input->maybe('thread'),
        ];
    }

    /**
     * A provider's answer, read.
     *
     * @return Answered
     */
    private static function answered(Input $input): array
    {
        return [
            'status' => $input->number('status'),
            'headers' => array_map(self::pair(...), $input->list('headers')),
            'body' => $input->maybe('body'),
        ];
    }

    /** @return array{string, string} */
    private static function pair(mixed $pair): array
    {
        return \is_array($pair) && \count($pair) === 2 && \is_string($pair[0] ?? null) && \is_string($pair[1] ?? null)
            ? [$pair[0], $pair[1]]
            : throw new RuntimeException('a pair is two texts');
    }

    /** @param Beside $beside */
    private static function extras(array $beside): Vendors\Extras
    {
        $extras = new Vendors\Extras();
        foreach ($beside['tags'] as $tag) {
            $extras = $extras->tag($tag);
        }
        foreach ($beside['metadata'] as [$key, $value]) {
            $extras = $extras->metadata($key, $value);
        }
        if ($beside['idempotency_key'] !== null) {
            $extras = $extras->idempotent(IdempotencyKey::of($beside['idempotency_key']));
        }

        return $beside['thread'] === null ? $extras : $extras->thread($beside['thread']);
    }

    /** The API of `provider` as made with its credential, domain and user. */
    private static function api(string $provider, ?string $credential, ?string $domain, ?string $user): Vendors\Api
    {
        $key = Secret::named('CREDENTIAL', $credential ?? self::CREDENTIAL);

        return match ($provider) {
            'postmark' => Vendors\Api::postmark($key),
            'resend' => Vendors\Api::resend($key),
            'mailgun' => Vendors\Api::mailgun($domain ?? self::DOMAIN, $key),
            'graph' => $user === null ? Vendors\Api::graphMe($key) : Vendors\Api::graph($user, $key),
            'gmail' => $user === null ? Vendors\Api::gmailMe($key) : Vendors\Api::gmail($user, $key),
            'ses' => Vendors\Api::ses(self::SES),
            default => throw new RuntimeException("no provider {$provider}"),
        };
    }

    /**
     * The API `setting` names, with every option it sets.
     *
     * @param Setting $setting
     */
    private static function configured(array $setting): Vendors\Api
    {
        $api = self::api($setting['provider'], $setting['credential'], $setting['domain'], $setting['user']);
        if ($setting['base'] !== null) {
            $api = $api->at($setting['base']);
        }
        if ($setting['agent'] !== null) {
            $api = $api->identified($setting['agent']);
        }
        if ($setting['most'] !== null) {
            $api = $api->most($setting['most']);
        }
        if ($setting['stream'] !== null) {
            $api = $api->stream($setting['stream']);
        }
        if ($setting['configuration_set'] !== null) {
            $api = $api->configurationSet($setting['configuration_set']);
        }
        if ($setting['require_tls']) {
            $api = $api->requiringTls();
        }

        return $setting['tracking'] === null ? $api : $api->tracking($setting['tracking']);
    }

    /** @param Answered $answered */
    private static function response(array $answered): Response
    {
        $headers = Headers::received($answered['headers']);

        return new Response($answered['status'], $headers, $answered['body'], Request::MOST);
    }
}
