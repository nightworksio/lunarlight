<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArrayObject;
use DateTimeImmutable;
use JsonSerializable;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Shape;
use Lunarlight\Redact\Sighting;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use stdClass;
use TypeError;
use ValueError;

/**
 * The extension's redact classes beyond what the vectors ask: the sets of keys and shapes that
 * ship, a report as an application reads it, an object as JSON writes it, a date and a case kept
 * as they are, what cannot be read, an exception and bytes that are no text among the values,
 * values compared as PHP holds them, and a secret or a shape of another type refused by name.
 */
final class RedactClassesTest extends TestCase
{
    public function testTheKeysOfPrivateContentRemoveTheirValuesAndNoOthers(): void
    {
        $redactor = new Redactor(new Rules('[X]', Keys::privateContent()));
        $private = Tables::of('redact')['PRIVATE_CONTENT'];
        self::assertIsArray($private);
        foreach ($private as $key) {
            self::assertIsString($key);
            self::assertSame([$key => '[X]', 'kept' => 'a'], $redactor->value([$key => 'cv.pdf', 'kept' => 'a']), $key);
        }
    }

    public function testTheStandardShapesAreTheCratesByTheirNamesAndRedactAsTheDefault(): void
    {
        $shapes = Tables::of('redact')['SHAPES'];
        self::assertIsArray($shapes);
        $standard = Shape::standard();
        $names = array_map(static fn(Shape $shape): string => $shape->name, $standard);
        self::assertSame(array_column($shapes, 0), $names);
        $text = "-----BEGIN PRIVATE KEY-----\nAuthorization: Bearer abcdefgh12345678";
        self::assertSame(
            new Redactor(new Rules('[X]'))->text($text),
            new Redactor(new Rules('[X]', null, $standard))->text($text),
        );
    }

    public function testAKnownValueIsWrittenByItsNameWhereTheRedactorIsAskedTo(): void
    {
        $known = ['DB' => 'hunter2', 'VAULT' => ['swordfish'], 'opensesame'];
        $text = 'hunter2 swordfish opensesame';
        self::assertSame(
            '[REDACTED:DB] [REDACTED:VAULT] [REDACTED]',
            new Redactor(new Rules(known: $known, namedKnown: true))->text($text),
        );
        self::assertSame('[REDACTED] [REDACTED] [REDACTED]', new Redactor(new Rules(known: $known))->text($text));
    }

    public function testAKnownValueIsReplacedByATextOfItsOwn(): void
    {
        $rules = new Rules(known: ['DB' => 'hunter2'])->withKnownAs('<user>', ['ANA' => ['ana', 'anna'], 'bob']);

        $redactor = new Redactor($rules);
        self::assertSame('<user> <user> <user> [REDACTED]', $redactor->text('ana anna bob hunter2'));
        self::assertSame(['marker' => '[REDACTED]', 'known' => 4, 'handed' => 0], $rules->__debugInfo());
        try {
            new Redactor($rules->withKnownAs('', ['x']));
            self::fail('an empty text was taken');
        } catch (InvalidRule $refused) {
            self::assertSame('replacement', $refused->reason);
            self::assertSame($refused->getMessage(), InvalidRule::replacement()->getMessage());
        }
    }

    public function testAKnownValueTooShortIsShownAndNamed(): void
    {
        $rules = new Rules(known: ['PIN' => '123', 'DB' => 'hunter2', 'abc', '']);

        $redactor = new Redactor($rules->withShortestKnown(4));
        self::assertSame('123 abc [REDACTED]', $redactor->text('123 abc hunter2'));
        self::assertEqualsCanonicalizing(['PIN', null], $redactor->leftOut());
        self::assertSame([], new Redactor($rules)->leftOut());
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('the shortest known value is of 1 character or more');
        $rules->withShortestKnown(0);
    }

    public function testEachProofOfAShapeIsAskedFor(): void
    {
        $both = new Shape('id', 'id ([0-9a-z]+)', ['[0-9]', '[a-z]']);

        $redactor = new Redactor(new Rules(shapes: [$both]));
        self::assertSame('id 12 id ab id [REDACTED]', $redactor->text('id 12 id ab id a1'));
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a proof is a pattern, or a list of patterns');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        new Shape('id', 'id', [1]);
    }

    public function testANameUnderAReferenceAndAValueHandedAreLeft(): void
    {
        $text = "secret = \"API_TOKEN\"\nAuthorization: Bearer [REDACTED:API_TOKEN]\ntoken=t0ken5ecret5 xt0ken5ecret5";
        self::assertSame(
            "secret = \"API_TOKEN\"\nAuthorization: Bearer [REDACTED:API_TOKEN]\ntoken=t0ken5ecret5 x[REDACTED]",
            new Redactor(new Rules(
                known: ['t0ken5ecret5'],
                references: Keys::none()->named('secret'),
                handed: ['t0ken5ecret5', ''],
            ))->text($text),
        );
        self::assertSame(
            "secret = \"[REDACTED]\"\nAuthorization: [REDACTED]\ntoken=[REDACTED] x[REDACTED]",
            new Redactor(new Rules(known: ['t0ken5ecret5']))->text($text),
        );
    }

    public function testAMarkerIsDrawnFromItsValueWhereTheRulesHaveAKey(): void
    {
        $rules = new Rules();
        $redactor = new Redactor($rules->withMarkerKey('a key for tests, and for no log!!'));
        self::assertSame('password=[REDACTED:~d1c32dd6]', $redactor->text('password=hunter2'));
        self::assertSame('password=[REDACTED]', new Redactor($rules)->text('password=hunter2'));
        $report = new Report();
        $value = [
            'password' => 'hunter2',
            'note' => 'hunter2',
            'secret' => 1234,
            'token' => ['hunter2'],
            // Bytes that are no text are no text to draw from.
            'client_secret' => "\xFF",
        ];
        $drawn = [
            'password' => '[REDACTED:~d1c32dd6]',
            'note' => 'hunter2',
            'secret' => '[REDACTED]',
            'token' => '[REDACTED]',
            'client_secret' => '[REDACTED]',
        ];
        self::assertSame($drawn, $redactor->value($value, $report));
        self::assertCount(4, $report);
        $again = new Report();
        self::assertSame($drawn, $redactor->value($drawn, $again));
        self::assertCount(0, $again);
    }

    public function testAScanSaysWhichRuleFoundASecretAndWhere(): void
    {
        $redactor = new Redactor(new Rules(known: ['DB' => 'hunter2']));
        $places = array_map(
            static fn(Sighting $found): array => [$found->rule, $found->offset, $found->line],
            $redactor->scan("\xFF hunter2\nand password=swordfish [REDACTED]"),
        );
        // The byte that is no text is read as the three of U+FFFD.
        self::assertSame([['known:DB', 4, 1], ['key:password', 25, 2]], $places);
        self::assertSame([], $redactor->scan('an ordinary line'));
    }

    public function testAReportCountsEachRuleAndAllOfThem(): void
    {
        $report = new Report();
        self::assertSame([0, 0, []], [$report->count(), \count($report), $report->toArray()]);
        $redactor = new Redactor(new Rules('[X]', known: ['DB' => 'hunter2']));
        $redactor->value(['said' => 'hunter2 hunter2', 'password' => 'x'], $report);
        $fired = $report->toArray();
        self::assertSame(['key:password' => 1, 'known:DB' => 2], $fired);
        // @phpstan-ignore phpunit.assertCount (the method itself is what is held)
        self::assertSame(array_sum($fired), $report->count());
        self::assertCount(array_sum($fired), $report);
        self::assertSame(2, $report->count('known:DB'));
        self::assertSame(0, $report->count('nobody'));
    }

    public function testAnObjectIsWhatJsonWritesOfIt(): void
    {
        $redactor = new Redactor();
        $object = new class implements JsonSerializable {
            public function jsonSerialize(): mixed
            {
                return ['token' => 1, 'empty' => new stdClass(), 'part' => 1.0, 'bytes' => "\xFF"];
            }
        };
        self::assertEquals(
            (object) ['token' => '[REDACTED]', 'empty' => new stdClass(), 'part' => 1.0, 'bytes' => "\u{FFFD}"],
            $redactor->value($object),
        );
        $knowing = new Redactor(new Rules(known: ['b']));
        self::assertSame('a [REDACTED]', $knowing->value(new class implements JsonSerializable {
            public function jsonSerialize(): string
            {
                return 'a b';
            }
        }));
        $object = new ArrayObject(['password' => 'x']);
        self::assertEquals((object) ['password' => '[REDACTED]'], $redactor->value($object));
        self::assertSame(7, $redactor->value(new class implements JsonSerializable {
            public function jsonSerialize(): int
            {
                return 7;
            }
        }));
        $date = new DateTimeImmutable();
        self::assertSame([$date, Suit::Hearts], $redactor->value([$date, Suit::Hearts]));
    }

    public function testWhatCannotBeReadIsRemoved(): void
    {
        $redactor = new Redactor();
        $report = new Report();
        $cycle = new stdClass();
        $cycle->self = $cycle;
        $broken = new class implements JsonSerializable {
            public function jsonSerialize(): never
            {
                throw new RuntimeException('no');
            }
        };
        self::assertSame(
            ['[REDACTED]', '[REDACTED]', '[REDACTED]'],
            $redactor->value([$cycle, $broken, STDERR], $report),
        );
        self::assertSame(['overlong' => 3], $report->toArray());
    }

    public function testAMapIsReadAsDeepAsAnObject(): void
    {
        $redactor = new Redactor();
        foreach ([256 => 'password=[REDACTED]', 257 => '[REDACTED]'] as $levels => $bottom) {
            $value = 'password=hunter2';
            for ($level = 0; $level < $levels; $level++) {
                $value = ['a' => $value];
            }
            $report = new Report();
            $answer = $redactor->value($value, $report);
            $kept = 0;
            while (\is_array($answer) && array_keys($answer) === ['a']) {
                ++$kept;
                $answer = $answer['a'];
            }
            self::assertSame([256, $bottom], [$kept, $answer], "{$levels} levels");
            self::assertSame(
                $levels === 256 ? ['key:password' => 1] : ['overlong' => 1],
                $report->toArray(),
                "{$levels} levels",
            );
        }
    }

    public function testTheLongestLineReadWholeIsTheCrates(): void
    {
        self::assertSame(Tables::of('redact')['LONGEST_LINE'], Redactor::LONGEST_LINE);
    }

    public function testAnExceptionKeepsWhatIsSafeOfIt(): void
    {
        $thrown = (static fn(string $argument): RuntimeException => new RuntimeException(
            'login failed, password=hunter2',
            previous: new RuntimeException('first'),
        ))('hunter3');
        $line = $thrown->getLine();
        $described = new Redactor()->value(['exception' => $thrown]);
        self::assertIsArray($described);
        $described = $described['exception'];
        self::assertIsArray($described);
        self::assertSame(['class', 'message', 'at', 'trace', 'previous'], array_keys($described));
        self::assertSame(RuntimeException::class, $described['class']);
        self::assertSame('login failed, password=[REDACTED]', $described['message']);
        self::assertSame(__FILE__ . ":{$line}", $described['at']);
        self::assertIsArray($described['trace']);
        self::assertCount(\count($thrown->getTrace()), $described['trace']);
        self::assertContains(__FILE__ . ':' . ($thrown->getTrace()[0]['line'] ?? ''), $described['trace']);
        self::assertStringNotContainsString('hunter', print_r($described, true));
        self::assertIsArray($described['previous']);
        self::assertSame(['class', 'message', 'at', 'trace'], array_keys($described['previous']));
    }

    /**
     * A list, a date and bytes that are no text are no result of a test and no name of a secret, so a
     * key removes them as the engine removes a list, and a name that is no text is counted once.
     */
    public function testAKeyRemovesWhatIsNoScalarAsTheEngineRemovesAList(): void
    {
        $redactor = new Redactor(new Rules('[X]', known: ['hunter2']));
        $report = new Report();
        self::assertSame(
            ['pass' => '[X]', 'password' => '[X]', 'token' => '[X]', "\xFF [X]" => [['said' => '[X]'], 1.5]],
            $redactor->value([
                'pass' => [12],
                'password' => "\xFF",
                'token' => new DateTimeImmutable(),
                "\xFF hunter2" => [['said' => 'hunter2'], 1.5],
            ], $report),
        );
        self::assertSame(['key:pass' => 1, 'key:password' => 1, 'key:token' => 1, 'known' => 2], $report->toArray());
    }

    public function testBytesThatAreNoTextAreRedactedAsBytesAndCounted(): void
    {
        $report = new Report();
        $redacted = new Redactor(new Rules('[X]', known: ['hunter2']))->value(['said' => "\xFF hunter2"], $report);
        self::assertSame(['said' => "\xFF [X]"], $redacted);
        self::assertSame(1, $report->count('known'));
    }

    public function testWhatIsTakenIsReadAsTextAndAMarkerThatWasThereIsNoneOfIt(): void
    {
        $redactor = new Redactor(new Rules('[X]', known: ['hunter2', "h\u{FFFD}2"]));
        $taken = $redactor->taken("[X] hunter2 h\xFF2");
        $exposed = array_map(static fn(Secret $secret): string => $secret->expose(), $taken);
        self::assertSame(['hunter2', "h\u{FFFD}2"], $exposed);
        self::assertSame([null, null], array_map(static fn(Secret $secret): ?string => $secret->name, $taken));
        self::assertSame('["[REDACTED]","[REDACTED]"]', json_encode($taken));
        self::assertStringNotContainsString('hunter2', print_r($taken, true) . var_export($taken, true));
        self::assertSame([], $redactor->taken('an ordinary line'));
    }

    public function testValuesAreComparedAsPhpHoldsThemAndNoDeeperThanTheEngineReads(): void
    {
        $alike = new Alike(false, [], false);
        self::assertNull($alike->difference(['a' => [1, 2]], ['a' => [1, 2]]));
        self::assertSame([''], $alike->difference([], new stdClass())?->pointers, 'an empty list is no object');
        self::assertSame(['/a'], $alike->difference(['a' => 1], ['a' => 2])?->pointers);
        $deepest = 1;
        for ($level = 0; $level < 127; $level++) {
            $deepest = [$deepest];
        }
        self::assertNull($alike->difference($deepest, $deepest));
        $deeper = 'the value is nested deeper than the engine reads';
        $unreadable = 'the value is no JSON the engine reads';
        foreach ([
            'a value deeper than the engine reads' => [[$deepest], $deeper],
            'a name that is not UTF-8' => [["\xFF" => 1], $unreadable],
            'an object of a class of its own' => [[new ArrayObject()], $unreadable],
        ] as $what => [$unread, $message]) {
            try {
                $alike->difference($unread, $unread);
                self::fail("{$what} was compared");
            } catch (TypeError $refused) {
                self::assertSame($message, $refused->getMessage(), $what);
            }
        }
    }

    public function testASecretOrAShapeOfAnotherTypeIsRefusedByName(): void
    {
        foreach ([
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            "a secret is not UTF-8, which the engine's rules cannot look for" => static fn(): Gate => new Gate([1]),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a shape was expected' => static fn(): Redactor => new Redactor(new Rules(shapes: [Keys::none()])),
            "a value handed is not UTF-8, which the engine's rules cannot look for"
                => static fn(): Redactor => new Redactor(new Rules(handed: ["\xFF"])),
        ] as $message => $refused) {
            try {
                $refused();
                self::fail("{$message}, and it was taken");
            } catch (TypeError $error) {
                self::assertSame($message, $error->getMessage());
            }
        }
    }
}

/** A case of an enum, which a value keeps as it is. */
enum Suit
{
    case Hearts;
}
