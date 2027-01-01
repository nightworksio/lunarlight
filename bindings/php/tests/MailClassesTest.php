<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\IdempotencyKey;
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
use Lunarlight\Mail\Mechanism;
use Lunarlight\Mail\Message;
use Lunarlight\Mail\MessageId;
use Lunarlight\Mail\Next;
use Lunarlight\Mail\Opening;
use Lunarlight\Mail\Reason;
use Lunarlight\Mail\Recipients;
use Lunarlight\Mail\Replies;
use Lunarlight\Mail\Stage;
use Lunarlight\Mail\Vendors;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use RuntimeException;
use TypeError;
use ValueError;

/**
 * The extension's mail classes beyond what the vectors ask: the constants, each part a value tells,
 * a dialogue's steps one by one, a provider's API and a turn as each step of them stands, what a
 * refusal says of why, and what is no argument at all.
 */
final class MailClassesTest extends TestCase
{
    /** A server's greeting and its answer to `EHLO`, offering every mechanism. */
    private const array GREETED = [
        "220 smtp.example.org ESMTP\r\n",
        "250-smtp.example.org\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 8BITMIME\r\n",
    ];

    /** Postmark's answer taking a message. */
    private const string TAKEN = '{"To": "ops@example.org", "SubmittedAt": "2026-12-09T10:00:01Z",'
        . ' "MessageID": "0a129aee-e1cd-480d-b08d-4f48548ff48d", "ErrorCode": 0, "Message": "OK"}';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('mail');
        $held = [
            Address::class => ['MOST_LOCAL', 'MOST_LABEL', 'MOST_DOMAIN', 'MOST_ADDRESS'],
            Mailbox::class => ['MOST_NAME'],
            MessageId::class => ['MOST_MESSAGE_ID'],
            Mail::class => [
                'MOST_HEADER_LINE', 'MOST_ENCODED_LINE', 'MOST_ENCODED_WORD', 'MOST_FIELD_NAME', 'MOST_QUOTED_LINE',
                'MOST_LINE',
            ],
            Recipients::class => ['MOST_RECIPIENTS'],
            Attachment::class => [
                'MOST_FILENAME', 'MOST_MEDIA_TYPE', 'MOST_ATTACHMENTS', 'MOST_BASE64_LINE', 'MIXED_BOUNDARY',
                'RELATED_BOUNDARY',
            ],
            Message::class => ['BOUNDARY'],
            Replies::class => ['MOST_REPLY', 'MOST_REPLY_LINE', 'MOST_REPLY_LINES'],
            Dialogue::class => ['QUIT'],
        ];
        foreach ($held as $class => $names) {
            // Read as the extension registers them, where an analysis would read the stub's.
            $constants = new ReflectionClass($class)->getConstants();
            $named = array_flip($names);
            self::assertSame(self::keyed($crate, $named), self::keyed($constants, $named), $class);
            self::assertCount(\count($names), $constants, $class);
        }
        $vendors = $crate['VENDORS'];
        self::assertIsArray($vendors);
        $api = new ReflectionClass(Vendors\Api::class)->getConstants();
        // What AWS's own errors are read by is its crate's, which the extension asks and does not name.
        $own = static fn(string $name): bool => $name !== 'KINDS' && !str_starts_with($name, 'AWS_');
        $named = array_filter(array_keys($vendors), $own);
        self::assertSame(self::keyed($vendors, array_flip($named)), self::keyed($api, array_flip($named)));
        $bases = [
            'POSTMARK_API' => 'https://api.postmarkapp.com', 'RESEND_API' => 'https://api.resend.com',
            'MAILGUN_API' => 'https://api.mailgun.net', 'MAILGUN_EU_API' => 'https://api.eu.mailgun.net',
            'MAILGUN_AU_API' => 'https://api.au.mailgun.net', 'GRAPH_API' => 'https://graph.microsoft.com',
            'GMAIL_API' => 'https://gmail.googleapis.com', 'SES_ENDPOINT' => 'email', 'SES_SERVICE' => 'ses',
        ];
        self::assertSame(
            array_values($bases),
            array_map(static fn(string $name): mixed => $api[$name] ?? null, array_keys($bases)),
        );
        self::assertCount(\count($named) + 9, $api);
    }

    public function testEveryCaseIsNamedAsTheCrateNamesIt(): void
    {
        $crate = Tables::of('mail');
        self::assertIsArray($crate['KINDS']);
        self::assertIsArray($crate['VENDORS']);
        self::assertIsArray($crate['VENDORS']['KINDS']);
        // Only Rust's driver over a connection fails as `unanswered`, so the tables have no sentence for it.
        $reasons = array_column(Reason::cases(), 'value');
        self::assertSame([...array_keys($crate['KINDS']), 'unanswered'], self::sorted($reasons, 'unanswered'));
        $vendorReasons = array_column(Vendors\Reason::cases(), 'value');
        self::assertSame(array_keys($crate['VENDORS']['KINDS']), self::sorted($vendorReasons));
        self::assertSame($crate['NEXTS'], array_column(Next::cases(), 'value'));
        self::assertSame(
            ['greeting', 'hello', 'starttls', 'auth', 'mail', 'recipient', 'data', 'message'],
            array_column(Stage::cases(), 'value'),
        );
        self::assertSame(['tls', 'starttls', 'plain'], array_column(Opening::cases(), 'value'));
        self::assertSame(['PLAIN', 'LOGIN', 'XOAUTH2'], array_column(Mechanism::cases(), 'value'));
        self::assertSame(
            ['postmark', 'resend', 'mailgun', 'graph', 'gmail', 'ses'],
            array_column(Vendors\Provider::cases(), 'value'),
        );
    }

    public function testAnAddressAMailboxAndAnIdTellTheirParts(): void
    {
        $address = Address::parse('Ops@Example.org');
        self::assertSame(['Ops', 'Example.org', true], [$address->local, $address->domain, $address->ascii]);
        self::assertSame('Ops@Example.org', (string) $address);
        self::assertTrue($address->same(Address::parse('Ops@example.ORG')));
        self::assertFalse($address->same(Address::parse('ops@example.org')));
        self::assertFalse(Address::parseUtf8('jörg@example.org')->ascii);
        self::assertTrue(Address::isHostName('mail.example.org'));
        self::assertFalse(Address::isHostName('example.123'));
        $mailbox = new Mailbox('Release Team', $address);
        self::assertSame(['Release Team', 'Ops@Example.org'], [$mailbox->name, (string) $mailbox->address]);
        self::assertSame('Release Team <Ops@Example.org>', $mailbox->written());
        self::assertNull(new Mailbox('  ', $address)->name);
        self::assertSame('Ops@Example.org', new Mailbox(null, $address)->written());
        self::assertSame('Ops <ops@example.org>', Mailbox::parse('"Ops" <ops@example.org>')->written());
        $id = new MessageId('1a2b3c', 'example.org');
        self::assertSame(['1a2b3c@example.org', '<1a2b3c@example.org>'], [$id->id, (string) $id]);
        self::assertSame('<1a2b3c@example.org>', (string) MessageId::parse('1a2b3c@example.org'));
    }

    public function testAMessageIsWrittenWithEverythingItWasGiven(): void
    {
        $team = Mailbox::parse('team@example.org');
        $recipients = new Recipients(
            [Mailbox::parse('ops@example.org')],
            [$team],
            [Mailbox::parse('audit@example.org')],
        );
        self::assertSame(
            [['ops@example.org'], ['team@example.org'], ['audit@example.org']],
            [self::written($recipients->to), self::written($recipients->cc), self::written($recipients->bcc)],
        );
        self::assertSame(['to[0]', 'cc[0]', 'bcc[0]', null], array_map($recipients->position(...), [0, 1, 2, 3]));
        $message = new Message(
            Mailbox::parse('Releases <releases@example.org>'),
            $recipients,
            new MessageId('1a2b3c', 'example.org'),
            new DateTimeImmutable('2026-12-09T10:00:00Z'),
        )
            ->replyTo($team)
            ->subject("Version 2.0\r\n is out")
            ->text('Read all about it.')
            ->html('<p>Read all about it.</p>')
            ->inReplyTo(new MessageId('parent', 'example.org'), [new MessageId('root', 'example.org')])
            ->field('Auto-Submitted', 'auto-generated')
            ->attach(new Attachment('notes.txt', 'Text/Plain', 'notes'));
        $written = $message->written(Recipients::MOST_RECIPIENTS * 1000);
        $text = $written->text();
        foreach (
            [
                "From: \"Releases\" <releases@example.org>\r\n", "To: <ops@example.org>\r\n",
                "Cc: <team@example.org>\r\n", "Reply-To: <team@example.org>\r\n", "Subject: Version 2.0 is out\r\n",
                "In-Reply-To: <parent@example.org>\r\n", "References: <root@example.org> <parent@example.org>\r\n",
                "Auto-Submitted: auto-generated\r\n", "Date: Wed, 09 Dec 2026 10:00:00 +0000\r\n",
                Message::BOUNDARY, Attachment::MIXED_BOUNDARY, 'Content-Type: text/plain; name="notes.txt"',
            ] as $part
        ) {
            self::assertStringContainsString($part, $text);
        }
        self::assertStringNotContainsString('Bcc:', $text);
        $blind = $message->bccWritten()->written(PHP_INT_MAX)->text();
        self::assertStringContainsString("Bcc: <audit@example.org>\r\n", $blind);
        self::assertSame('releases@example.org', (string) $written->envelope->from);
        self::assertSame(
            ['ops@example.org', 'team@example.org', 'audit@example.org'],
            self::written($written->envelope->to),
        );
        self::assertFalse($written->envelope->needsUtf8());
        $beyond = new Envelope(Address::parse('a@example.org'), [Address::parseUtf8('jörg@example.org')]);
        self::assertTrue($beyond->needsUtf8());
    }

    public function testAnAttachmentTellsItsPartsAndAnInlinePartItsUrl(): void
    {
        $attachment = new Attachment('logo.png', 'Image/PNG', "\x89PNG");
        self::assertSame(
            ['logo.png', 'image/png', null],
            [$attachment->filename, $attachment->mediaType, $attachment->contentId],
        );
        self::assertSame("\x89PNG", $attachment->content());
        self::assertNull($attachment->url());
        self::assertStringEndsWith("\r\n\r\niVBORw==\r\n", $attachment->part());
        $inline = $attachment->inline('<logo@example.org>');
        self::assertSame(['logo@example.org', 'cid:logo@example.org'], [$inline->contentId, $inline->url()]);
        self::assertNull($attachment->contentId);
    }

    public function testEachPartOfAMessageIsWrittenAlone(): void
    {
        self::assertSame("Subject: hi\r\n", Mail::unstructuredField('Subject', 'hi'));
        self::assertSame(
            "To: \"Ops\" <ops@example.org>, <team@example.org>\r\n",
            Mail::addressField('To', [Mailbox::parse('Ops <ops@example.org>'), Mailbox::parse('team@example.org')]),
        );
        self::assertSame("caf=C3=A9\r\n", Mail::quotedPrintable('café'));
        $date = new DateTimeImmutable('1997-11-21T16:55:06+01:00');
        self::assertSame('Fri, 21 Nov 1997 15:55:06 +0000', Mail::date($date));
        self::assertSame('a b c', Mail::oneLine(" a\r\n\tb  c\x07 "));
        self::assertSame("..hidden\r\nbody\r\n.\r\n", Mail::stuffed(".hidden\r\nbody"));
    }

    public function testRepliesAreReadAsTheyComplete(): void
    {
        $replies = new Replies();
        $replies->take("250-first\r\n250 2.0.0 se");
        self::assertNull($replies->reply());
        self::assertTrue($replies->pending());
        $replies->take("cond\r\n451 later\r\n");
        $reply = $replies->reply();
        self::assertNotNull($reply);
        self::assertSame([250, null, false], [$reply->code, $reply->enhanced, $reply->transient]);
        self::assertSame(['first', '2.0.0 second'], $reply->lines());
        $later = $replies->reply();
        self::assertNotNull($later);
        self::assertSame([451, true], [$later->code, $later->transient]);
        self::assertSame('451', $later->named());
        self::assertFalse($replies->pending());
        self::assertNull($replies->reply());
    }

    public function testADialogueAsksForEachStepInTurn(): void
    {
        self::assertSame([465, 587, 25], array_map(Dialogue::port(...), Opening::cases()));
        $auth = Auth::plain('sender', Secret::of('secret'));
        self::assertSame([Mechanism::Plain, 'sender'], [$auth->mechanism, $auth->username]);
        self::assertSame(
            [Mechanism::Login, Mechanism::Xoauth2],
            [
                Auth::login('sender', Secret::of('secret'))->mechanism,
                Auth::xoauth2('sender', Secret::of('t'))->mechanism,
            ],
        );
        $dialogue = Dialogue::probing('client.example.org', Opening::Tls)->signingIn($auth);
        $hello = $dialogue->receive(self::GREETED[0]);
        self::assertSame([Next::Send, null, null], [$hello->next, $hello->reply, $hello->error]);
        self::assertSame("EHLO client.example.org\r\n", $hello->line()?->expose());
        $signing = $dialogue->receive(self::GREETED[1]);
        self::assertSame("AUTH PLAIN AHNlbmRlcgBzZWNyZXQ=\r\n", $signing->line()?->expose());
        $over = $dialogue->receive("235 2.7.0 accepted\r\n");
        self::assertSame(
            [Next::Quit, null, 235, '2.7.0'],
            [$over->next, $over->line(), $over->reply?->code, $over->reply?->enhanced],
        );
        self::assertSame("QUIT\r\n", new ReflectionClass(Dialogue::class)->getConstant('QUIT'));
    }

    public function testADialogueBeginsTlsWhereItIsAskedAndSaysWhyItEnded(): void
    {
        $envelope = new Envelope(Address::parse('releases@example.org'), [Address::parse('team@example.org')]);
        $dialogue = Dialogue::sending('mail.example.com', Opening::StartTls, $envelope, "Subject: hi\r\n\r\nbody\r\n");
        $dialogue->receive("220 mail.example.com\r\n");
        $offered = $dialogue->receive("250-mail.example.com\r\n250 STARTTLS\r\n");
        self::assertSame("STARTTLS\r\n", $offered->line()?->expose());
        self::assertSame(Next::StartTls, $dialogue->receive("220 go ahead\r\n")->next);
        self::assertSame("EHLO mail.example.com\r\n", $dialogue->secured()->line()?->expose());
        $from = $dialogue->receive("250 mail.example.com\r\n");
        self::assertSame("MAIL FROM:<releases@example.org>\r\n", $from->line()?->expose());
        self::assertSame("RCPT TO:<team@example.org>\r\n", $dialogue->receive("250 2.0.0 ok\r\n")->line()?->expose());
        $refused = $dialogue->receive("451 4.7.1 later\r\n");
        self::assertSame([Next::Quit, null], [$refused->next, $refused->reply]);
        $error = $refused->error;
        self::assertInstanceOf(MailError::class, $error);
        self::assertSame(
            [Reason::Transient, Stage::Recipient, 451, '4.7.1', 0, true],
            [$error->reason, $error->stage, $error->code, $error->enhanced, $error->recipient, $error->transient],
        );
        $unasked = Printing::thrown(static fn(): mixed => $dialogue->secured());
        self::assertInstanceOf(MailError::class, $unasked);
        self::assertSame([Reason::Unasked, false], [$unasked->reason, $unasked->transient]);
    }

    public function testAProviderIsMadeAndSetAsItIsTold(): void
    {
        $api = Vendors\Api::postmark(Secret::of('server-token'));
        self::assertSame([Vendors\Provider::Postmark, Vendors\Api::POSTMARK_API], [$api->provider, $api->base]);
        self::assertSame('http://127.0.0.1:8025', $api->at('http://127.0.0.1:8025')->base);
        self::assertSame(Vendors\Api::POSTMARK_API, $api->base);
        self::assertSame(
            [Vendors\Provider::Graph, Vendors\Provider::Gmail, Vendors\Provider::Ses, Vendors\Provider::Mailgun],
            [
                Vendors\Api::graph('user@example.org', Secret::of('t'))->provider,
                Vendors\Api::gmailMe(Secret::of('t'))->provider,
                Vendors\Api::ses('https://email.eu-west-1.amazonaws.com')->provider,
                Vendors\Api::mailgun('mg.example.org', Secret::of('k'))->provider,
            ],
        );
        $request = $api->identified('app/1.0')->stream('broadcast')->tracking(false)
            ->request(self::message(), new Vendors\Extras()->tag('release')->metadata('build', '7'));
        self::assertSame('https://api.postmarkapp.com/email', $request->url()->expose());
        self::assertSame(['app/1.0', 'server-token'], [
            $request->headers()->get('User-Agent')?->expose(),
            $request->headers()->get('X-Postmark-Server-Token')?->expose(),
        ]);
        $body = json_decode($request->payload()->expose(), true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($body);
        self::assertSame(['broadcast', 'release', ['build' => '7'], false], [
            $body['MessageStream'] ?? null, $body['Tag'] ?? null, $body['Metadata'] ?? null,
            $body['TrackOpens'] ?? null,
        ]);
        // A key sent twice is sent once, so the request may be sent again.
        $keyed = Vendors\Api::resend(Secret::of('re_key'))->identified('app/1.0')
            ->request(self::message(), new Vendors\Extras()->idempotent(IdempotencyKey::of('release-2.0')));
        self::assertSame(
            ['release-2.0', true, false],
            [$keyed->headers()->get('Idempotency-Key')?->expose(), $keyed->repeatable, $request->repeatable],
        );
    }

    public function testAProvidersAnswerIsRead(): void
    {
        $postmark = Vendors\Api::postmark(Secret::of('server-token'));
        $json = Headers::received([['Content-Type', 'application/json']]);
        $sent = $postmark->read(new Response(200, $json, self::TAKEN));
        self::assertSame(
            [Vendors\Provider::Postmark, '0a129aee-e1cd-480d-b08d-4f48548ff48d', null],
            [$sent->provider, $sent->id, $sent->thread],
        );
        $limited = Printing::thrown(static fn(): mixed => $postmark->read(new Response(
            429,
            Headers::received([['Content-Type', 'application/json'], ['Retry-After', '20']]),
            '{"ErrorCode": 429, "Message": "Rate limit exceeded."}',
        )));
        self::assertInstanceOf(Vendors\VendorError::class, $limited);
        self::assertSame(
            [Vendors\Reason::RateLimited, 429, '429', 20000, true, true, false, false, null],
            [
                $limited->reason, $limited->status, $limited->code, $limited->retryAfter, $limited->transient,
                $limited->elsewhere, $limited->readBack, $limited->perhapsTaken, $limited->unanswered,
            ],
        );
        self::assertStringContainsString('Rate limit exceeded.', (string) $limited->answered());
        // A recipient the provider refuses is refused by every other, and asked for again is refused again.
        $rejected = Printing::thrown(static fn(): mixed => $postmark->read(new Response(
            422,
            $json,
            '{"ErrorCode": 406, "Message": "Inactive recipient"}',
        )));
        self::assertInstanceOf(Vendors\VendorError::class, $rejected);
        self::assertSame(
            [Vendors\Reason::RejectedRecipient, false, false, false],
            [$rejected->reason, $rejected->transient, $rejected->elsewhere, $rejected->readBack],
        );
        $resend = Vendors\Api::resend(Secret::of('re_key'));
        self::assertSame('https://api.resend.com/emails/4ef9', $resend->messageIdRequest('4ef9')->url()->expose());
        $id = $resend->readMessageId(new Response(
            200,
            Headers::received([['Content-Type', 'application/json']]),
            '{"object": "email", "id": "4ef9", "message_id": "<111@email.example.com>"}',
        ));
        self::assertSame('<111@email.example.com>', (string) $id);
        // A message's id that is not found is about the message sent before, which went out all the same.
        $unread = Printing::thrown(static fn(): mixed => $resend->readMessageId(new Response(
            404,
            Headers::received([['Content-Type', 'application/json']]),
            '{"name": "not_found", "message": "Email not found"}',
        )));
        self::assertInstanceOf(Vendors\VendorError::class, $unread);
        self::assertSame([true, false], [$unread->readBack, $unread->transient]);
    }

    public function testATurnAsksEachProviderUntilOneTakesTheMessage(): void
    {
        $none = new Vendors\InTurn([], self::message())->first();
        self::assertInstanceOf(Vendors\Outcome::class, $none);
        self::assertSame([null, [], []], [$none->sent, $none->refusals, $none->perhapsSent]);
        $apis = [Vendors\Api::postmark(Secret::of('server-token')), Vendors\Api::resend(Secret::of('re_key'))];
        $waiting = new Vendors\InTurn($apis, self::message(), new Vendors\Extras())->first();
        self::assertInstanceOf(Vendors\Waiting::class, $waiting);
        self::assertSame([Vendors\Provider::Postmark, []], [$waiting->api->provider, $waiting->refusals]);
        $url = $waiting->request()->url();
        $next = $waiting->unanswered(HttpError::of(UnansweredKind::TimedOut, $url, 'nothing answered'));
        self::assertInstanceOf(Vendors\Waiting::class, $next);
        self::assertSame(Vendors\Provider::Resend, $next->api->provider);
        [$refusal] = $next->refusals;
        self::assertInstanceOf(Vendors\VendorError::class, $refusal);
        self::assertSame(
            [Vendors\Reason::Unanswered, Vendors\Provider::Postmark, UnansweredKind::TimedOut, true],
            [$refusal->reason, $refusal->provider, $refusal->unanswered?->unanswered, $refusal->perhapsTaken],
        );
        // A step answered twice is the same step: each starts from what came before it.
        $taken = new Response(200, Headers::received([['Content-Type', 'application/json']]), self::TAKEN);
        foreach ([$waiting->answered($taken), $waiting->answered($taken)] as $done) {
            self::assertInstanceOf(Vendors\Outcome::class, $done);
            self::assertSame(
                [Vendors\Provider::Postmark, [], []],
                [$done->sent?->provider, $done->refusals, $done->perhapsSent],
            );
        }
        $once = new Vendors\InTurn($apis, self::message())->atMostOnce()->first();
        self::assertInstanceOf(Vendors\Waiting::class, $once);
        $ended = $once->unanswered(HttpError::of(UnansweredKind::TimedOut, $url, 'nothing answered'));
        self::assertInstanceOf(Vendors\Outcome::class, $ended);
        self::assertSame([null, [Vendors\Provider::Postmark]], [$ended->sent, $ended->perhapsSent]);
    }

    /** @return array<string, array{Closure(): mixed, Reason, string}> */
    public static function refused(): array
    {
        return [
            'an empty address' => [static fn(): mixed => Address::parse(''), Reason::Empty, 'empty'],
            'an address with no at' => [
                static fn(): mixed => Address::parse('ops'),
                Reason::Unaddressed,
                'unaddressed',
            ],
            'a local part beyond ASCII' => [
                static fn(): mixed => Address::parse('jörg@example.org'),
                Reason::BadLocal,
                'bad_local',
            ],
            'a name that closes a quote' => [
                static fn(): mixed => new Mailbox("a\nb", Address::parse('ops@example.org')),
                Reason::BadName,
                'bad_name',
            ],
            'an id with no domain' => [
                static fn(): mixed => MessageId::parse('1a2b3c'),
                Reason::BadMessageId,
                'bad_message_id',
            ],
            'no recipient' => [static fn(): mixed => new Recipients([]), Reason::NoRecipient, 'no_recipient'],
            'a field the message writes' => [
                static fn(): mixed => self::message()->field('Subject', 'hi'),
                Reason::ReservedField,
                'reserved_field',
            ],
            'a composite media type' => [
                static fn(): mixed => new Attachment('a.eml', 'multipart/mixed', ''),
                Reason::BadMediaType,
                'bad_media_type',
            ],
            'a bare line feed' => [static fn(): mixed => Mail::stuffed("a\nb"), Reason::BareLineEnd, 'bare_line_end'],
            'a hello that is no host' => [
                static fn(): mixed => Dialogue::probing('no host', Opening::Tls),
                Reason::BadHello,
                'bad_hello',
            ],
            'a user name holding a NUL' => [
                static fn(): mixed => Auth::plain("a\0b", Secret::of('p')),
                Reason::BadCredentials,
                'bad_credentials',
            ],
            'a reply with no code' => [
                static fn(): mixed => Dialogue::probing('client.example.org', Opening::Tls)->receive("hello\r\n"),
                Reason::UnreadableReply,
                'unreadable_reply',
            ],
        ];
    }

    #[DataProvider('refused')]
    public function testWhatIsRefusedSaysWhy(Closure $call, Reason $reason, string $kind): void
    {
        $refused = Printing::thrown($call);
        self::assertInstanceOf(MailError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame([$reason, $reason, $kind], [$refused->reason, $refused->reason(), $refused->kind()]);
        $kinds = Tables::of('mail')['KINDS'];
        self::assertIsArray($kinds);
        $said = $kinds[$kind] ?? null;
        self::assertIsString($said);
        self::assertStringContainsString($said, $refused->getMessage());
        self::assertContains('mail.kind.' . $kind, Said::ids($refused->said()));
        $code = Code::declare('ACME-1', 422, 'Not sent', 'Fix the message.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    public function testAMessageTooLargeSaysByHowMuch(): void
    {
        $refused = Printing::thrown(static fn(): mixed => self::message()->written(10));
        self::assertInstanceOf(MailError::class, $refused);
        self::assertSame([Reason::TooLarge, 10, null], [$refused->reason, $refused->most, $refused->stage]);
        self::assertGreaterThan(10, $refused->bytes);
    }

    /** @return array<string, array{Closure(): mixed, Vendors\Reason, string}> */
    public static function vendorRefused(): array
    {
        return [
            'a base in the clear' => [
                static fn(): mixed => Vendors\Api::ses('http://email.example.org'),
                Vendors\Reason::BadUrl,
                'bad_url',
            ],
            'a domain that is no host' => [
                static fn(): mixed => Vendors\Api::mailgun('no host', Secret::of('k')),
                Vendors\Reason::BadDomain,
                'bad_domain',
            ],
            'a user that is a dot' => [
                static fn(): mixed => Vendors\Api::gmail('.', Secret::of('t')),
                Vendors\Reason::BadUser,
                'bad_user',
            ],
            'a token holding a line break' => [
                static fn(): mixed => Vendors\Api::postmark(Secret::of("t\r\nX: 1")),
                Vendors\Reason::BadCredentials,
                'bad_credentials',
            ],
            'an id from another provider' => [
                static fn(): mixed => Vendors\Api::postmark(Secret::of('t'))->messageIdRequest('4ef9'),
                Vendors\Reason::Unsupported,
                'unsupported',
            ],
            'a message larger than its bound' => [
                static fn(): mixed => Vendors\Api::graphMe(Secret::of('t'))->most(10)->request(self::message()),
                Vendors\Reason::TooLarge,
                'too_large',
            ],
        ];
    }

    #[DataProvider('vendorRefused')]
    public function testWhatAProviderRefusesSaysWhy(Closure $call, Vendors\Reason $reason, string $kind): void
    {
        $refused = Printing::thrown($call);
        self::assertInstanceOf(Vendors\VendorError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame([$reason, $reason, $kind], [$refused->reason, $refused->reason(), $refused->kind()]);
        $vendors = Tables::of('mail')['VENDORS'];
        self::assertIsArray($vendors);
        self::assertIsArray($vendors['KINDS']);
        $said = $vendors['KINDS'][$kind] ?? null;
        self::assertIsString($said);
        self::assertStringContainsString($said, $refused->getMessage());
        // A message larger than its bound says its size and the most it may be around the rest.
        $outer = $kind === 'too_large' ? 'mail.more.sizes' : 'mail.vendors.of';
        self::assertSame($outer, $refused->said()['id'] ?? null);
        $code = Code::declare('ACME-2', 502, 'Not sent', 'Try another provider.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    /** @return array<string, array{Closure(): mixed, class-string, string}> */
    public static function wrong(): array
    {
        return [
            'a place below zero' => [
                static fn(): mixed => new Recipients([Mailbox::parse('ops@example.org')])->position(-1),
                ValueError::class,
                "a recipient's place is a count from 0, not -1",
            ],
            'a bound below zero' => [
                static fn(): mixed => self::message()->written(-1),
                ValueError::class,
                'the most bytes of a message is a count from 0, not -1',
            ],
            "a provider's bound below zero" => [
                static fn(): mixed => Vendors\Api::ses('https://email.eu-west-1.amazonaws.com')->most(-1),
                ValueError::class,
                'the most bytes of a message is a count from 0, not -1',
            ],
            'a recipient that is no mailbox' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Recipients(['ops@example.org']),
                TypeError::class,
                'a Mailbox was expected',
            ],
            'an envelope address that is no address' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Envelope(Address::parse('a@example.org'), ['b@example.org']),
                TypeError::class,
                'an Address was expected',
            ],
            'a reference that is no id' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => self::message()->inReplyTo(new MessageId('p', 'example.org'), ['root']),
                TypeError::class,
                'a MessageId was expected',
            ],
            'a provider that is no API' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Vendors\InTurn(['postmark'], self::message()),
                TypeError::class,
                'an Api was expected',
            ],
            'a date that is no date' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Mail::date('now'),
                TypeError::class,
                'a DateTimeInterface was expected',
            ],
            'a password that is not UTF-8' => [
                static fn(): mixed => Auth::login('sender', Secret::of("\xff")),
                ValueError::class,
                'a secret in a text is UTF-8',
            ],
        ];
    }

    #[DataProvider('wrong')]
    public function testWhatIsNoArgumentIsRefused(Closure $call, string $class, string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([$class, $said], [$refused::class, $refused->getMessage()]);
    }

    /** A message from releases to ops, its subject and its text set. */
    private static function message(): Message
    {
        return new Message(
            Mailbox::parse('Releases <releases@example.org>'),
            new Recipients([Mailbox::parse('ops@example.org')]),
            new MessageId('1a2b3c', 'example.org'),
            new DateTimeImmutable('2026-12-09T10:00:00Z'),
        )->subject('Version 2.0 is out')->text('Read all about it.');
    }

    /**
     * Each of `mailboxes` or `addresses` as it is written.
     *
     * @param list<Mailbox|Address> $listed
     *
     * @return list<string>
     */
    private static function written(array $listed): array
    {
        return array_map(
            static fn(Mailbox|Address $one): string => $one instanceof Mailbox ? $one->written() : (string) $one,
            $listed,
        );
    }

    /**
     * The members of `all` that `names` names, in the order of their names.
     *
     * @param array<array-key, mixed> $all
     * @param array<array-key, mixed> $names
     *
     * @return array<array-key, mixed>
     */
    private static function keyed(array $all, array $names): array
    {
        $kept = array_intersect_key($all, $names);
        ksort($kept, SORT_STRING);

        return $kept;
    }

    /**
     * `values` in the order of their bytes, `last` after every other.
     *
     * @param list<string> $values
     *
     * @return list<string>
     */
    private static function sorted(array $values, ?string $last = null): array
    {
        $others = array_values(array_filter($values, static fn(string $value): bool => $value !== $last));
        sort($others, SORT_STRING);

        return $last === null ? $others : [...$others, $last];
    }
}
