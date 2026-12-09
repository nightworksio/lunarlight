<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use DateTimeImmutable;
use Exception;
use LogicException;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Asked;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Received;
use Lunarlight\Cassette\Recorder;
use Lunarlight\Cassette\Replay;
use Lunarlight\Cassette\Scrub;
use Lunarlight\Cassette\Sent;
use Lunarlight\Clock\StoppedClock;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing that can hold a credential prints one, by any route PHP has for showing an object:
 * the ones that read past `__debugInfo`, such as `var_export` and a cast to an array, among them.
 */
final class HeldTest extends TestCase
{
    private const string KEY = 'specimen-value-1234';

    private const string URL = 'https://u:' . self::KEY . '@api.example/notes?key=' . self::KEY;

    /** @return iterable<string, array{object}> */
    public static function holders(): iterable
    {
        $headers = [['Authorization', 'Bearer ' . self::KEY], ['Set-Cookie', 'id=' . self::KEY]];
        $sent = new Sent('POST', self::URL, $headers, 'password=' . self::KEY);
        $received = new Received(200, $headers, '{"token":"' . self::KEY . '"}');
        $asked = new Asked('POST', self::URL, $headers, Body::of('password=' . self::KEY));
        $answered = new Answered(200, $headers, Body::of('{"token":"' . self::KEY . '"}'));
        $exchange = new Exchange($asked, $answered);
        $recorder = new Recorder(
            Server::scripted($received),
            new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00.75Z')),
        );
        $recorder->send($sent);
        yield 'a request sent' => [$sent];
        yield 'a response received' => [$received];
        yield 'a request recorded' => [$asked];
        yield 'a response recorded' => [$answered];
        yield 'a body' => [Body::of(self::KEY)];
        yield 'an exchange' => [$exchange];
        yield 'a cassette' => [new Cassette([$exchange])];
        yield 'a recorder that has sent one' => [$recorder];
        yield 'a replay of one' => [new Replay(new Cassette([$exchange]))];
        yield 'a scrub that knows one' => [(new Scrub())->knowing(self::KEY)->replacing(self::KEY, 'gone')];
    }

    #[DataProvider('holders')]
    public function testNoDumpShowsACredential(object $holder): void
    {
        ob_start();
        var_dump($holder);
        debug_zval_dump($holder);
        $dumped = (string) ob_get_clean();
        $dumped .= print_r($holder, true) . var_export($holder, true) . var_export((array) $holder, true)
            . var_export(get_object_vars($holder), true) . json_encode($holder) . json_encode((array) $holder);
        self::assertStringNotContainsString(self::KEY, $dumped);
    }

    #[DataProvider('holders')]
    public function testNothingThatHoldsOneIsSerialised(object $holder): void
    {
        $this->expectException(Exception::class);
        $this->expectExceptionMessageMatches(
            "/^(Serialization of 'SensitiveParameterValue' is not allowed|a [a-z]+ is not serialised: .+)$/D",
        );
        serialize($holder);
    }

    /** @return iterable<string, array{class-string}> */
    public static function serialisedHolders(): iterable
    {
        yield 'a recorder' => [Recorder::class];
        yield 'a scrub' => [Scrub::class];
    }

    /** One made from a serialised text could hold anything at all, so none is. */
    #[DataProvider('serialisedHolders')]
    public function testNothingThatHoldsOneIsMadeFromASerialisedText(string $class): void
    {
        $this->expectException(LogicException::class);
        $this->expectExceptionMessageMatches('/^a [a-z]+ is not unserialised: make it with new [A-Za-z]+$/D');
        unserialize('O:' . \strlen($class) . ":\"{$class}\":0:{}");
    }

    public function testATraceThroughOneDoesNotShowIt(): void
    {
        $ignored = (string) ini_get('zend.exception_ignore_args');
        ini_set('zend.exception_ignore_args', '0');
        try {
            (static function (Sent $sent, Received $received): never {
                throw new RuntimeException("{$sent->method} failed with {$received->status}");
            })(new Sent('GET', self::URL, [['Authorization', self::KEY]], self::KEY), new Received(401, [], self::KEY));
        } catch (RuntimeException $thrown) {
            $arguments = $thrown->getTrace()[0]['args'] ?? null;
            self::assertIsArray($arguments, 'the trace holds the arguments');
            self::assertInstanceOf(Sent::class, $arguments[0] ?? null);
            $shown = (string) $thrown . $thrown->getTraceAsString() . print_r($arguments, true)
                . var_export($arguments, true) . json_encode($arguments);
            self::assertStringNotContainsString(self::KEY, $shown);
            self::assertStringContainsString('GET failed with 401', $shown);
        } finally {
            ini_set('zend.exception_ignore_args', $ignored);
        }
    }

    /** What is held out of sight is still read where it is asked for by name. */
    public function testWhatIsHeldIsReadThroughItsMethods(): void
    {
        $headers = [['Authorization', self::KEY]];
        $sent = new Sent('get', self::URL, $headers, self::KEY);
        self::assertSame(['GET', self::URL, $headers, self::KEY], [
            $sent->method, $sent->url(), $sent->headers(), $sent->body(),
        ]);
        $received = new Received(201, $headers, null);
        self::assertSame([201, $headers, null], [$received->status, $received->headers(), $received->body()]);
        self::assertSame([[], ''], [new Received(204)->headers(), new Received(204)->body()]);
        self::assertSame([[], ''], [new Sent('GET', self::URL)->headers(), new Sent('GET', self::URL)->body()]);
        $body = Body::of(self::KEY, true);
        self::assertSame([self::KEY, true, null], [$body->bytes(), $body->scrubbed, $body->omitted]);
        $asked = new Asked('GET', self::URL, $headers, $body);
        self::assertSame(['GET', self::URL, $headers, $body], [
            $asked->method, $asked->url(), $asked->headers(), $asked->body(),
        ]);
        $answered = new Answered(200, $headers, $body);
        self::assertSame([200, $headers, $body], [$answered->status, $answered->headers(), $answered->body()]);
    }
}
