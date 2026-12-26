<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Http\CacheControl;
use Lunarlight\Http\CacheControlError;
use Lunarlight\Http\CacheControlFault;
use Lunarlight\Http\CacheDirective;
use Lunarlight\Http\EntityTag;
use Lunarlight\Http\Revision;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;
use TypeError;
use ValueError;

/**
 * What `CacheControl`, `EntityTag` and `Revision` do that the vectors do not ask: a value PHP hands
 * over that is none, and an object that no change of it changes.
 */
final class HttpKeptTest extends TestCase
{
    public function testAChangeAnswersANewOne(): void
    {
        $kept = CacheControl::of([CacheDirective::public(), CacheDirective::maxAge(60)]);
        self::assertSame('private, max-age=60', $kept->unshared()->write());
        self::assertSame('public, max-age=60', $kept->write());
        self::assertTrue($kept->holds('max-age'));
        self::assertFalse($kept->holds('private'));
        self::assertSame('private, no-store', CacheControl::unkept()->write());

        $untold = Revision::untold();
        self::assertCount(1, $untold->modified(0)?->write() ?? []);
        self::assertSame([], $untold->write());
        self::assertNull($untold->modified(-1));
        self::assertNull($untold->modified(PHP_INT_MAX));
    }

    public function testTwoTagsAreComparedStronglyAndWeakly(): void
    {
        $strong = EntityTag::ofSha256(str_repeat("\0", 32));
        $weak = EntityTag::read('W/' . $strong->written);

        self::assertInstanceOf(EntityTag::class, $weak);
        self::assertFalse($strong->weak);
        self::assertTrue($weak->weak);
        self::assertTrue($strong->strongly($strong));
        self::assertFalse($strong->strongly($weak));
        self::assertTrue($strong->weakly($weak));
        self::assertFalse($strong->weakly(EntityTag::ofSha256(str_repeat("\1", 32))));
    }

    public function testDirectivesThatContradictNameTheirFault(): void
    {
        try {
            CacheControl::of([CacheDirective::public(), CacheDirective::noStore()]);
            self::fail('an answer that is kept by any cache and by none is taken');
        } catch (CacheControlError $refused) {
            self::assertSame(CacheControlFault::Contradiction, $refused->reason());
            self::assertSame(CacheControlFault::Contradiction, $refused->reason);
            self::assertSame("a Cache-Control's `public` contradicts its `no-store`", $refused->getMessage());
        }
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function refused(): iterable
    {
        yield 'a digest in hexadecimal' => [
            static fn(): mixed => EntityTag::ofSha256(hash('sha256', 'a')),
            ValueError::class,
            'a SHA-256 digest is 32 bytes',
        ];
        yield 'a directive that is none' => [
            // @phpstan-ignore argument.type (a text in place of a directive, on purpose, to be refused)
            static fn(): mixed => CacheControl::of(['public']),
            TypeError::class,
            'each directive is a Lunarlight\Http\CacheDirective',
        ];
        $times = [
            'max-age' => CacheDirective::maxAge(...),
            's-maxage' => CacheDirective::sharedMaxAge(...),
            'stale-while-revalidate' => CacheDirective::staleWhileRevalidate(...),
            'stale-if-error' => CacheDirective::staleIfError(...),
        ];
        foreach ($times as $name => $of) {
            yield "a {$name} below zero" => [
                static fn(): mixed => $of(-1),
                ValueError::class,
                'a time is a count from 0, not -1',
            ];
        }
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
}
