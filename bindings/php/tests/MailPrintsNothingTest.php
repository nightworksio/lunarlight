<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Error;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Mail;
use Lunarlight\Mail\Vendors;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Shown;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\Mail\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made, printed every way PHP prints an object and refused by
 * `serialize`. What no printing may show is a password or a token, a line that signs in, what a
 * message says, an attachment's bytes, a server's words and what a provider said. The credentials
 * here are made up, and spelled in two halves so that no scanner reads them as real ones.
 */
final class MailPrintsNothingTest extends TestCase
{
    /** A password, and a provider's token. */
    private const string PASSWORD = 'pw-' . 'n0t-a-real-one';

    /** What a message says: a sign-in link's code. */
    private const string SAID = 'code-' . 'n0t-a-real-one';

    /** An attachment's bytes. */
    private const string CONTENT = 'invoice-' . 'n0t-a-real-one';

    /** What a server or a provider said, which may repeat what the client sent. */
    private const string WORDS = 'words-' . 'n0t-a-real-one';

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [
        Mail\Written::class, Mail\Reply::class, Mail\Step::class, Vendors\Sent::class, Vendors\Waiting::class,
        Vendors\Outcome::class,
    ];

    /**
     * Every class of mail the extension registers, as each other component's `made()` lists its
     * own.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|Shown|string|null>>
     */
    public static function made(): array
    {
        $held = [self::PASSWORD, self::SAID, self::CONTENT, self::WORDS];

        return [
            Mail\MailError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Mail\Dialogue::probing('client.example.org', Mail\Opening::Tls)
                        ->receive('hello ' . self::WORDS . "\r\n"),
                ),
                ...$held,
            ],
            Mail\Address::class => [
                static fn(): object => Mail\Address::parse('ops@example.org'),
                new Shown('example.org'),
            ],
            Mail\Mailbox::class => [
                static fn(): object => Mail\Mailbox::parse('ops@example.org'),
                new Shown('example.org'),
            ],
            Mail\MessageId::class => [
                static fn(): object => new Mail\MessageId('1a2b3c', 'example.org'),
                new Shown('1a2b3c'),
            ],
            Mail\Mail::class => [null, ...$held],
            Mail\Recipients::class => [
                static fn(): object => new Mail\Recipients([Mail\Mailbox::parse('ops@example.org')]),
                ...$held,
            ],
            Mail\Envelope::class => [
                static fn(): object => new Mail\Envelope(
                    Mail\Address::parse('releases@example.org'),
                    [Mail\Address::parse('ops@example.org')],
                ),
                ...$held,
            ],
            Mail\Attachment::class => [static fn(): object => self::attachment(), ...$held],
            Mail\Message::class => [static fn(): object => self::message(), ...$held],
            Mail\Written::class => [static fn(): object => self::message()->written(PHP_INT_MAX), ...$held],
            Mail\Auth::class => [static fn(): object => self::auth(), ...$held],
            Mail\Reply::class => [static fn(): object => self::reply(), ...$held],
            Mail\Replies::class => [static fn(): object => self::replies(), ...$held],
            Mail\Step::class => [static fn(): object => self::signingIn(), ...$held],
            Mail\Dialogue::class => [static fn(): object => self::dialogue(), ...$held],
            Vendors\VendorError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => self::api()->read(self::refusal())),
                ...$held,
            ],
            Vendors\Api::class => [static fn(): object => self::api(), ...$held],
            Vendors\Extras::class => [static fn(): object => new Vendors\Extras()->tag('release'), ...$held],
            Vendors\Sent::class => [static fn(): object => self::api()->read(self::taken()), ...$held],
            Vendors\InTurn::class => [
                static fn(): object => new Vendors\InTurn([self::api()], self::message()),
                ...$held,
            ],
            Vendors\Waiting::class => [static fn(): object => self::waiting(), ...$held],
            Vendors\Outcome::class => [
                static fn(): object => self::waiting()->answered(self::refusal()),
                ...$held,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, Shown|string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** What leaves through a method is there, so what no printing shows was held all along. */
    public function testWhatIsHeldLeavesThroughItsMethods(): void
    {
        self::assertStringContainsString(self::SAID, self::message()->written(PHP_INT_MAX)->text());
        self::assertSame(self::CONTENT, self::attachment()->content());
        self::assertSame([self::WORDS], self::reply()->lines());
        $line = (string) self::signingIn()->line()?->expose();
        self::assertStringContainsString(base64_encode("\0sender\0" . self::PASSWORD), $line);
        $token = self::waiting()->request()->headers()->get('X-Postmark-Server-Token')?->expose();
        self::assertSame(self::PASSWORD, $token);
        $refused = Printing::thrown(static fn(): mixed => self::api()->read(self::refusal()));
        self::assertInstanceOf(Vendors\VendorError::class, $refused);
        self::assertStringContainsString(self::WORDS, (string) $refused->answered());
        self::assertStringNotContainsString(self::WORDS, $refused->getMessage());
    }

    /** A refusal of the dialogue never names the server's words, which may repeat the client's. */
    public function testARefusalNamesCodesAlone(): void
    {
        $dialogue = self::dialogue();
        $dialogue->receive("220 smtp.example.org ESMTP\r\n");
        $dialogue->receive("250-smtp.example.org\r\n250 AUTH PLAIN\r\n");
        $refused = $dialogue->receive('535 5.7.8 ' . self::WORDS . ' ' . self::PASSWORD . "\r\n");
        $error = $refused->error;
        self::assertInstanceOf(Mail\MailError::class, $error);
        foreach ([self::WORDS, self::PASSWORD] as $held) {
            self::assertStringNotContainsString($held, $error->getMessage());
        }
        self::assertSame([535, '5.7.8'], [$error->code, $error->enhanced]);
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $made = self::made()[$class][0];
            self::assertInstanceOf(Closure::class, $made);
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($made()));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }

    /** What holds a credential or what a message says, written into a text by mistake, fails there. */
    public function testWhatHoldsASecretHasNoString(): void
    {
        foreach (
            [
                Mail\Auth::class, Mail\Dialogue::class, Mail\Step::class, Mail\Message::class, Mail\Written::class,
                Mail\Attachment::class, Mail\Reply::class, Vendors\Api::class, Vendors\Waiting::class,
            ] as $class
        ) {
            self::assertFalse(new ReflectionClass($class)->hasMethod('__toString'), $class);
        }
    }

    /** A message whose subject and text say the code, carrying the attachment. */
    private static function message(): Mail\Message
    {
        return new Mail\Message(
            Mail\Mailbox::parse('releases@example.org'),
            new Mail\Recipients([Mail\Mailbox::parse('ops@example.org')]),
            new Mail\MessageId('1a2b3c', 'example.org'),
            new DateTimeImmutable('2026-12-09T10:00:00Z'),
        )
            ->subject('Your code is ' . self::SAID)
            ->text('Sign in with ' . self::SAID)
            ->html('<p>' . self::SAID . '</p>')
            ->field('X-Code', self::SAID)
            ->attach(self::attachment());
    }

    /** An invoice. */
    private static function attachment(): Mail\Attachment
    {
        return new Mail\Attachment('invoice.txt', 'text/plain', self::CONTENT);
    }

    /** Signing in with the password. */
    private static function auth(): Mail\Auth
    {
        return Mail\Auth::plain('sender', Secret::of(self::PASSWORD));
    }

    /** A dialogue that sends the message and signs in with the password. */
    private static function dialogue(): Mail\Dialogue
    {
        $written = self::message()->written(PHP_INT_MAX);

        $dialogue = Mail\Dialogue::sending(
            'client.example.org',
            Mail\Opening::Tls,
            $written->envelope,
            $written->text(),
        );

        return $dialogue->signingIn(self::auth());
    }

    /** The step that signs in, its line holding the password. */
    private static function signingIn(): Mail\Step
    {
        $dialogue = self::dialogue();
        $dialogue->receive("220 smtp.example.org ESMTP\r\n");

        return $dialogue->receive("250-smtp.example.org\r\n250 AUTH PLAIN\r\n");
    }

    /** Replies whose words are the server's, one read and one pending. */
    private static function replies(): Mail\Replies
    {
        $replies = new Mail\Replies();
        $replies->take('250 ' . self::WORDS . "\r\n550 " . self::WORDS);

        return $replies;
    }

    /** A reply of the server's words. */
    private static function reply(): Mail\Reply
    {
        return self::replies()->reply() ?? throw new Error('the bytes hold a reply');
    }

    /** Postmark, with the password as its token. */
    private static function api(): Vendors\Api
    {
        return Vendors\Api::postmark(Secret::of(self::PASSWORD));
    }

    /** Postmark taking the message. */
    private static function taken(): Response
    {
        return new Response(
            200,
            Headers::received([['Content-Type', 'application/json']]),
            '{"To": "ops@example.org", "SubmittedAt": "2026-12-09T10:00:01Z", "MessageID": "m-1", "ErrorCode": 0,'
                . ' "Message": "OK"}',
        );
    }

    /** Postmark refusing a recipient, in words of its own. */
    private static function refusal(): Response
    {
        return new Response(
            422,
            Headers::received([['Content-Type', 'application/json']]),
            '{"ErrorCode": 406, "Message": "' . self::WORDS . '"}',
        );
    }

    /** A turn waiting for Postmark's answer, after Resend went unanswered. */
    private static function waiting(): Vendors\Waiting
    {
        $resend = Vendors\Api::resend(Secret::of(self::PASSWORD));
        $first = new Vendors\InTurn([$resend, self::api()], self::message())->first();
        if (!$first instanceof Vendors\Waiting) {
            throw new Error('a turn asks its first provider');
        }
        $next = $first->unanswered(HttpError::of(UnansweredKind::Refused, $first->request()->url(), 'refused'));

        return $next instanceof Vendors\Waiting ? $next : throw new Error('a turn asks its next provider');
    }
}
