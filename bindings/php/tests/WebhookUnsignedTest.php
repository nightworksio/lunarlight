<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Webhook\Unsigned;
use Lunarlight\Webhook\UnsignedReason;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use RuntimeException;
use Throwable;
use TypeError;

/** `Lunarlight\Webhook\Unsigned`, which the extension declares: why a delivery cannot be signed. */
final class WebhookUnsignedTest extends TestCase
{
    public function testARefusalToSignSaysWhatTheEngineSaysOfItsReason(): void
    {
        foreach (UnsignedReason::cases() as $reason) {
            $unsigned = new Unsigned($reason);
            // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
            self::assertInstanceOf(RuntimeException::class, $unsigned);
            self::assertSame($reason, $unsigned->reason);
            self::assertSame($reason->message(), $unsigned->getMessage());
            self::assertContains("webhook.unsigned.{$reason->value}", Said::ids($unsigned->said()));
            self::assertNull($unsigned->getPrevious());
        }
        self::assertTrue((new ReflectionClass(Unsigned::class))->isFinal());
    }

    public function testWhatARefusalToSignHoldsIsReadAndNeverWritten(): void
    {
        $unsigned = new Unsigned(UnsignedReason::Time);
        self::assertTrue(isset($unsigned->reason));
        foreach ([
            // @phpstan-ignore assign.propertyProtectedSet, assign.propertyType (a write that is refused)
            'a write' => static fn() => $unsigned->reason = null,
            'a property of its own' => static function () use ($unsigned): void {
                // @phpstan-ignore property.notFound (a write that is refused)
                $unsigned->more = 1;
            },
            'serialize' => static fn(): string => serialize($unsigned),
            'clone' => static fn(): object => clone $unsigned,
        ] as $at => $write) {
            try {
                $write();
                self::fail("{$at} was taken");
            } catch (Throwable $refused) {
                self::assertNotInstanceOf(TypeError::class, $refused, $refused->getMessage());
            }
        }
        self::assertSame(UnsignedReason::Time, $unsigned->reason);
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>}> */
    public static function misused(): iterable
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a reason by its name' => [static fn(): Unsigned => new Unsigned('time'), TypeError::class];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'no reason' => [static fn(): Unsigned => new Unsigned(), ArgumentCountError::class];
        yield 'more' => [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): Unsigned => new Unsigned(UnsignedReason::Time, 1),
            ArgumentCountError::class,
        ];
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $thrown
     */
    #[DataProvider('misused')]
    public function testWhatIsNotItsTypeIsRefusedAsPhpRefusesIt(Closure $call, string $thrown): void
    {
        try {
            $call();
            self::fail('it was taken');
        } catch (Throwable $refused) {
            self::assertSame($thrown, $refused::class, $refused->getMessage());
        }
    }
}
