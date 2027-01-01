<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Reference;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Spelling;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Moving;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;
use stdClass;
use TypeError;
use ValueError;

/**
 * What each of the extension's redact classes answers, held to the value: a text, a value and a
 * stream written without what the rules match, what fired, what a gate finds, how a value is
 * spelled, where two values differ, what values learned are removed and until when, and what a
 * dump shows, each with a value no default holds, so that a method that answered anything else
 * would be told apart.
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
        $redactor = new Redactor(new Rules(marker: '<gone>', known: ['DOOR' => self::KNOWN]));

        self::assertSame('say <gone> twice: <gone>', $redactor->text('say opensesame twice: opensesame', $report));
        self::assertCount(2, $report);
        self::assertSame(['known:DOOR' => 2], $report->toArray());
        self::assertSame(['marker' => '<gone>'], $redactor->__debugInfo());
    }

    public function testRulesShowTheirMarkerAndHowManyValuesTheyHold(): void
    {
        $rules = new Rules('<gone>', known: ['DOOR' => [self::KNOWN, 'sesame2'], 'PIN' => ''], handed: ['shown-1']);

        self::assertSame(['marker' => '<gone>', 'known' => 2, 'handed' => 1], $rules->__debugInfo());
        self::assertSame(
            ['marker' => '[REDACTED]', 'known' => 0, 'handed' => 0],
            new Rules()->__debugInfo(),
        );
        $learning = new Rules('<gone>', known: ['DOOR' => ['sesame2']]);
        self::assertSame('<gone> sesame3', new Learned(4, $learning)->redactor()->text('sesame2 sesame3'));
    }

    public function testWhatARedactorTookIsEachSecretItFound(): void
    {
        $taken = new Redactor(new Rules(known: ['DOOR' => self::KNOWN]))->taken('open with opensesame');

        self::assertSame([self::KNOWN], array_map(static fn(Secret $secret): string => $secret->expose(), $taken));
    }

    public function testAValueKeepsWhatIsNoCredential(): void
    {
        $redactor = new Redactor(new Rules(keys: Keys::none()->named('pin')));

        self::assertSame(
            ['pin' => '[REDACTED]', 'count' => 42, 'note' => 'plain'],
            $redactor->value(['pin' => '8231', 'count' => 42, 'note' => 'plain']),
        );
    }

    public function testAStreamAnswersWhatNoLaterPieceCanChange(): void
    {
        $stream = new Redactor(new Rules(known: ['DOOR' => self::KNOWN]))->stream();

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
            new Redactor(new Rules(known: ['DOOR' => self::KNOWN])),
            'it is opensesame',
        ));
    }

    public function testALearnedValueRetainedForNoLengthOfTimeIsAValueError(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('the seconds are no duration');
        new Learned(4)->retained(NAN);
    }

    public function testALearnedValueHeldForLessThanNoTimeIsAValueError(): void
    {
        foreach ([
            'margin' => static fn(): Learned => new Learned(4)->margin(-0.5),
            'retained' => static fn(): Learned => new Learned(4)->retained(-0.5),
        ] as $setting => $set) {
            try {
                $set();
            } catch (ValueError $refused) {
                self::assertStringStartsWith('the seconds are no duration', $refused->getMessage(), $setting);
                continue;
            }
            self::fail("{$setting} takes a length of time below none");
        }
    }

    public function testAnUnmadeRuleSaysWhichKind(): void
    {
        try {
            new Redactor(new Rules(shapes: [new Shape('broken', '(')]));
            self::fail('the rule was made');
        } catch (InvalidRule $refused) {
            self::assertSame('pattern', $refused->reason);
        }
    }

    public function testAValueIsSpelledEachWayItIsWritten(): void
    {
        self::assertSame('c2VzYW1l', Spelling::of('base64', 'sesame'));
        self::assertContains('SESAME', Spelling::spellings('sesame', true));
    }

    public function testASpellingThereIsNotIsRefusedWithTheOneItMostLikelyMeant(): void
    {
        foreach (['base46' => '; did you mean base64?', 'nothing like one' => ''] as $name => $meant) {
            $refused = Printing::thrown(static fn(): mixed => Spelling::of($name, 'sesame'));
            self::assertSame(
                [ValueError::class, "there is no spelling {$name}{$meant}"],
                [$refused::class, $refused->getMessage()],
            );
        }
    }

    public function testANameOfASecretIsWordsOfCapitalsAndDigitsWithinTheCratesBounds(): void
    {
        $tables = Tables::of('redact');

        self::assertSame(
            [$tables['MOST_BYTES'] ?? null, $tables['MOST_WORD_BYTES'] ?? null],
            [Reference::MOST_BYTES, Reference::MOST_WORD_BYTES],
        );
        self::assertTrue(Reference::is('SERVER_TOKEN'));
        self::assertFalse(Reference::is('server_token'));
        self::assertFalse(Reference::is("SERVER_TOKEN\xFF"));
    }

    public function testKeysSayOfANameAloneWhetherItIsOneOfThem(): void
    {
        $keys = Keys::credentials()->ending('_pin');

        self::assertTrue($keys->holds('DB_PASSWORD'));
        self::assertTrue($keys->holds('door-pin'));
        self::assertFalse($keys->holds('max_tokens'));
        self::assertFalse(Keys::none()->holds('password'));
    }

    public function testValuesThatDifferOnlyInWhatIsDrawnAreAlike(): void
    {
        $alike = new Alike(true, [32], true);

        self::assertNull($alike->difference(['id' => '0b5f9d5e-4f4b-4c1e-9a3e-2b7e1c6d8f10'], [
            'id' => '1c6e0e6f-5a5c-4d2f-8b4f-3c8f2d7e9a21',
        ]));
        self::assertSame(['/n'], $alike->difference(['n' => 1], ['n' => 2])?->pointers);
    }

    public function testADifferenceSaysWhereEachPointerIsAndNeverWhat(): void
    {
        $difference = new Alike(false, [], false)->difference(
            ['doc' => '{"secret": "a"}'],
            ['doc' => '{"secret": "b"}'],
        );

        self::assertNotNull($difference);
        self::assertSame(['/doc', '/secret'], $difference->pointers);
        self::assertSame('/doc', $difference->pointer);
        self::assertSame('the values differ at "/doc", in the JSON it holds at "/secret"', (string) $difference);
        $whole = new Alike(false, [], false)->difference(1, 2);
        self::assertNotNull($whole);
        self::assertSame(['', 'the values differ at ""'], [$whole->pointer, (string) $whole]);
    }

    public function testADifferenceWithholdsAKeyThatWouldBeRedacted(): void
    {
        $token = 'sk_live_' . 'n0tAr3alOne4uN0tAr3alOne4u';
        $difference = new Alike(false, [], false)->difference(
            [$token => ['a/b' => 1], 'doc' => '{}'],
            [$token => ['a/b' => 2], 'doc' => '{}'],
        );

        self::assertNotNull($difference);
        self::assertSame(['/[REDACTED]/a~1b'], $difference->pointers);
        self::assertSame('/[REDACTED]/a~1b', $difference->pointer);
        self::assertSame('the values differ at "/[REDACTED]/a~1b"', (string) $difference);
    }

    public function testLearnedValuesTakeTheCratesBounds(): void
    {
        $tables = Tables::of('redact');

        self::assertSame(
            [$tables['MARGIN_SECONDS'] ?? null, $tables['RETAINED_SECONDS'] ?? null, $tables['MANY_VALUES'] ?? null],
            [Learned::MARGIN, Learned::RETAINED, Learned::MANY_VALUES],
        );
        self::assertSame(Learned::MANY_VALUES, new Learned(8)->many());
    }

    public function testAValueLearnedIsRemovedByEveryRedactorAndGateHandedOutFromThen(): void
    {
        $learned = new Learned(8, new Rules(marker: '<gone>', known: ['DOOR' => self::KNOWN]));
        self::assertSame('<gone> hunter22', $learned->redactor()->text('opensesame hunter22'));

        $learned->keep(new Secret('hunter22', 'PIN'));
        $learned->keep(Secret::of('short'));

        $report = new Report();
        self::assertSame('<gone> <gone> short', $learned->redactor()->text('opensesame hunter22 short', $report));
        self::assertSame(['known:DOOR' => 1, 'known:PIN' => 1], $report->toArray());
        self::assertSame(['marker' => '<gone>'], $learned->redactor()->__debugInfo());
        $gate = $learned->gate();
        self::assertSame([true, false], [$gate->finds('it is hunter22'), $gate->finds('it is short')]);
        self::assertSame(['shortest' => 8, 'many' => 4096, 'timed' => true], $learned->__debugInfo());
    }

    public function testEachSettingAnswersTheSameValues(): void
    {
        $learned = new Learned(4);

        self::assertSame($learned, $learned->timed(Moving::at('2026-01-01T00:00:00Z')));
        self::assertSame($learned, $learned->margin(60));
        self::assertSame($learned, $learned->retained(1.5));
        self::assertSame($learned, $learned->crowdedPast(2));
        self::assertSame($learned, $learned->spelled());
        self::assertSame(['shortest' => 4, 'many' => 2, 'timed' => true], $learned->__debugInfo());
        $learned->keep(Secret::of('a b c'));
        self::assertSame('[REDACTED] [REDACTED]', $learned->redactor()->text('a b c a%20b%20c'));
    }

    public function testASettingIsRefusedOnceAValueIsLearned(): void
    {
        foreach ([
            static fn(Learned $learned): mixed => $learned->timed(Moving::at('2026-01-01T00:00:00Z')),
            static fn(Learned $learned): mixed => $learned->forGood(),
            static fn(Learned $learned): mixed => $learned->margin(60),
            static fn(Learned $learned): mixed => $learned->retained(60),
            static fn(Learned $learned): mixed => $learned->crowdedPast(2),
            static fn(Learned $learned): mixed => $learned->spelled(),
        ] as $at => $set) {
            $learned = new Learned(4);
            // What only says how it is made settles nothing.
            self::assertSame(4096, $learned->many());
            $learned->__debugInfo();
            self::assertSame($learned, $set($learned));
            $before = $learned->__debugInfo();
            $learned->keep(Secret::of('hunter2'));
            try {
                $set($learned);
                self::fail("setting {$at} was taken");
            } catch (ValueError $error) {
                self::assertSame('how the values are held is set before the first is learned', $error->getMessage());
            }
            self::assertSame($before, $learned->__debugInfo());
            self::assertSame('[REDACTED]', $learned->redactor()->text('hunter2'));
        }
    }

    public function testPastManyItIsSaidOnce(): void
    {
        $learned = new Learned(4)->crowdedPast(2);
        $learned->sent(SecretText::empty()->and('Bearer ')->andSecret(Secret::of('first-token')));
        $learned->keep(Secret::of('second-token'));
        self::assertNull($learned->crowded());

        $learned->keep(Secret::of('third-token'));

        self::assertSame([3, null], [$learned->crowded(), $learned->crowded()]);
        self::assertSame(2, $learned->many());
    }

    public function testAValueIsLetGoByTheClockOnceItCanNoLongerBeValid(): void
    {
        $clock = Moving::at('2026-01-01T00:00:00Z');
        $learned = new Learned(4)->timed($clock)->margin(60)->retained(120);
        $learned->keepUntil(Secret::of('until-noon'), new DateTimeImmutable('2026-01-01T00:00:00Z'));
        $learned->keep(Secret::of('carried')->withExpires(new DateTimeImmutable('2026-01-01T00:02:00Z')));
        $learned->sent(SecretText::empty()->andSecret(Secret::of('only-sent')));
        $line = 'until-noon carried only-sent';

        $clock->move('2026-01-01T00:01:00Z');
        self::assertSame('[REDACTED] [REDACTED] [REDACTED]', $learned->redactor()->text($line));
        $clock->move('2026-01-01T00:02:01Z');
        self::assertSame('until-noon [REDACTED] only-sent', $learned->redactor()->text($line));
        $clock->move('2026-01-01T00:03:01Z');
        self::assertSame($line, $learned->redactor()->text($line));
    }

    public function testHeldForGoodNothingIsLetGo(): void
    {
        $learned = new Learned(4);
        self::assertSame($learned, $learned->forGood());
        $learned->keepUntil(Secret::of('long-gone'), new DateTimeImmutable('1970-01-01T00:00:00Z'));

        self::assertSame('[REDACTED]', $learned->redactor()->text('long-gone'));
        self::assertSame(['shortest' => 4, 'many' => 4096, 'timed' => false], $learned->__debugInfo());
    }

    public function testAValueIsLetGoByPhpsClockByDefault(): void
    {
        $learned = new Learned(4);
        $learned->keepUntil(Secret::of('long-gone'), new DateTimeImmutable('1970-01-01T00:00:00Z'));

        self::assertSame('long-gone', $learned->redactor()->text('long-gone'));
    }

    public function testAClockGivenAfterItWasHeldForGoodTellsTheTimeAgain(): void
    {
        $clock = Moving::at('1970-01-01T00:00:00Z');
        $learned = new Learned(4)->margin(0)->forGood()->timed($clock);
        $learned->keepUntil(Secret::of('until-then'), new DateTimeImmutable('1970-01-01T00:00:00Z'));
        $clock->move('1970-01-01T00:00:01Z');

        self::assertSame('until-then', $learned->redactor()->text('until-then'));
    }

    public function testWhatIsNoSettingIsRefusedInTheEnginesWords(): void
    {
        foreach ([
            'the shortest value is 0' => static fn(): mixed => new Learned(0),
            'how many are many is 0' => static fn(): mixed => new Learned(8)->crowdedPast(-1),
            'the key markers are drawn with is shorter than 32 bytes'
                => static fn(): mixed => new Learned(8, new Rules()->withMarkerKey('short')),
        ] as $message => $refused) {
            try {
                $refused();
                self::fail("{$message} was taken");
            } catch (ValueError $error) {
                self::assertSame($message, $error->getMessage());
            }
        }
        $this->expectException(ValueError::class);
        new Learned(8)->margin(INF);
    }

    public function testAClockThatIsNoneIsRefusedWhenItIsHandedOver(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a Lunarlight\Clock\Clock or a Psr\Clock\ClockInterface was expected');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        new Learned(8)->timed(new stdClass());
    }

    public function testAValueAnsweredSharesNoReferenceWithTheOneHanded(): void
    {
        $held = json_decode('{"n": 1, "flag": true}', flags: JSON_THROW_ON_ERROR);
        self::assertInstanceOf(stdClass::class, $held);
        $answered = new Redactor()->value(['n' => &$held->n, 'flag' => &$held->flag]);
        self::assertSame(['n' => 1, 'flag' => true], $answered);
        $answered['n'] = 2;
        $answered['flag'] = false;
        self::assertSame(['n' => 1, 'flag' => true], get_object_vars($held));
    }

    public function testASecretThatIsNoTextIsRefused(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage("a secret is not UTF-8, which the engine's rules cannot look for");
        new Learned(8)->keep(Secret::of("\xFF\xFE"));
    }
}
