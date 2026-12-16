<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Spelling;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;
use TypeError;

/**
 * What each of the extension's redact classes answers, held to the value: a text, a value and a
 * stream written without what the rules match, what fired, what a gate finds, how a value is
 * spelled and what a dump shows, each with a value no default holds, so that a method that
 * answered anything else would be told apart.
 */
final class RedactAnswersTest extends TestCase
{
    private const string KNOWN = 'opensesame';

    public function testAStreamReadsALineOfAtMostThisManyBytesWhole(): void
    {
        self::assertSame(65_536, new ReflectionClassConstant(Redactor::class, 'LONGEST_LINE')->getValue());
    }

    public function testATextIsWrittenWithTheMarkerInPlaceOfWhatIsKnown(): void
    {
        $report = new Report();
        $redactor = new Redactor(marker: '<gone>', known: ['DOOR' => self::KNOWN]);

        self::assertSame('say <gone> twice: <gone>', $redactor->text('say opensesame twice: opensesame', $report));
        self::assertCount(2, $report);
        self::assertSame(['known:DOOR' => 2], $report->toArray());
        self::assertSame(['marker' => '<gone>'], $redactor->__debugInfo());
    }

    public function testWhatARedactorTookIsEachSecretItFound(): void
    {
        $taken = new Redactor(known: ['DOOR' => self::KNOWN])->taken('open with opensesame');

        self::assertSame([self::KNOWN], array_map(static fn(Secret $secret): string => $secret->expose(), $taken));
    }

    public function testAValueKeepsWhatIsNoCredential(): void
    {
        $redactor = new Redactor(keys: Keys::none()->named('pin'));

        self::assertSame(
            ['pin' => '[REDACTED]', 'count' => 42, 'note' => 'plain'],
            $redactor->value(['pin' => '8231', 'count' => 42, 'note' => 'plain']),
        );
    }

    public function testAStreamAnswersWhatNoLaterPieceCanChange(): void
    {
        $stream = new Redactor(known: ['DOOR' => self::KNOWN])->stream();

        $written = $stream->push("line one opensesame\nline two opens") . $stream->push("esame\n") . $stream->finish();

        self::assertSame("line one [REDACTED]\nline two [REDACTED]\n", $written);
        self::assertCount(2, $stream->report);
        self::assertSame(['report' => $stream->report], $stream->__debugInfo());
    }

    public function testAShapeIsNamedAsItWasMade(): void
    {
        self::assertSame('ticket', new Shape('ticket', 'TK-[0-9]{6}')->name);
        $named = array_map(static fn(Shape $shape): string => $shape->name, Shape::standard());
        self::assertContains('jwt', $named);
    }

    public function testAGateFindsWhatItWasHandedASecretOrItsText(): void
    {
        $gate = new Gate([Secret::of(self::KNOWN), 'hunter2']);

        self::assertSame([true, true, false], [
            $gate->finds('the door says opensesame'),
            $gate->finds('hunter2'),
            $gate->finds('nothing here'),
        ]);
        self::assertSame(['secrets' => 2], $gate->__debugInfo());
        self::assertSame('nothing here', (string) $gate->check('nothing here'));
        self::assertSame('it is [REDACTED]', (string) $gate->redacted(
            new Redactor(known: ['DOOR' => self::KNOWN]),
            'it is opensesame',
        ));
    }

    public function testAnUnmadeRuleSaysWhichKind(): void
    {
        try {
            new Redactor(shapes: [new Shape('broken', '(')]);
            self::fail('the rule was made');
        } catch (InvalidRule $refused) {
            self::assertSame('pattern', $refused->kind);
        }
    }

    public function testAValueIsSpelledEachWayItIsWritten(): void
    {
        self::assertSame('c2VzYW1l', Spelling::of('base64', 'sesame'));
        self::assertContains('SESAME', Spelling::spellings('sesame', true));
    }

    public function testValuesThatDifferOnlyInWhatIsDrawnAreAlike(): void
    {
        $alike = new Alike(true, [32], true);

        self::assertNull($alike->difference(['id' => '0b5f9d5e-4f4b-4c1e-9a3e-2b7e1c6d8f10'], [
            'id' => '1c6e0e6f-5a5c-4d2f-8b4f-3c8f2d7e9a21',
        ]));
        self::assertSame(['/n'], $alike->difference(['n' => 1], ['n' => 2]));
    }
}
