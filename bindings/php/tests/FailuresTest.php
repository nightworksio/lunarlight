<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Error;
use Lunarlight\Native\Redact\Redactor;
use Lunarlight\Native\Webhook\Verifier;
use Lunarlight\Webhook\Refused;
use PHPUnit\Framework\TestCase;
use TypeError;
use ValueError;

/**
 * What the extension cannot do, it says: nothing that failed is answered as nothing, as
 * zero or as the first second of 1970, which are right answers to other questions.
 */
final class FailuresTest extends TestCase
{
    public function testALineHasNoLengthBelowZero(): void
    {
        $redactor = new Redactor('[X]');
        $none = $redactor->stream(0);
        self::assertSame("[X]\n\n[X]", $none->push("a\n\nb") . $none->finish(), 'none is the fewest');
        foreach ([-1, PHP_INT_MIN] as $longest) {
            try {
                $redactor->stream($longest);
                self::fail("{$longest} bytes is a length");
            } catch (ValueError $refused) {
                self::assertSame(
                    "a stream reads lines of 0 bytes or more whole, and {$longest} is fewer",
                    $refused->getMessage(),
                    'as the package words it',
                );
            }
        }
    }

    /** Read lossily it would be looked for as another value, and stay in every line. */
    public function testAKnownValueThatIsNoTextIsNotLookedForAsAnother(): void
    {
        foreach ([[["\xFF secret"], 'a known value'], [["\xFF" => 'secret'], 'the name of a known value']] as [$known, $what]) {
            try {
                new Redactor(known: $known);
                self::fail("{$what} was taken");
            } catch (TypeError $refused) {
                self::assertSame(
                    "{$what} is not UTF-8; the package looks for it with its own code",
                    $refused->getMessage(),
                );
            }
        }
    }

    public function testADateThatDoesNotSayItsInstantIsNotReadAsAnother(): void
    {
        $verifier = new Verifier('stripe', 'whsec_' . 'n0t-a-real-one');
        $unreadable = new class ('2026-01-01T00:00:00Z') extends DateTimeImmutable {
            public function format(string $format): string
            {
                return $format === 'u' ? 'soon' : parent::format($format);
            }
        };
        try {
            $verifier->verify([], '', null, $unreadable);
            self::fail('the date was read');
        } catch (Refused $refused) {
            self::fail("the date was read, and the delivery refused as {$refused->reason->value}");
        } catch (Error $failed) {
            self::assertSame("the date cannot be read: format('u') answered no microseconds", $failed->getMessage());
        }
        try {
            $verifier->verify([], '', null, new DateTimeImmutable('2026-01-01T00:00:00.5Z'));
            self::fail('nothing was signed');
        } catch (Refused $refused) {
            self::assertSame('missing', $refused->reason->value, 'a date that says it is read');
        }
    }
}
