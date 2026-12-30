<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Refusing;
use Lunarlight\Tests\Support\Sending;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;

/**
 * No refusal of `Lunarlight\Http\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class HttpNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a host name that is none' => [static fn(): mixed => Http\HostName::of(self::SECRET . ' ')],
            'a Basic password that is no UTF-8' => [
                static fn(): mixed => Http\Authorization::basicHeader('token', new Secret(self::SECRET . "\xFF")),
            ],
            'received headers that are no pairs' => [
                static fn(): mixed => Http\Headers::received([['Authorization', self::SECRET, self::SECRET]]),
            ],
            'a header whose value is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Http\Headers()->with('Authorization', [self::SECRET]),
            ],
            'a cookie header whose value holds a semicolon' => [
                static fn(): mixed => Http\Cookies::header([['session', self::SECRET . ';']]),
            ],
            'a request body that is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Http\Request(Http\Method::Post, 'https://api.example/')->body([self::SECRET]),
            ],
            'a credential with a control byte' => [
                static fn(): mixed => Http\Credential::of(new Secret(self::SECRET . "\x7f")),
            ],
            'a percent-encoded text that is no UTF-8' => [
                static fn(): mixed => Http\Percent::decodeText(self::SECRET . '%FF'),
            ],
            'a nonce that is too long' => [static fn(): mixed => Http\Nonce::fromRandom(self::SECRET)],
            'a structured field that is not read' => [static fn(): mixed => Http\Structured::item(self::SECRET . '"')],
            'a link that is not closed' => [static fn(): mixed => Http\Link::parse('<' . self::SECRET)],
            'a target not in the origin form' => [static fn(): mixed => Http\Target::read(self::SECRET)],
            'a base with a login' => [
                static fn(): mixed => Http\Base::new('https://token:' . self::SECRET . '@api.example/'),
            ],
            'an authority whose port is none' => [static fn(): mixed => Http\Base::hostAndPort(self::SECRET . ':x')],
            'an idempotency key with a line break' => [
                static fn(): mixed => Http\IdempotencyKey::of(self::SECRET . "\n"),
            ],
            'a form past its bytes' => [
                static fn(): mixed => Http\Form::read('password=' . self::SECRET, new Http\FormLimits(4)),
            ],
            'a form in parts past its bytes' => [
                static fn(): mixed => Http\Multipart::read(
                    "--b\r\nContent-Disposition: form-data; name=\"password\"\r\n\r\n" . self::SECRET . "\r\n--b--",
                    Http\Boundary::read('b') ?? throw new RuntimeException('a boundary'),
                    new Http\MultipartLimits(4),
                ),
            ],
            'a path template that is relative' => [static fn(): mixed => new Http\PathTemplate(self::SECRET)],
            'a template filled with a dot segment' => [
                static fn(): mixed => new Http\PathTemplate('/v1/{id}/{key}')
                    ->fill(['id' => '..', 'key' => self::SECRET]),
            ],
            'a range that is no range' => [static fn(): mixed => Http\ByteRanges::read(self::SECRET)],
            'a cookie whose value holds a semicolon' => [
                static fn(): mixed => new Http\SetCookie('session', new Secret(self::SECRET . ';')),
            ],
            'a host cookie set over plain HTTP' => [
                static function (): void {
                    new Http\Jar(new StoppedClock(new DateTimeImmutable('@0')))->set(
                        'http://api.example/',
                        Http\SetCookie::parse('__Host-session=' . self::SECRET)
                            ?? throw new RuntimeException('a cookie'),
                    );
                },
            ],
            'a request to a host a local API is not' => [
                static function (): void {
                    Http\Listening::here(8080)->admits(Http\Headers::received([['Host', self::SHOWN . '.example']]));
                },
            ],
            'a call refused with a token in its body' => [
                static fn(): mixed => new Http\Response(401, null, '{"token":"' . self::SECRET . '"}')->jsonBody(),
            ],
            'a next page at another origin' => [
                static fn(): mixed => new Http\Response(
                    200,
                    Http\Headers::received([['Link', '<https://elsewhere.example/?t=' . self::SECRET . '>; rel=next']]),
                )->nextPage('https://api.example/?t=' . self::SECRET),
            ],
            'a response whose status is none' => [
                static fn(): mixed => new Http\Response(99, null, self::SECRET),
            ],
            'a request whose header no client sends' => [
                static fn(): mixed => Http\Session::handed(new Http\Jar(), 'X-Session')->run(
                    new Sending(
                        new Http\Request(Http\Method::Get, 'https://api.example/')
                            ->header('Authorization', new Secret(self::SECRET . "\n")),
                    ),
                    static fn(): Http\Response => new Http\Response(200),
                ),
            ],
            'an item whose time is no date' => [
                // @phpstan-ignore argument.type (a time that is none, on purpose, to be refused)
                static fn(): mixed => new Http\Stamped(self::SECRET, new stdClass()),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
