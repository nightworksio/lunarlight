<?php

declare(strict_types=1);

namespace Lunarlight\Mail\Tests;

use DateTimeImmutable;
use DateTimeZone;
use LogicException;
use Lunarlight\Mail\Address;
use Lunarlight\Mail\Attachment;
use Lunarlight\Mail\Auth;
use Lunarlight\Mail\Dialogue;
use Lunarlight\Mail\Envelope;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Kind;
use Lunarlight\Mail\Listed;
use Lunarlight\Mail\Mail;
use Lunarlight\Mail\Mailbox;
use Lunarlight\Mail\MailError;
use Lunarlight\Mail\Message;
use Lunarlight\Mail\MessageId;
use Lunarlight\Mail\Next;
use Lunarlight\Mail\Opening;
use Lunarlight\Mail\Recipients;
use Lunarlight\Mail\Replies;
use Lunarlight\Mail\Reply;
use Lunarlight\Mail\Stage;
use Lunarlight\Mail\Step;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;

/**
 * What the vectors do not ask: the words of an error, what a dump shows, and a dialogue handed what
 * it did not ask for.
 */
final class MailTest extends TestCase
{
    public function testEveryKindHasASentenceOfItsOwn(): void
    {
        $sentences = array_map(static fn(Kind $kind): string => $kind->sentence(), Kind::cases());
        self::assertSame($sentences, array_values(array_unique($sentences)));
        self::assertCount(35, Kind::cases());
        $said = array_map(static fn(Stage $stage): string => $stage->said(), Stage::cases());
        self::assertSame($said, array_values(array_unique($said)));
    }

    public function testAnErrorSaysItsStageItsRecipientItsCodesAndItsSizesAndNoWordsOfTheServer(): void
    {
        $error = (new MailError(Kind::Refused, Stage::Recipient))->answered(550, '5.1.1')->recipientAt(2);
        self::assertSame(
            "the SMTP server refused in its answer to RCPT TO, for the envelope's recipient 2 counted from 0, "
                . 'so the message went to no one (550 5.1.1)',
            $error->getMessage(),
        );
        self::assertSame('refused', $error->kind());
        self::assertFalse($error->transient());
        self::assertSame(550, $error->serverCode);
        self::assertSame(2, $error->recipient);
        self::assertSame(
            'the SMTP server asked to be tried again later (421)',
            (new MailError(Kind::Transient))->answered(421, null)->getMessage(),
        );
        self::assertTrue((new MailError(Kind::Transient))->transient());
        $large = MailError::tooLarge(10, 5);
        self::assertSame('the message is larger than it may be: it is 10 bytes, and may be 5', $large->getMessage());
        self::assertSame([10, 5], $large->sizes);
    }

    public function testAnOpeningHasItsPort(): void
    {
        self::assertSame(
            [465, 587, 25],
            array_map(static fn(Opening $opening): int => $opening->port(), Opening::cases()),
        );
    }

    public function testARecipientIsNamedByItsPlace(): void
    {
        $recipients = Recipients::of(
            [Mailbox::parse('a@example.org')],
            [Mailbox::parse('b@example.org'), Mailbox::parse('c@example.org')],
            [Mailbox::parse('d@example.org')],
        );
        self::assertSame('cc[1]', (string) $recipients->position(2));
        self::assertSame(Listed::Bcc, $recipients->position(3)?->list);
        self::assertNull($recipients->position(4));
        self::assertCount(4, $recipients->positioned());
        self::assertTrue(Address::parse('a@Example.ORG')->same(Address::parse('a@example.org')));
        self::assertFalse(Address::parse('A@example.org')->same(Address::parse('a@example.org')));
    }

    public function testAnEnvelopeBeyondAsciiNeedsSmtpUtf8(): void
    {
        $ascii = Address::parse('a@example.org');
        $wide = Address::parseUtf8('jörg@example.org');
        self::assertFalse(Envelope::of($ascii, [Address::parse('b@example.org')])->needsUtf8());
        self::assertTrue(Envelope::of($wide, [$ascii])->needsUtf8());
        self::assertTrue(Envelope::of($ascii, [$wide])->needsUtf8());
        $this->expectExceptionObject(new MailError(Kind::NoRecipient));
        Envelope::of($ascii, []);
    }

    public function testAReplyIsNamedByItsCodesAlone(): void
    {
        self::assertSame('550 5.1.1', (new Reply(550, '5.1.1', ['no such user']))->named());
        self::assertSame('421', (new Reply(421, null, ['busy']))->named());
        self::assertTrue((new Reply(421, null, []))->transient());
        self::assertFalse((new Reply(550, null, []))->transient());
    }

    public function testAReplyThatNeverEndsItsLineIsRefusedOnceItIsTooLong(): void
    {
        $replies = new Replies();
        $replies->take(str_repeat('2', Replies::MOST_LINE));
        self::assertNull($replies->reply());
        $replies->take('5');
        $this->expectExceptionObject(new MailError(Kind::ReplyTooLong));
        $replies->reply();
    }

    public function testADateIsWrittenInUtcWhateverZoneItIsGivenIn(): void
    {
        $at = new DateTimeImmutable('2026-11-28 09:04:11', new DateTimeZone('Europe/Amsterdam'));
        self::assertSame('Sat, 28 Nov 2026 08:04:11 +0000', Mail::date($at));
    }

    public function testAMessageIsLeftAsItWasByWhatIsMadeOfIt(): void
    {
        $message = Message::of(
            Mailbox::parse('a@example.org'),
            Recipients::of([Mailbox::parse('b@example.org')]),
            MessageId::of('x', 'example.org'),
            new DateTimeImmutable('2026-11-28T08:04:11Z'),
        );
        $before = $message->written(PHP_INT_MAX)->text();
        $message->subject('Changed')->text('Changed')->bccWritten();
        self::assertSame($before, $message->written(PHP_INT_MAX)->text());
    }

    public function testAMessageIsDumpedWithoutItsSubjectBodiesOrFields(): void
    {
        $message = Message::of(
            Mailbox::parse('Releases <releases@example.org>'),
            Recipients::of([Mailbox::parse('ops@example.org')]),
            MessageId::of('0f0f0f0f', 'example.org'),
            new DateTimeImmutable('2026-11-28T08:04:11Z'),
        )
            ->subject('Your code is hunter1')
            ->text('Sign in: https://example.org/in?token=hunter2')
            ->html('<a href="https://example.org/in?token=hunter3">in</a>')
            ->field('List-Unsubscribe', '<https://example.org/out?token=hunter4>');
        $written = $message->written(1 << 20);
        foreach ([$message, $written] as $one) {
            ob_start();
            var_dump($one);
            $dumped = (string) ob_get_clean();
            foreach ([$dumped, print_r($one, true), Dumps::of($one)] as $dump) {
                self::assertDoesNotMatchRegularExpression('/hunter|token/', $dump);
            }
        }
        $shown = $message->__debugInfo();
        self::assertSame(
            [20, 45, 53, 1, false, []],
            [$shown['subjectBytes'], $shown['textBytes'], $shown['htmlBytes'], $shown['fields'], $shown['blind'],
                $shown['attachments']],
        );
        self::assertSame('releases@example.org', (string) $shown['from']->address);
        self::assertNull($shown['replyTo']);
        self::assertNull($shown['inReplyTo']);
        self::assertSame([], $shown['references']);
        self::assertNull(Message::of(
            Mailbox::parse('a@example.org'),
            Recipients::of([Mailbox::parse('b@example.org')]),
            MessageId::of('x', 'example.org'),
            new DateTimeImmutable('2026-11-28T08:04:11Z'),
        )->__debugInfo()['htmlBytes']);
        self::assertSame(
            ['bytes' => \strlen($written->text()), 'envelope' => $written->envelope],
            $written->__debugInfo(),
        );
    }

    public function testAnAttachmentIsDumpedWithoutItsBytes(): void
    {
        $attachment = Attachment::of('a.txt', 'Text/Plain', 'secret words');
        self::assertSame('secret words', $attachment->content());
        self::assertStringNotContainsString('secret', Dumps::of($attachment) . Dumps::of($attachment->inline('<a@b>')));
        self::assertSame(
            ['filename' => 'a.txt', 'mediaType' => 'text/plain', 'contentId' => null, 'length' => 12],
            $attachment->__debugInfo(),
        );
        self::assertSame(
            ['filename' => 'a.txt', 'mediaType' => 'text/plain', 'contentId' => 'a@example.org', 'length' => 12],
            $attachment->inline('<a@example.org>')->__debugInfo(),
        );
        foreach ([0, 1, 2, 3, 56, 57, 58, 114, 1000] as $length) {
            $sized = Attachment::of('a.bin', 'application/octet-stream', str_repeat('x', $length));
            self::assertSame(\strlen($sized->part()), $sized->length(), (string) $length);
            $inline = $sized->inline('a@example.org');
            self::assertSame(\strlen($inline->part()), $inline->length(), (string) $length);
        }
    }

    public function testAnInlinePartLeavesTheFileItWasMadeFromAsItWas(): void
    {
        $attachment = Attachment::of('logo.png', 'image/png', 'x');
        $inline = $attachment->inline('logo@example.org');
        self::assertNull($attachment->contentId);
        self::assertNull($attachment->url());
        self::assertSame('logo@example.org', $inline->contentId);
        self::assertSame('cid:logo@example.org', $inline->url());
        self::assertSame('other@example.org', $inline->inline('other@example.org')->contentId);
    }

    public function testAMessageWithInlinePartsIsHeldToItsBoundBeforeItIsEncoded(): void
    {
        $message = Message::of(
            Mailbox::parse('sender@example.org'),
            Recipients::of([Mailbox::parse('to@example.org')]),
            MessageId::of('x', 'example.org'),
            new DateTimeImmutable('2026-11-28T08:04:11Z'),
        )->html('<p>Hi</p>')->attach(
            Attachment::of('big.png', 'image/png', str_repeat("\0", 10_000))->inline('big@example.org'),
        );
        $length = \strlen($message->written(PHP_INT_MAX)->text());
        self::assertSame($length, \strlen($message->written($length)->text()));
        try {
            $message->written($length - 1);
            self::fail('a message over its bound was written');
        } catch (MailError $error) {
            self::assertSame(Kind::TooLarge, $error->kind);
            self::assertSame([$length, $length - 1], $error->sizes);
        }
    }

    public function testNoDumpOfASignInShowsItsCredential(): void
    {
        $password = Secret::named('PASSWORD', 'hunter2');
        foreach ([
            Auth::plain('user', $password),
            Auth::login('user', $password),
            Auth::xoauth2('user', $password),
        ] as $auth) {
            $dumped = print_r($auth, true) . var_export($auth->__debugInfo(), true);
            self::assertStringNotContainsString('hunter2', $dumped);
            self::assertStringNotContainsString(base64_encode('hunter2'), (string) $auth->first());
            self::assertStringContainsString('[REDACTED:PASSWORD]', $dumped);
        }
        $unnamed = Auth::login('user', Secret::of('hunter2'));
        self::assertSame("[REDACTED]\r\n", (string) $unnamed->passwordLine());
        self::assertSame(base64_encode('hunter2') . "\r\n", $unnamed->passwordLine()->expose());
    }

    public function testASignInIsNeitherSerialisedNorMadeFromASerialisedText(): void
    {
        try {
            serialize(Auth::plain('user', Secret::of('hunter2')));
            self::fail('a sign-in was serialised');
        } catch (LogicException $error) {
            self::assertStringStartsWith('a sign-in is not serialised: ', $error->getMessage());
        }
        $this->expectException(LogicException::class);
        $this->expectExceptionMessage('a sign-in is not unserialised');
        unserialize('O:' . \strlen(Auth::class) . ':"' . Auth::class . '":0:{}');
    }

    public function testADialogueRefusesWhatItDidNotAskFor(): void
    {
        $dialogue = Dialogue::probing('[192.0.2.1]', Opening::Tls);
        self::assertSame($dialogue, $dialogue->signingIn(Auth::plain('u', Secret::of('p')))->cleartextAllowed());
        self::assertSame(Next::Receive, $dialogue->receive('220 ')->next);
        self::assertSame("EHLO [192.0.2.1]\r\n", $dialogue->receive("ready\r\n")->line?->expose());
        foreach ([static fn(): Step => $dialogue->secured()] as $asked) {
            try {
                $asked();
                self::fail('it was not asked');
            } catch (MailError $error) {
                self::assertSame(Kind::Unasked, $error->kind);
            }
        }
        $quit = $dialogue->receive("554 no\r\n");
        self::assertSame(Next::Quit, $quit->next);
        self::assertSame(Stage::Hello, $quit->error?->stage);
        $this->expectExceptionObject(new MailError(Kind::Unasked));
        $dialogue->receive("250 more\r\n");
    }

    public function testAnUnreadableReplyEndsTheDialogue(): void
    {
        $dialogue = Dialogue::probing('client.example.org', Opening::Tls);
        try {
            $dialogue->receive("hello\r\n");
            self::fail('it was read');
        } catch (MailError $error) {
            self::assertSame(Kind::UnreadableReply, $error->kind);
        }
        $this->expectExceptionObject(new MailError(Kind::Unasked));
        $dialogue->receive("220 ready\r\n");
    }

    public function testTextThatIsNoUtf8IsReadAsRustReadsIt(): void
    {
        self::assertSame("a=EF=BF=BDb\r\n", Mail::quotedPrintable("a\xFFb"));
        self::assertSame("Subject: =?UTF-8?Q?a=EF=BF=BD?=\r\n", Mail::unstructuredField('Subject', "a\xC3"));
    }

    public function testARefusedStarttlsEndsTheSessionAtItsStage(): void
    {
        $dialogue = Dialogue::probing('client.example.org', Opening::StartTls);
        $asked = self::after($dialogue, "220 ready\r\n", "250-mx.example.org\r\n250 STARTTLS\r\n");
        self::assertSame("STARTTLS\r\n", $asked->line?->expose());
        self::assertSame(Stage::StartTls, self::after($dialogue, "454 not now\r\n")->error?->stage);
    }

    public function testALoginWhoseUsernameIsRefusedEndsTheSessionAtTheSignIn(): void
    {
        $dialogue = Dialogue::probing('client.example.org', Opening::Tls)
            ->signingIn(Auth::login('user', Secret::of('hunter2')));
        $named = self::after(
            $dialogue,
            "220 ready\r\n",
            "250-mx.example.org\r\n250 AUTH LOGIN\r\n",
            "334 VXNlcm5hbWU6\r\n",
        );
        self::assertSame(base64_encode('user') . "\r\n", $named->line?->expose());
        self::assertSame(Stage::Auth, self::after($dialogue, "535 no\r\n")->error?->stage);
    }

    public function testASignInTheMechanismCannotSendIsRefused(): void
    {
        foreach ([
            static fn(): Auth => Auth::login('', Secret::of('p')),
            static fn(): Auth => Auth::login('user', Secret::of('')),
            static fn(): Auth => Auth::xoauth2("us\x01er", Secret::of('token')),
            static fn(): Auth => Auth::xoauth2('user', Secret::of("to\x01ken")),
        ] as $signIn) {
            try {
                $signIn();
                self::fail('it was made');
            } catch (MailError $error) {
                self::assertSame(Kind::BadCredentials, $error->kind);
            }
        }
    }

    public function testAFieldIsNamedAsAFieldIs(): void
    {
        $mailbox = Mailbox::parse('a@example.org');
        try {
            Mail::addressField('Bad Name', [$mailbox]);
            self::fail('it was written');
        } catch (MailError $error) {
            self::assertSame(Kind::BadFieldName, $error->kind);
        }
        $message = Message::of(
            $mailbox,
            Recipients::of([$mailbox]),
            MessageId::of('x', 'example.org'),
            new DateTimeImmutable('2026-11-28T08:04:11Z'),
        );
        $this->expectExceptionObject(new MailError(Kind::BadFieldName));
        $message->field('Bad Name', 'value');
    }

    public function testAMailboxClosedByAnAngleBracketItNeverOpenedHasNoAddress(): void
    {
        $this->expectExceptionObject(new MailError(Kind::Unaddressed));
        Mailbox::parse('Name a@example.org>');
    }

    public function testASignInAnsweredAtOnceEndsWhereItsAnswerSays(): void
    {
        foreach (["235 ok\r\n" => null, "535 no\r\n" => Stage::Auth] as $answer => $stage) {
            $dialogue = Dialogue::probing('client.example.org', Opening::Tls)
                ->signingIn(Auth::xoauth2('user', Secret::of('token')));
            $step = self::after($dialogue, "220 ready\r\n", "250-mx.example.org\r\n250 AUTH XOAUTH2\r\n", $answer);
            self::assertSame(Next::Quit, $step->next);
            self::assertSame($stage, $step->error?->stage);
        }
    }

    public function testASizeBeyondWhatPhpCountsIsTakenAsTheMostItCounts(): void
    {
        $envelope = Envelope::of(Address::parse('a@example.org'), [Address::parse('b@example.org')]);
        $dialogue = Dialogue::sending('client.example.org', Opening::Tls, $envelope, "Subject: x\r\n\r\nx\r\n");
        $step = self::after($dialogue, "220 ready\r\n", "250-mx.example.org\r\n250 SIZE 9999999999999999999\r\n");
        self::assertStringStartsWith('MAIL FROM:<a@example.org>', (string) $step->line?->expose());
    }

    public function testANameThatReordersItsTextIsRefused(): void
    {
        $this->expectExceptionObject(new MailError(Kind::BadFilename));
        Attachment::of("a\u{061C}b.txt", 'text/plain', '');
    }

    public function testAFormatCharacterIsToldFromItsNeighbours(): void
    {
        $hiding = [
            0xAD, 0x61C, 0x180E, 0x200B, 0x200F, 0x202A, 0x202E, 0x2060, 0x206F, 0xFEFF,
            0xFFF9, 0xFFFB, 0xE0000, 0xE007F,
        ];
        $showing = [
            0xAC, 0xAE, 0x61B, 0x61D, 0x180D, 0x180F, 0x200A, 0x2010, 0x2029, 0x202F, 0x205F,
            0x2070, 0xFEFE, 0xFF00, 0xFFF8, 0xFFFC, 0xDFFFF, 0xE0080,
        ];
        foreach ($hiding as $point) {
            self::assertTrue(Characters::hides(mb_chr($point, 'UTF-8')), dechex($point));
        }
        foreach ($showing as $point) {
            self::assertFalse(Characters::hides(mb_chr($point, 'UTF-8')), dechex($point));
        }
    }

    public function testAMailboxIsMadeOfANameAndAnAddress(): void
    {
        $address = Address::parse('a@example.org');
        self::assertSame('Ann <a@example.org>', Mailbox::of(' Ann ', $address)->written());
        self::assertNull(Mailbox::of(" \t", $address)->name);
        self::assertNull(Mailbox::of(null, $address)->name);
        $this->expectExceptionObject(new MailError(Kind::BadName));
        Mailbox::of('a"b', $address);
    }

    public function testAMessageIdOfNoDotAtomIsRefused(): void
    {
        $this->expectExceptionObject(new MailError(Kind::BadMessageId));
        MessageId::of('a b', 'example.org');
    }

    public function testRecipientsAreCountedWhereTheyAreMade(): void
    {
        $most = array_map(
            static fn(int $at): Mailbox => Mailbox::parse("r{$at}@example.org"),
            range(1, Recipients::MOST),
        );
        self::assertCount(Recipients::MOST, Recipients::of($most)->envelope());
        $this->expectExceptionObject(new MailError(Kind::NoRecipient));
        Recipients::of([]);
    }

    public function testAReplyIsTransientForEveryCodeOfFourHundred(): void
    {
        self::assertTrue((new Reply(400, null, []))->transient());
        self::assertTrue((new Reply(499, null, []))->transient());
        self::assertFalse((new Reply(399, null, []))->transient());
        self::assertFalse((new Reply(500, null, []))->transient());
    }

    public function testASignInIsDumpedWithItsCredentialRedacted(): void
    {
        self::assertSame(
            ['mechanism' => 'LOGIN', 'username' => 'user', 'credential' => '[REDACTED:PASSWORD]'],
            Auth::login('user', Secret::named('PASSWORD', 'hunter2'))->__debugInfo(),
        );
    }

    public function testEveryFieldAMessageWritesItselfIsRefusedAndEveryOtherIsWrittenInTurn(): void
    {
        $message = self::message();
        foreach ([
            'Bcc', 'Cc', 'Date', 'From', 'In-Reply-To', 'MIME-Version', 'Message-ID', 'References', 'Reply-To',
            'Sender', 'Subject', 'To', 'content-x',
        ] as $name) {
            try {
                $message->field($name, 'x');
                self::fail("{$name} was taken");
            } catch (MailError $error) {
                self::assertSame(Kind::ReservedField, $error->kind, $name);
            }
        }
        $text = $message->field('Contents', 'a')->field('X-B', "\x01b\x7F")->written(PHP_INT_MAX)->text();
        self::assertStringContainsString("Contents: a\r\nX-B: b\r\n", $text);
    }

    public function testWhatIsGivenTwiceIsWrittenAsItWasGivenLast(): void
    {
        $first = MessageId::of('first', 'example.org');
        $second = MessageId::of('second', 'example.org');
        $earlier = MessageId::of('earlier', 'example.org');
        $text = self::message()
            ->replyTo(Mailbox::parse('one@example.org'))
            ->replyTo(Mailbox::parse('two@example.org'))
            ->html('<p>one</p>')
            ->html('<p>two</p>')
            ->inReplyTo($first)
            ->inReplyTo($second, [$earlier, $first])
            ->written(PHP_INT_MAX)
            ->text();
        self::assertStringContainsString("Reply-To: <two@example.org>\r\n", $text);
        self::assertStringContainsString('<p>two</p>', $text);
        self::assertStringNotContainsString('<p>one</p>', $text);
        self::assertStringContainsString(
            "In-Reply-To: <second@example.org>\r\nReferences: <earlier@example.org> <first@example.org> "
                . "<second@example.org>\r\n",
            $text,
        );
    }

    public function testTlsIsBegunOnceAndNotAfterWhatWasInjected(): void
    {
        $dialogue = Dialogue::probing('client.example.org', Opening::StartTls);
        self::after($dialogue, "220 ready\r\n", "250-mx.example.org\r\n250 STARTTLS\r\n", "220 go ahead\r\n");
        self::assertSame("EHLO client.example.org\r\n", $dialogue->secured()->line?->expose());
        foreach ([$dialogue, self::injected()] as $done) {
            try {
                $done->secured();
                self::fail('TLS was begun again');
            } catch (MailError $error) {
                self::assertSame(Kind::Unasked, $error->kind);
            }
        }
    }

    /** A dialogue that was handed more after its answer to STARTTLS. */
    private static function injected(): Dialogue
    {
        $dialogue = Dialogue::probing('client.example.org', Opening::StartTls);
        self::after($dialogue, "220 ready\r\n", "250-mx.example.org\r\n250 STARTTLS\r\n");
        try {
            $dialogue->receive("220 go ahead\r\n250 more\r\n");
            self::fail('what was injected was read');
        } catch (MailError $error) {
            self::assertSame(Kind::Injected, $error->kind);
        }

        return $dialogue;
    }

    private static function message(): Message
    {
        return Message::of(
            Mailbox::parse('a@example.org'),
            Recipients::of([Mailbox::parse('b@example.org')]),
            MessageId::of('x', 'example.org'),
            new DateTimeImmutable('2026-11-28T08:04:11Z'),
        );
    }

    /** Where `dialogue` stopped, after reading each reply of `replies` in turn. */
    private static function after(Dialogue $dialogue, string ...$replies): Step
    {
        $step = null;
        foreach ($replies as $reply) {
            $step = $dialogue->receive($reply);
        }
        self::assertNotNull($step);

        return $step;
    }
}
