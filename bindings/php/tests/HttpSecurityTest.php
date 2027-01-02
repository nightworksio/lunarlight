<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Http\Base;
use Lunarlight\Http\Csp;
use Lunarlight\Http\CspDirective;
use Lunarlight\Http\CspSource;
use Lunarlight\Http\HostName;
use Lunarlight\Http\Nonce;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Quota;
use Lunarlight\Http\Retirement;
use Lunarlight\Http\RetirementError;
use Lunarlight\Http\RetirementFault;
use Lunarlight\Http\SecurityHeaders;
use Lunarlight\Http\SecurityPart;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * What `SecurityHeaders`, `Csp`, `Quota` and `Retirement` do that the vectors do not ask: a value
 * PHP hands over that is none, and an object that no change of it changes.
 */
final class HttpSecurityTest extends TestCase
{
    /** What the crate says of a name its grammar does not hold. */
    private const string NAME_REFUSED = 'the name is empty or holds a character its header has no place for';

    public function testAFeatureOfItsOwnOriginNeedsNoHosts(): void
    {
        $headers = SecurityHeaders::strict()
            ->allowingOwnOrigin('payment')
            ->allowingOwnOrigin('geolocation', [HostName::of('Maps.Example')]);

        self::assertContains(
            ['permissions-policy', 'payment=(self), geolocation=(self "https://maps.example")'],
            $headers->write(true),
        );
    }

    public function testAChangeAnswersANewOne(): void
    {
        $policy = Csp::none()->set(CspDirective::ImgSrc, [CspSource::data()]);
        self::assertSame('', $policy->without(CspDirective::ImgSrc)->write());
        self::assertSame('img-src data:', $policy->write());

        $headers = SecurityHeaders::strict();
        $left = $headers->without(SecurityPart::Hsts)->write(true);
        self::assertNotContains('strict-transport-security', array_column($left, 0));
        self::assertContains('strict-transport-security', array_column($headers->write(true), 0));
        self::assertNotContains('strict-transport-security', array_column($headers->write(false), 0));

        $route = Retirement::read('2026-06-30T00:00:00Z');
        self::assertCount(2, $route->followedBy('/v2')->write());
        self::assertCount(1, $route->write());
    }

    public function testTheStrictPolicyLoadsWhatIsThePagesOwn(): void
    {
        self::assertSame(
            implode('; ', [
                "default-src 'self'",
                "script-src 'self'",
                "style-src 'self'",
                "object-src 'none'",
                "base-uri 'none'",
                "form-action 'self'",
            ]),
            Csp::strict()->write(),
        );
    }

    public function testANonceIsExposedForThePageAndMarksThePolicy(): void
    {
        $nonce = Nonce::fromRandom(str_repeat("\0", 16));

        self::assertSame('AAAAAAAAAAAAAAAAAAAAAA==', $nonce->expose());
        $policy = Csp::none()->set(CspDirective::ScriptSrc, [CspSource::nonce()]);
        self::assertSame("script-src 'nonce-AAAAAAAAAAAAAAAAAAAAAA=='", $policy->write($nonce));
        self::assertSame("script-src 'none'", $policy->write());
        self::assertSame(['nonce' => '[REDACTED]'], $nonce->__debugInfo());
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function refused(): iterable
    {
        yield 'a nonce of too few bytes' => [
            static fn(): mixed => Nonce::fromRandom(str_repeat('a', 15)),
            ValueError::class,
            'a nonce is made of 16 random bytes',
        ];
        yield 'a digest in hexadecimal' => [
            static fn(): mixed => CspSource::sha256(hash('sha256', 'a')),
            ValueError::class,
            'a SHA-256 digest is 32 bytes',
        ];
        yield 'a SHA-384 digest in hexadecimal' => [
            static fn(): mixed => CspSource::sha384(hash('sha384', 'a')),
            ValueError::class,
            'a SHA-384 digest is 48 bytes',
        ];
        yield 'a SHA-512 digest of SHA-384' => [
            static fn(): mixed => CspSource::sha512(hash('sha384', 'a', true)),
            ValueError::class,
            'a SHA-512 digest is 64 bytes',
        ];
        yield 'a Trusted Types policy that is no string' => [
            // @phpstan-ignore argument.type (a number in place of a name, on purpose, to be refused)
            static fn(): mixed => Csp::none()->trustedTypes([1]),
            TypeError::class,
            'each name is a string',
        ];
        yield 'a Trusted Types policy in quotes' => [
            static fn(): mixed => Csp::none()->trustedTypes(["'none'"]),
            ValueError::class,
            self::NAME_REFUSED,
        ];
        yield 'a report group in capitals' => [
            static fn(): mixed => Csp::none()->reportTo('CSP'),
            ValueError::class,
            self::NAME_REFUSED,
        ];
        yield 'a feature no one may use, in capitals' => [
            static fn(): mixed => SecurityHeaders::strict()->allowingNobody('Camera'),
            ValueError::class,
            self::NAME_REFUSED,
        ];
        yield 'a feature of its own origin, in capitals' => [
            static fn(): mixed => SecurityHeaders::strict()->allowingOwnOrigin('Camera'),
            ValueError::class,
            self::NAME_REFUSED,
        ];
        yield 'a feature anyone may use, in capitals' => [
            static fn(): mixed => SecurityHeaders::strict()->allowingAnyone('Camera'),
            ValueError::class,
            self::NAME_REFUSED,
        ];
        yield 'a host of a feature that is none' => [
            // @phpstan-ignore argument.type (a text in place of a host, on purpose, to be refused)
            static fn(): mixed => SecurityHeaders::strict()->allowingOwnOrigin('camera', ['a.example']),
            TypeError::class,
            'each host is a Lunarlight\Http\HostName',
        ];
        yield 'a reporting group with a space' => [
            static fn(): mixed => SecurityHeaders::strict()->reportingTo(
                'a b',
                Base::endpoint('https://r.example/', Plain::Refused),
            ),
            ValueError::class,
            self::NAME_REFUSED,
        ];
        yield 'a port that is none' => [
            static fn(): mixed => CspSource::host(HostName::of('a.example'), 65_536),
            ValueError::class,
            'a port is a count from 0, not 65536',
        ];
        yield 'a source that is none' => [
            // @phpstan-ignore argument.type (a text in place of a source, on purpose, to be refused)
            static fn(): mixed => Csp::none()->set(CspDirective::ImgSrc, ["'self'; script-src *"]),
            TypeError::class,
            'each source is a Lunarlight\Http\CspSource',
        ];
        yield 'a host that is none' => [
            // @phpstan-ignore argument.type (a text in place of a host, on purpose, to be refused)
            static fn(): mixed => SecurityHeaders::strict()->framedBy(['a.example']),
            TypeError::class,
            'each host is a Lunarlight\Http\HostName',
        ];
        yield 'a max-age below zero' => [
            static fn(): mixed => SecurityHeaders::strict()->hsts(-1),
            ValueError::class,
            'a max-age is a count from 0, not -1',
        ];
        yield 'a max-age of every host below zero' => [
            static fn(): mixed => SecurityHeaders::strict()->hstsWithSubdomains(-1),
            ValueError::class,
            'a max-age is a count from 0, not -1',
        ];
        yield 'a quota below zero' => [
            static fn(): mixed => new Quota('a', -1),
            ValueError::class,
            'a quota is a count from 0, not -1',
        ];
        yield 'a window below zero' => [
            static fn(): mixed => new Quota('a', 1, -1),
            ValueError::class,
            'a window is a count from 0, not -1',
        ];
        yield 'a quota that is none, of a policy' => [
            // @phpstan-ignore argument.type (an object that is no quota, on purpose, to be refused)
            static fn(): mixed => Quota::policies([new stdClass()]),
            TypeError::class,
            'each quota is a Lunarlight\Http\Quota',
        ];
        yield 'a quota that is none, of a standing' => [
            // @phpstan-ignore argument.type (an object that is no quota, on purpose, to be refused)
            static fn(): mixed => Quota::standings([new stdClass()]),
            TypeError::class,
            'each quota is a Lunarlight\Http\Quota',
        ];
    }

    /**
     * @param Closure(): mixed $made
     * @param class-string<Throwable> $class
     */
    #[DataProvider('refused')]
    public function testAValueThatIsNoneIsRefused(Closure $made, string $class, string $says): void
    {
        $this->expectException($class);
        $this->expectExceptionMessage($says);

        $made();
    }

    public function testARetirementThatCannotBeSaidNamesItsFault(): void
    {
        $route = Retirement::read('2026-06-30T00:00:00Z');
        $asked = [
            'followedBy' => static fn(): mixed => $route->followedBy('/a>'),
            'explainedAt' => static fn(): mixed => $route->explainedAt('/a>'),
        ];
        foreach ($asked as $method => $ask) {
            try {
                $ask();
                self::fail("{$method} takes a target that ends its link");
            } catch (RetirementError $refused) {
                self::assertSame(RetirementFault::Target, $refused->reason());
                self::assertSame(RetirementFault::Target, $refused->reason);
                self::assertSame('target', $refused->kind());
            }
        }
    }
}
