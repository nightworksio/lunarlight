<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Exception;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Timing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;

/**
 * `Lunarlight\Webhook\Refused`, which the extension declares: why a delivery is refused, in the
 * engine's words, read here from the crate's `tables.json`.
 */
final class WebhookRefusedTest extends TestCase
{
    use WebhookTables;

    #[DataProvider('refusals')]
    public function testARefusalSaysWhatTheEngineSaysOfItsReason(string $kind, string $message): void
    {
        $reason = Reason::from($kind);
        $refused = new Refused($reason, 'x-signature', Timing::NotYet);
        self::assertSame(self::said($message), $refused->getMessage());
        self::assertSame($reason, $refused->reason);
        self::assertSame('x-signature', $refused->what);
        self::assertSame(Timing::NotYet, $refused->timing);
        self::assertNull($refused->getPrevious());
    }

    public function testARefusalThatIsGivenNothingSaysNothingOfIt(): void
    {
        $refused = new Refused(Reason::Missing);
        self::assertSame('the delivery carries no ', $refused->getMessage());
        self::assertNull($refused->what);
        self::assertNull($refused->timing);
        self::assertSame(Reason::OutsideTolerance->message(''), (new Refused(Reason::OutsideTolerance))->getMessage());
    }

    public function testARefusalIsARuntimeExceptionThatHoldsTheOneBeforeIt(): void
    {
        $before = new Exception('before');
        $line = __LINE__ + 1;
        $refused = new Refused(Reason::Replayed, previous: $before);
        // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
        self::assertInstanceOf(RuntimeException::class, $refused);
        self::assertSame($before, $refused->getPrevious());
        self::assertSame(__FILE__, $refused->getFile());
        self::assertSame($line, $refused->getLine());
        self::assertSame(0, $refused->getCode());
        self::assertTrue((new ReflectionClass(Refused::class))->isFinal());
    }

    public function testARefusalGivenNullForEachChoiceIsOneGivenNothing(): void
    {
        $refused = new Refused(Reason::Missing, null, null, null);
        self::assertSame((new Refused(Reason::Missing))->getMessage(), $refused->getMessage());
        self::assertNull($refused->what);
        self::assertNull($refused->timing);
        self::assertNull($refused->getPrevious());
    }

    public function testWhatARefusalHoldsIsReadAndNeverWritten(): void
    {
        $refused = new Refused(Reason::Missing, 'x');
        self::assertTrue(isset($refused->reason, $refused->what));
        self::assertFalse(isset($refused->timing));
        foreach ([
            // @phpstan-ignore assign.propertyProtectedSet, assign.propertyType (a write that is refused)
            'a write' => static fn() => $refused->reason = null,
            'a property of its own' => static function () use ($refused): void {
                // @phpstan-ignore property.notFound (a write that is refused)
                $refused->more = 1;
            },
            'serialize' => static fn(): string => serialize($refused),
            'clone' => static fn(): object => clone $refused,
        ] as $at => $write) {
            try {
                $write();
                self::fail("{$at} was taken");
            } catch (Throwable $refusedToo) {
                self::assertNotInstanceOf(TypeError::class, $refusedToo, $refusedToo->getMessage());
            }
        }
        self::assertSame(Reason::Missing, $refused->reason);
        self::assertSame(['id' => 'webhook.refused.missing', 'arguments' => ['what' => 'x']], $refused->said());
    }

    public function testWhatAStoreThrewIsWithheldInTheRefusalAndTheOneBeforeIt(): void
    {
        $refused = Refused::unkept(new RuntimeException('no route to redis://:hunter2@cache.internal'));
        self::assertSame(Reason::Unkept, $refused->reason);
        self::assertSame('RuntimeException: no route to redis://[REDACTED]@cache.internal', $refused->what);
        self::assertSame(Reason::Unkept->message($refused->what), $refused->getMessage());
        $before = $refused->getPrevious();
        self::assertInstanceOf(RuntimeException::class, $before);
        self::assertSame($refused->what, $before->getMessage());
        self::assertStringNotContainsString('hunter2', (string) $refused);
        self::assertContains('webhook.refused.unkept', Said::ids($refused->said()));
        self::assertStringNotContainsString('redis', (string) json_encode($refused->said()));
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>}> */
    public static function misused(): iterable
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a reason by its name' => [static fn(): Refused => new Refused('missing'), TypeError::class];
        yield 'a what that is no text' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): Refused => new Refused(Reason::Missing, 1),
            TypeError::class,
        ];
        yield 'a time by its name' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): Refused => new Refused(Reason::OutsideTolerance, timing: 'expired'),
            TypeError::class,
        ];
        yield 'a previous that is not thrown' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): Refused => new Refused(Reason::Missing, previous: new stdClass()),
            TypeError::class,
        ];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'a refusal of no reason' => [static fn(): Refused => new Refused(), ArgumentCountError::class];
        yield 'a refusal of more' => [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): Refused => new Refused(Reason::Missing, null, null, null, 1),
            ArgumentCountError::class,
        ];
        yield 'a store that threw nothing' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): Refused => Refused::unkept(new stdClass()),
            TypeError::class,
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
