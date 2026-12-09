<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Bytes\Extension;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use ReflectionProperty;

/**
 * A redactor answers the same whichever engine its parts were made for: the extension is
 * only faster, so nothing a caller hands over may depend on whether it was loaded then.
 */
final class HandOffTest extends TestCase
{
    private const string TEXT = "pin=1234 and client_secret: hunter2\nmine=abc and hunter3 on its own";

    private const string REDACTED = "pin=[X] and client_secret: [X]\nmine=[X] and [X] on its own";

    private const array FIRED = ['key:client_secret' => 1, 'key:mine' => 1, 'known:DB' => 1, 'shape:pin' => 1];

    public function testPartsMadeByEitherEngineGoTogether(): void
    {
        $made = static fn(): array => [
            Keys::credentials()->named('mine'),
            [new Shape('pin', 'pin=([0-9]+)', '[0-9]')],
        ];
        $parts = [$made(), Extension::without($made)];
        foreach ($parts as [$keys]) {
            foreach ($parts as [, $shapes]) {
                foreach ([true, false] as $handed) {
                    $new = static fn(): Redactor => new Redactor('[X]', $keys, $shapes, ['DB' => 'hunter3']);
                    $redactor = $handed ? $new() : Extension::without($new);
                    $report = new Report();
                    self::assertSame(self::REDACTED, $redactor->text(self::TEXT, $report));
                    self::assertSame(self::FIRED, $report->toArray());
                    $stream = $redactor->stream();
                    self::assertSame(self::REDACTED, $stream->push(self::TEXT) . $stream->finish());
                    self::assertSame(self::FIRED, $stream->report->toArray());
                }
            }
        }
    }

    /**
     * Where the extension answers, a redactor hands its work to it unless something it was
     * handed is the package's own or the extension cannot take it: keys made without it, known
     * values of one name given apart, or a value that is not text.
     */
    public function testARedactorHandsItsWorkToTheExtensionWhereItCan(): void
    {
        $handed = static fn(Redactor $redactor): bool => new ReflectionProperty(Redactor::class, 'native')
            ->getValue($redactor) !== null;
        $answers = Extension::answers('redact');
        self::assertSame($answers, $handed(new Redactor()));
        self::assertSame($answers, $handed(new Redactor(keys: Keys::credentials(), known: ['A' => 'abc'])));
        $own = Extension::without(static fn(): Keys => Keys::credentials());
        self::assertFalse($handed(new Redactor(keys: $own)));
        $apart = [Secret::named('A', 'one'), Secret::named('B', 'two'), Secret::named('A', 'three')];
        self::assertFalse($handed(new Redactor(known: $apart)));
        self::assertFalse($handed(new Redactor(known: ["\xFF\xFEkey"])));
        self::assertFalse($handed(Extension::without(static fn(): Redactor => new Redactor())));
    }

    public function testKeysMadeByEitherEngineAreJoined(): void
    {
        $own = Extension::without(static fn(): Keys => Keys::none()->named('mine'));
        foreach ([$own->and(Keys::credentials()), Keys::credentials()->and($own)] as $keys) {
            self::assertSame(
                'mine=[REDACTED] client_secret=[REDACTED] other=c',
                new Redactor(keys: $keys, shapes: [])->text('mine=a client_secret=b other=c'),
            );
        }
    }

    /** The extension's rules are text. Bytes that are none are still a credential to look for. */
    public function testWhatIsNotTextIsLookedForAllTheSame(): void
    {
        $report = new Report();
        self::assertSame('a [REDACTED] b', new Redactor(known: ["\xFF\xFEkey"])->text("a \xFF\xFEkey b", $report));
        self::assertSame(['known' => 1], $report->toArray());

        $named = new Redactor(
            keys: Keys::none()->named('pin'),
            shapes: [new Shape('word', 'hunter')],
            known: ["\xFF" => 'abc'],
        );
        $report = new Report();
        self::assertSame('pin=[REDACTED] [REDACTED]2 [REDACTED]', $named->text('pin=1 hunter2 abc', $report));
        self::assertSame(["key:pin" => 1, "known:\xFF" => 1, 'shape:word' => 1], $report->toArray());
    }

    public function testAStreamCountsEachRuleOnce(): void
    {
        $stream = new Redactor('[X]', known: ['hunter2'])->stream();
        self::assertSame("a [X]\n", $stream->push("a hunter2\n"));
        self::assertSame(['known' => 1], $stream->report->toArray());
        self::assertSame("nothing\n", $stream->push("nothing\n"));
        self::assertSame(['known' => 1], $stream->report->toArray());
        self::assertSame("[X] password=[X]\n", $stream->push("hunter2 password=b\n"));
        self::assertSame('', $stream->finish());
        self::assertSame(['key:password' => 1, 'known' => 2], $stream->report->toArray());
        self::assertSame('[X]', $stream->push('hunter2') . $stream->finish());
        self::assertSame(['key:password' => 1, 'known' => 3], $stream->report->toArray());
    }
}
