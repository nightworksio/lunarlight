<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Learned;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;
use ValueError;

final class LearnedTest extends TestCase
{
    private const string SECRET = 'hunter2hunter2';

    public function testWhatIsLearnedIsRemovedByTheRedactorItHandsOutMadeOnceUntilItChanges(): void
    {
        $learned = new Learned(8);
        $before = $learned->redactor();
        self::assertSame($before, $learned->redactor());
        $learned->keep(Secret::named('PASSWORD', self::SECRET));
        $after = $learned->redactor();
        self::assertNotSame($before, $after);
        self::assertSame('a [REDACTED]', $after->text('a ' . self::SECRET));
        $learned->keep(Secret::of(self::SECRET));
        self::assertSame($after, $learned->redactor());
        self::assertSame($learned, $learned->spelled());
        self::assertNotSame($after, $learned->redactor());
        self::assertSame('[REDACTED]', $learned->redactor()->text(base64_encode(self::SECRET)));
    }

    public function testTheRulesGivenAreKeptBesideWhatIsLearned(): void
    {
        $learned = new Learned(1, '<gone>', known: ['DB' => 'database-password']);
        $learned->keep(Secret::of('é'));
        self::assertSame('<gone> <gone>', $learned->redactor()->text('database-password é'));
        $short = new Learned(2);
        $short->keep(Secret::of('é'));
        self::assertSame('é', $short->redactor()->text('é'));
    }

    public function testAGateHoldsWhatIsLearned(): void
    {
        $learned = new Learned(8);
        $learned->keep(Secret::of(self::SECRET));
        $learned->keep(Secret::of('short'));
        self::assertTrue($learned->gate()->finds('a ' . self::SECRET));
        self::assertFalse($learned->gate()->finds('a short one'));
    }

    public function testNothingAboutItShowsAValue(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('@0'));
        $learned = new Learned(8, known: ['known value'])->timed($clock);
        $learned->keep(Secret::named('B', self::SECRET));
        $learned->keepUntil(Secret::of('another value'), new DateTimeImmutable('@1'));
        self::assertSame(
            [
                'shortest' => 8,
                'many' => 4096,
                'timed' => true,
                'values' => [
                    ['value' => '[REDACTED:B]', 'until' => 'ever'],
                    ['value' => '[REDACTED]', 'until' => 601_000_000],
                ],
            ],
            $learned->__debugInfo(),
        );
        self::assertSame(0, preg_match('/' . self::SECRET . '|known/', print_r($learned, true) . Dumps::of($learned)));
        self::assertSame('a [REDACTED]', $learned->redactor()->text('a known value'));
        try {
            serialize($learned);
            self::fail('it is serialised');
        } catch (LogicException) {
        }
        $this->expectException(LogicException::class);
        unserialize('O:' . \strlen(Learned::class) . ':"' . Learned::class . '":0:{}');
    }

    public function testACountIsOneOrMore(): void
    {
        foreach ([0, -1] as $count) {
            try {
                new Learned(1)->crowdedPast($count);
                self::fail("{$count} is taken");
            } catch (ValueError $refused) {
                self::assertSame("how many are many is 1 or more, and {$count} is fewer", $refused->getMessage());
            }
        }
        $this->expectExceptionObject(new ValueError('the shortest value is 1 or more, and 0 is fewer'));
        new Learned(0);
    }

    public function testRulesNoRedactorIsMadeOfAreRefusedWhenARedactorIsAskedFor(): void
    {
        $learned = new Learned(8, '');
        $this->expectException(InvalidRule::class);
        $learned->redactor();
    }

    public function testATimePastTheLastThereIsHoldsAValueForGood(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('9999-12-30T00:00:00Z'));
        $learned = new Learned(8)->timed($clock)->margin(10 * 24 * 60 * 60);
        $learned->keepUntil(Secret::of(self::SECRET), $clock->now());
        $before = new Learned(8)->timed($clock)->margin(-700_000_000_000);
        $before->keepUntil(Secret::of('another value'), $clock->now());
        $clock->set(new DateTimeImmutable('+100000-01-01T00:00:00Z'));
        self::assertSame('[REDACTED]', $learned->redactor()->text(self::SECRET));
        self::assertSame('[REDACTED]', $before->redactor()->text('another value'));
    }

    /**
     * The first and the last microsecond there is are times a value is held until, and the one
     * past the last is not: those are the bounds of the Rust crate's clock.
     */
    public function testTheFirstAndTheLastMomentThereIsAreTimesAndTheNextIsNot(): void
    {
        $first = -377_705_023_201;
        $last = 253_402_207_200;
        $held = static function (string $expires): mixed {
            $learned = new Learned(8)->timed(new StoppedClock(new DateTimeImmutable('@0')))->margin(0);
            $learned->keepUntil(Secret::of(self::SECRET), new DateTimeImmutable($expires));

            return $learned->__debugInfo()['values'];
        };
        $until = static fn(int|string $until): array => [['value' => '[REDACTED]', 'until' => $until]];
        self::assertSame($until($first * 1_000_000), $held("@{$first}"));
        self::assertSame($until($last * 1_000_000 + 999_999), $held("@{$last}.999999"));
        self::assertSame($until('ever'), $held('@' . ($last + 1)));
    }

    public function testAValueIsLetGoAfterItsTimeAndThenNoLongerCrowds(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('@0'));
        $learned = new Learned(8)->timed($clock)->retained(1)->crowdedPast(1);
        $learned->sent(SecretText::of('Bearer ')->thenSecret(Secret::of(self::SECRET)));
        $learned->keep(Secret::of('another value'));
        $learned->keepUntil(Secret::of('a third value'), new DateTimeImmutable('@0'));
        self::assertSame(3, $learned->crowded());
        self::assertNull($learned->crowded());
        $clock->set(new DateTimeImmutable('@1'));
        self::assertSame('[REDACTED]', $learned->redactor()->text(self::SECRET));
        $clock->set(new DateTimeImmutable('@1200'));
        self::assertSame(self::SECRET . ' a third value', $learned->redactor()->text(self::SECRET . ' a third value'));
        self::assertNull($learned->crowded());
        $learned->keep(Secret::of('a fourth value'));
        self::assertSame(2, $learned->crowded());
    }

    public function testEachLineOfAValueIsHeldAsRustReadsItsLines(): void
    {
        $learned = new Learned(1);
        $learned->keep(Secret::named('KEY', "first\r\nsecond\rthird\n"));
        $learned->keep(Secret::of("ends\r"));
        self::assertSame(
            '[REDACTED]|[REDACTED]|x|[REDACTED]',
            $learned->redactor()->text("first|second\rthird|x|ends\r"),
        );
    }
}
