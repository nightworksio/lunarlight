<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Ip\Address;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Socket\Arrived;
use Lunarlight\Socket\Close;
use Lunarlight\Socket\Dial;
use Lunarlight\Socket\Frame;
use Lunarlight\Socket\FrameError;
use Lunarlight\Socket\FrameFault;
use Lunarlight\Socket\Frames;
use Lunarlight\Socket\Handshake;
use Lunarlight\Socket\NotADial;
use Lunarlight\Socket\NotADialKind;
use Lunarlight\Socket\NotASocket;
use Lunarlight\Socket\NotASocketKind;
use Lunarlight\Socket\Opcode;
use Lunarlight\Socket\Place;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Socket\`, for what the vectors do not ask: the crate's constants,
 * what a reader holds after a close or a fault, what arrived before a fault, the bound on a
 * message, what a handshake and a dial hold, what is refused before the crate is asked, what a
 * refusal holds and explains, and that only the extension makes what it hands over.
 */
final class SocketClassesTest extends TestCase
{
    public function testTheConstantsAreTheCrates(): void
    {
        $tables = Tables::of('socket');

        self::assertSame([$tables['CONTROL'], $tables['MESSAGE']], [Frame::CONTROL, Handshake::MESSAGE]);
        self::assertSame(Handshake::MESSAGE, new Handshake('wss://example.com/')->most);
    }

    public function testAReaderIsOverAfterAClose(): void
    {
        $frames = new Frames();
        self::assertFalse($frames->over);

        $arrived = $frames->feed("\x88\x02\x03\xe8\x81\x01a");

        self::assertTrue($frames->over);
        self::assertCount(1, $arrived);
        self::assertSame([Opcode::Close, 1000, 0, ''], [
            $arrived[0]->kind,
            $arrived[0]->code,
            $arrived[0]->length,
            $arrived[0]->data(),
        ]);
        self::assertSame([], $frames->feed("\x81\x01a"));
    }

    public function testADumpOfWhatArrivedShowsItsKindLengthAndCode(): void
    {
        [$text, $close] = new Frames()->feed("\x81\x02hi\x88\x02\x03\xe8");

        self::assertSame(['kind' => 'text', 'length' => 2, 'code' => null], $text->__debugInfo());
        self::assertSame(['kind' => 'close', 'length' => 0, 'code' => 1000], $close->__debugInfo());
    }

    public function testAFaultHandsWhatArrivedBeforeItOnceAndEndsTheReader(): void
    {
        $frames = Frames::fromClient();
        $masked = Frame::masked(Opcode::Ping, 'hi', "\x01\x02\x03\x04") . "\x81\x01a";
        $refused = self::refused(static fn(): array => $frames->feed($masked));

        self::assertSame(
            [FrameFault::Protocol, 'protocol', 1002, 'a frame from the client is not masked'],
            [$refused->reason, $refused->kind(), $refused->closeCode, $refused->why],
        );
        self::assertTrue($frames->over);
        $before = $frames->beforeFault();
        self::assertCount(1, $before);
        self::assertSame([Opcode::Ping, 'hi', null, 2], [
            $before[0]->kind,
            $before[0]->data(),
            $before[0]->code,
            $before[0]->length,
        ]);
        self::assertSame([], $frames->beforeFault());
        self::assertSame([], $frames->feed("\x81\x81\x00\x00\x00\x00a"));
    }

    public function testNoChunkRefusedHandsNothingBeforeAFault(): void
    {
        self::assertSame([], new Frames()->beforeFault());
    }

    public function testAMessageIsReadUpToItsBound(): void
    {
        self::assertCount(1, new Frames(2)->feed("\x82\x02ab"));
        $refused = self::refused(static fn(): array => new Frames(1)->feed("\x82\x02ab"));

        self::assertSame(
            [FrameFault::TooLong, 'too_long', 1009, null],
            [$refused->reason(), $refused->kind(), $refused->closeCode, $refused->why],
        );
        self::assertSame('the other side sent a message longer than is taken', $refused->getMessage());
        $masked = Frame::masked(Opcode::Binary, 'ab', 'abcd') ?? '';
        self::assertCount(1, Frames::fromClient(2)->feed($masked));
        self::refused(static fn(): array => Frames::fromClient(1)->feed($masked));
    }

    public function testTextThatIsNotUtf8IsRefused(): void
    {
        $refused = self::refused(static fn(): array => new Frames()->feed("\x81\x01\xff"));

        self::assertSame([FrameFault::NotText, 1007], [$refused->reason, $refused->closeCode]);
    }

    public function testAMessageLongerThanTheReadersSpaceIsReadWhole(): void
    {
        $payload = str_repeat('a', 70_000);
        $written = Frame::unmasked(Opcode::Text, $payload) ?? '';
        $frames = new Frames();
        $arrived = [];
        foreach (str_split($written, 4_096) as $chunk) {
            $arrived = [...$arrived, ...$frames->feed($chunk)];
        }

        self::assertCount(1, $arrived);
        self::assertSame([Opcode::Text, 70_000], [$arrived[0]->kind, $arrived[0]->length]);
        self::assertSame($payload, $arrived[0]->data());
    }

    public function testAControlFrameLongerThanItCarriesIsWrittenAsNothing(): void
    {
        $long = str_repeat('a', Frame::CONTROL + 1);

        self::assertNull(Frame::unmasked(Opcode::Ping, $long));
        self::assertNull(Frame::masked(Opcode::Close, $long, 'abcd'));
        self::assertSame("\x89\x00", Frame::unmasked(Opcode::Ping, ''));
        self::assertSame("\x8a\x80abcd", Frame::masked(Opcode::Pong, '', 'abcd'));
    }

    /** @return array<string, array{string}> */
    public static function keys(): array
    {
        return ['none' => [''], 'three bytes' => ['abc'], 'five bytes' => ['abcde']];
    }

    #[DataProvider('keys')]
    public function testAKeyIsFourBytes(string $key): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a key is four bytes');
        Frame::masked(Opcode::Text, 'a', $key);
    }

    public function testACodePastSixteenBitsIsNoneACloseCarries(): void
    {
        self::assertSame([true, false, false], [Close::sendable(1000), Close::sendable(-1), Close::sendable(66_536)]);
        self::assertSame(["\x03\xe8", '', ''], [Close::payload(1000), Close::payload(1005), Close::payload(66_536)]);
    }

    /** @return array<string, array{Closure(): mixed, class-string, string}> */
    public static function refusedFirst(): array
    {
        return [
            'a bound below 0' => [
                static fn(): Frames => new Frames(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'a client\'s bound below 0' => [
                static fn(): Frames => Frames::fromClient(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'a handshake\'s bound below 0' => [
                static fn(): Handshake => new Handshake('wss://example.com/')->atMost(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'a port past 16 bits' => [
                static fn(): Dial => Dial::tls('example.com', 65_536),
                ValueError::class,
                'a port is a whole number from 0 to 65535',
            ],
            'a port below 0' => [
                static fn(): Dial => Dial::plain('example.com', -1),
                ValueError::class,
                'a port is a whole number from 0 to 65535',
            ],
            'a URL of no type' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Handshake => new Handshake(...[7]),
                TypeError::class,
                'a piece of a text is a string or a Secret',
            ],
            'a header of no type' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Handshake => new Handshake('wss://example.com/')->header('X-A', ...[7]),
                TypeError::class,
                'a piece of a text is a string or a Secret',
            ],
            'a web URL of no type' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Handshake => new Handshake('wss://example.com/')->atWeb(...[7]),
                TypeError::class,
                'a piece of a text is a string or a Secret',
            ],
            'a sub-protocol chosen of no type' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): ?string => new Handshake('wss://example.com/')->unchosen([7]),
                TypeError::class,
                'a text of UTF-8 was expected',
            ],
        ];
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $class
     */
    #[DataProvider('refusedFirst')]
    public function testWhatTheCrateCannotBeAskedIsRefusedFirst(Closure $call, string $class, string $message): void
    {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        $call();
    }

    public function testAHandshakeHoldsWhatItWasGiven(): void
    {
        $handshake = new Handshake(new Secret('wss://example.com/live?ticket=t'))
            ->header('X-Client', 'a')
            ->header('Authorization', new Secret('Bearer t'))
            ->protocol('v1')
            ->protocol('v2')
            ->atMost(1_024)
            ->cleartextAllowed();

        self::assertSame(
            [['v1', 'v2'], 1_024, true, 'wss://example.com/live?ticket=t', true],
            [
                $handshake->protocols,
                $handshake->most,
                $handshake->cleartext,
                $handshake->url()->expose(),
                $handshake->holdsSecret(),
            ],
        );
        self::assertSame(['X-Client', 'Authorization'], array_column($handshake->headers()->pairs(), 0));
        self::assertSame(
            ['url' => '[REDACTED]', 'headers' => ['X-Client', 'Authorization'], 'protocols' => ['v1', 'v2'],
                'most' => 1_024, 'cleartext' => true],
            $handshake->__debugInfo(),
        );
        self::assertFalse(new Handshake('wss://example.com/')->cleartext);
    }

    public function testADumpOfAHandshakeShowsNoKeyGivenAsASubProtocol(): void
    {
        $handshake = new Handshake('wss://example.com/')->protocol('realtime')->protocol('api-key.given');

        self::assertSame(['realtime', 'api-key.[REDACTED]'], $handshake->__debugInfo()['protocols']);
        self::assertSame(['realtime', 'api-key.given'], $handshake->protocols);
    }

    public function testAHandshakeTakesTheWebUrlAPolicySpelledAnew(): void
    {
        $handshake = new Handshake('ws://example.com/a')->atWeb(new Secret('https://example.org/b?t=1'));

        self::assertSame(['wss://example.org/b?t=1', true], [$handshake->url()->expose(), $handshake->holdsSecret()]);
        self::assertSame('https://example.org/b?t=1', $handshake->web()->expose());
        self::assertSame([NotASocketKind::Scheme, 'scheme'], self::unplaced(
            static fn(): Handshake => $handshake->atWeb('ftp://example.org/'),
        ));
        self::assertSame([NotASocketKind::User, 'user'], self::unplaced(
            static fn(): string => new Handshake('wss://u@example.com/')->web()->expose(),
        ));
    }

    public function testAPlaceShowsWhereItLeadsAndHandsItsTargetByAMethod(): void
    {
        $place = new Handshake('wss://[::1]:8443/live?t=1#top')->place();

        self::assertSame([true, '::1', 8443, '[::1]:8443', '/live?t=1'], [
            $place->secured,
            $place->host,
            $place->port,
            $place->authority,
            $place->target(),
        ]);
        self::assertSame(['secured' => true, 'host' => '::1', 'port' => 8443], $place->__debugInfo());
    }

    public function testADialHoldsItsHostAndHowItOpens(): void
    {
        $named = Dial::plain('mail.example.com', 587);
        $addressed = Dial::tls('[2001:db8::1]', 465)->cleartextAllowed();

        self::assertSame(['mail.example.com', null, 587, false, false, 'mail.example.com:587'], [
            $named->host,
            $named->address,
            $named->port,
            $named->opensSecured,
            $named->allowsCleartext,
            $named->place(),
        ]);
        self::assertInstanceOf(Address::class, $addressed->address);
        self::assertSame(['2001:db8::1', true, true, '[2001:db8::1]:465'], [
            $addressed->host,
            $addressed->opensSecured,
            $addressed->allowsCleartext,
            $addressed->place(),
        ]);
    }

    public function testADialSaysWhetherABoundSecretMayBeWrittenOverIt(): void
    {
        $password = (new Secret('hunter2', 'SMTP_PASSWORD'))->onlyTo(['smtp.example.org']);
        $dial = Dial::plain('smtp.example.org', 587);

        self::assertNull($dial->misdirected($password, true));
        self::assertSame('plain', $dial->misdirected($password, false)?->kind());
        self::assertSame('plain', $dial->cleartextAllowed()->misdirected($password, false)?->kind());
        $elsewhere = Dial::tls('smtp.evil.example', 465)->misdirected($password, true);
        self::assertSame(['unlisted', 'SMTP_PASSWORD', 'smtp.evil.example'], [
            $elsewhere?->kind(),
            $elsewhere?->secret,
            $elsewhere?->host,
        ]);
        self::assertNull(Dial::tls('smtp.evil.example', 465)->misdirected(new Secret('free'), false));

        $writing = Dial::tls('smtp.evil.example', 465)->writing(new Secret('free'));
        self::assertNull($writing->misdirects());
        self::assertSame('SMTP_PASSWORD', $writing->writing($password)->misdirects()?->secret);
        self::assertNull($dial->writing($password)->misdirects());
        self::assertSame('plain', $dial->cleartextAllowed()->writing($password)->misdirects()?->kind());
    }

    public function testABoundSecretIsSentInAHandshakeToItsHostAlone(): void
    {
        $token = (new Secret('tok-4f9a', 'GATEWAY_TOKEN'))->onlyTo(['gateway.example']);
        $here = (new Handshake('wss://gateway.example/?v=10'))->header('authorization', $token);
        $there = (new Handshake('wss://gateway.evil.example/?v=10'))->header('authorization', $token);

        self::assertNull($here->misdirected());
        self::assertNull($here->unsendable());
        $refused = $there->misdirected();
        self::assertSame(['unlisted', 'GATEWAY_TOKEN', 'gateway.evil.example'], [
            $refused?->kind(),
            $refused?->secret,
            $refused?->host,
        ]);
        self::assertSame((string) $refused, $there->unsendable());
        self::assertStringNotContainsString('tok-4f9a', (string) $refused . print_r($refused, true));

        $url = (new Secret('wss://other.example/?ticket=tk', 'GATEWAY_URL'))->onlyTo(['gateway.example']);
        $whole = (new Handshake($url))->misdirected();
        self::assertSame(['GATEWAY_URL', 'other.example'], [$whole?->secret, $whole?->host]);
        $plain = (new Handshake('ws://gateway.example/'))->header('authorization', $token)->cleartextAllowed();
        self::assertSame('plain', $plain->misdirected()?->kind());
        self::assertSame((string) $plain->misdirected(), $plain->unsendable());
    }

    public function testADialRefusalSaysWhyAndNothingOfTheHost(): void
    {
        $refused = null;
        try {
            Dial::tls('127.1', 25);
        } catch (NotADial $refused) {
        }
        self::assertInstanceOf(NotADial::class, $refused);
        self::assertSame([NotADialKind::Host, 'host'], [$refused->reason, $refused->kind()]);
        self::assertSame('socket.dial.host', $refused->said()['id'] ?? null);
        self::assertSame(NotADialKind::Port, self::port());
    }

    public function testARefusalExplainsItself(): void
    {
        $code = Code::declare('ACME_E0001', 502, 'Unread', 'Check.', 'https://acme.example/errors');
        $frame = self::refused(static fn(): array => new Frames()->feed("\x81\x01\xff"));

        self::assertSame('the other side sent text that is not UTF-8', $frame->explain($code)->detail());
        $socket = null;
        try {
            new Handshake('http://example.com/')->place();
        } catch (NotASocket $socket) {
        }
        self::assertInstanceOf(NotASocket::class, $socket);
        self::assertSame($socket->getMessage(), $socket->explain($code)->detail());
        $dial = null;
        try {
            Dial::tls('example.com', 0);
        } catch (NotADial $dial) {
        }
        self::assertInstanceOf(NotADial::class, $dial);
        self::assertSame('port 0 is no port a connection is made to', $dial->explain($code)->detail());
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        foreach (
            [Arrived::class, Place::class, Dial::class, Frame::class, Close::class, FrameError::class,
                NotASocket::class, NotADial::class] as $class
        ) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** The kind of the refusal of a dial to port 0. */
    private static function port(): NotADialKind
    {
        try {
            Dial::plain('example.com', 0);
        } catch (NotADial $refused) {
            return $refused->reason();
        }
        self::fail('port 0 was dialled');
    }

    /**
     * The reason and kind of what `call` refuses as no socket.
     *
     * @return array{NotASocketKind, string}
     */
    private static function unplaced(Closure $call): array
    {
        try {
            $call();
        } catch (NotASocket $refused) {
            return [$refused->reason(), $refused->kind()];
        }
        self::fail('the URL was taken');
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** The refusal `call` throws. */
    private static function refused(Closure $call): FrameError
    {
        try {
            $call();
        } catch (FrameError $refused) {
            return $refused;
        }
        self::fail('the frames were read');
    }
}
