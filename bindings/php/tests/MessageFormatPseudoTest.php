<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Pseudo;
use Lunarlight\MessageFormat\PseudoRefused;
use Lunarlight\MessageFormat\Unreadable;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;
use TypeError;
use ValueError;

/**
 * A message written as a pseudo-localised one beyond what the vectors ask: the bounds and the
 * presets held to the crate's, each bound at and past it, and each refusal by its class, its kind
 * and its words.
 */
final class MessageFormatPseudoTest extends TestCase
{
    public function testTheBoundsAreTheCratesOwn(): void
    {
        $tables = Tables::of('messageformat');
        $bounds = ['PSEUDO_MOST_SHARE' => 'MOST_SHARE', 'PSEUDO_MOST_BRACKET_BYTES' => 'MOST_BRACKET_BYTES'];
        foreach ($bounds as $name => $constant) {
            self::assertArrayHasKey($name, $tables);
            self::assertSame($tables[$name], new ReflectionClassConstant(Pseudo::class, $constant)->getValue(), $name);
        }
    }

    public function testAPresetIsTheOptionsTheCrateGivesIt(): void
    {
        $presets = Tables::of('messageformat')['PSEUDO_PRESETS'] ?? null;
        self::assertIsArray($presets);
        self::assertSame(['accented', 'bracketed', 'expanded'], array_keys($presets));
        foreach ($presets as $name => $options) {
            self::assertIsArray($options);
            $accents = $options['accents'] ?? null;
            $share = $options['share'] ?? null;
            $open = $options['open'] ?? null;
            $close = $options['close'] ?? null;
            self::assertIsBool($accents);
            self::assertIsInt($share);
            self::assertIsString($open);
            self::assertIsString($close);
            $own = new Pseudo($accents, $share, $open, $close);
            foreach (['Hello {$name}!', '{{}}', ''] as $text) {
                self::assertSame($own->write($text), Pseudo::preset($name)->write($text), $name);
            }
        }
    }

    public function testAMessageIsWrittenInTheSyntaxItIsReadIn(): void
    {
        $expanded = Pseudo::preset('expanded');

        self::assertSame('[Ĥéļļö~~ {name}!~]', $expanded->write('Hello {name}!', 'mf1'));
        self::assertSame('[Ĥéļļö,~~~ {$name}!~]', $expanded->write('Hello, {$name}!'));
        self::assertSame('Ĥí', Pseudo::preset('accented')->write('Hi'));
        self::assertSame('[Hi]', Pseudo::preset('bracketed')->write('Hi', 'mf2'));
        self::assertSame('(ab~~~~)', new Pseudo(false, 200, '(', ')')->write('ab', 'mf1'));
        self::assertSame('áƀ', new Pseudo(true, 0, '', '')->write('ab'));
        $longest = str_repeat('é', 8);
        self::assertSame($longest . 'a' . $longest, new Pseudo(false, 0, $longest, $longest)->write('a'));
    }

    public function testAPlainMessageOfLaravelIsWrittenByItsSegments(): void
    {
        $expanded = Pseudo::preset('expanded');

        self::assertSame(
            '{0} [Ñöñé~~]|[1,*] [Šöɱé~~ :n]',
            $expanded->laravel('{0} None|[1,*] Some :n'),
        );
        self::assertSame('[Ĥí~ :Name]', $expanded->laravel('Hi :Name'));
        // What no syntax of a message reads is a text of Laravel.
        self::assertSame('[{á~]', $expanded->laravel('{a'));
        self::assertSame('5', Pseudo::preset('bracketed')->laravel('5'));
        self::assertSame('[5 a]', Pseudo::preset('bracketed')->laravel('5 a'));
    }

    public function testATextIsWrittenAroundWhatItKeeps(): void
    {
        $expanded = Pseudo::preset('expanded');
        $text = 'Hé {{name}}, {{day}}!';
        preg_match_all('/\{\{\w+\}\}/', $text, $found, \PREG_OFFSET_CAPTURE);
        $keep = array_map(static fn(array $one): array => [$one[1], $one[1] + \strlen($one[0])], $found[0]);

        self::assertSame('[Ĥé {{name}}, {{day}}!~~]', $expanded->keeping($text, $keep));
        self::assertSame('[á~]', $expanded->keeping('a', []));
        // What `array_filter` leaves is a list too.
        self::assertSame('[á~%s]', $expanded->keeping('a%s', [2 => [1, 3]]));
        foreach ([[[2, 1]], [[0, 5]], [[-1, 1]], [[0, 1], [0, 1]]] as $misplaced) {
            try {
                $expanded->keeping('ab', $misplaced);
                self::fail('the text was written');
            } catch (PseudoRefused $refused) {
                self::assertSame(
                    [
                        'keep_out_of_place',
                        'the ranges to keep are in order, within the text and between its characters',
                    ],
                    [$refused->reason, $refused->getMessage()],
                );
            }
        }
    }

    public function testAMessageIsWrittenAroundWhatItKeepsInItsTexts(): void
    {
        $expanded = Pseudo::preset('expanded');

        self::assertSame('[Ĥí~ &amp; {name}]', $expanded->writeKeeping('Hi &amp; {name}', [[3, 8]], 'mf1'));
        self::assertSame('[á \\{x\\} ƀ~]', $expanded->writeKeeping('a \\{x\\} b', [[2, 7]]));
        self::assertSame($expanded->write('a'), $expanded->writeKeeping('a', []));
        self::assertSame('[Ĥí %s,~~ :name]', $expanded->laravelKeeping('Hi %s, :name', [[3, 5]]));
        self::assertSame($expanded->laravel('a'), $expanded->laravelKeeping('a', []));
        foreach ([[[2, 1]], [[0, 5]], [[-1, 1]], [[0, 1], [0, 1]]] as $misplaced) {
            foreach ([
                static fn(): string => $expanded->writeKeeping('ab', $misplaced),
                static fn(): string => $expanded->laravelKeeping('ab', $misplaced),
            ] as $written) {
                try {
                    $written();
                    self::fail('the message was written');
                } catch (PseudoRefused $refused) {
                    self::assertSame('keep_out_of_place', $refused->reason);
                }
            }
        }
        // A message is read before its ranges are looked at.
        try {
            $expanded->writeKeeping('{', [[-1, 1]], 'mf1');
            self::fail('the message was written');
        } catch (Unreadable $unread) {
            self::assertSame('syntax_error', $unread->errors[0]['kind']);
        }
        foreach ([[1], [['0', 1]]] as $keep) {
            foreach ([
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): string => $expanded->writeKeeping('ab', $keep),
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): string => $expanded->laravelKeeping('ab', $keep),
            ] as $written) {
                try {
                    $written();
                    self::fail('the list was taken');
                } catch (TypeError $refused) {
                    self::assertSame('a list of pairs of whole numbers was expected', $refused->getMessage());
                }
            }
        }
    }

    public function testWhatIsNoListOfPairsIsATypeError(): void
    {
        $lists = [[1], [[0]], [[0, 1, 2]], [['0', 1]], [[0, 1.0]], [['start' => 0, 'end' => 1]], ['a' => [0, 1]]];
        foreach ($lists as $keep) {
            try {
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                Pseudo::preset('expanded')->keeping('ab', $keep);
                self::fail('the list was taken');
            } catch (TypeError $refused) {
                self::assertSame('a list of pairs of whole numbers was expected', $refused->getMessage());
            }
        }
    }

    /** @return iterable<string, array{int, string, string, string, string}> */
    public static function optionsPastTheirBounds(): iterable
    {
        $share = 'the text is lengthened by 200 in 100 at most';
        $long = 'a bracket is 16 bytes at most';
        $character = 'a bracket holds no control character and none of {}#\'\\|.<>:';
        yield 'a share past the most' => [201, '', '', 'share_out_of_bounds', $share];
        yield 'a share below none' => [-1, '', '', 'share_out_of_bounds', $share];
        yield 'a share past every bound' => [\PHP_INT_MAX, '{', '', 'share_out_of_bounds', $share];
        yield 'an opening bracket too long' => [0, str_repeat('x', 17), '', 'bracket_too_long', $long];
        yield 'a closing bracket too long' => [0, '', str_repeat('é', 8) . 'x', 'bracket_too_long', $long];
        yield 'an opening bracket of syntax' => [0, '<{', '', 'bracket_character', $character];
        yield 'a closing bracket of a control' => [0, '', "\0", 'bracket_character', $character];
    }

    #[DataProvider('optionsPastTheirBounds')]
    public function testOptionsPastTheirBoundsAreRefusedByTheirKind(
        int $share,
        string $open,
        string $close,
        string $kind,
        string $said,
    ): void {
        try {
            new Pseudo(true, $share, $open, $close);
            self::fail('the options were taken');
        } catch (PseudoRefused $refused) {
            self::assertSame([$kind, $said], [$refused->reason, $refused->getMessage()]);
            self::assertContains("messageformat.pseudo.{$kind}", Said::ids($refused->said()));
        }
    }

    public function testAPresetOrASyntaxThereIsNotIsAValueError(): void
    {
        try {
            Pseudo::preset('loud');
            self::fail('the preset was taken');
        } catch (ValueError $refused) {
            self::assertSame('loud is no preset', $refused->getMessage());
        }
        try {
            Pseudo::preset('accented')->write('{', 'mf3');
            self::fail('the syntax was taken');
        } catch (ValueError $refused) {
            self::assertSame('mf3 is no syntax; it is mf1 or mf2', $refused->getMessage());
        }
    }

    public function testAMessageThatCannotBeReadIsTheUnreadableItIsWhereItIsParsed(): void
    {
        foreach ([['{a {b} c} {} {d', 'mf1'], ['.match $a * {{}}', 'mf2']] as [$text, $syntax]) {
            try {
                Message::parse($text, $syntax);
                self::fail('the message was read');
            } catch (Unreadable $unread) {
                $parsed = [$unread->getMessage(), $unread->errors];
            }
            try {
                Pseudo::preset('expanded')->write($text, $syntax);
                self::fail('the message was written');
            } catch (Unreadable $unread) {
                self::assertSame($parsed, [$unread->getMessage(), $unread->errors]);
                self::assertNotSame([], $unread->errors);
            }
        }
    }

    public function testWhatWouldBeWrittenTooLongIsRefused(): void
    {
        $tables = Tables::of('messageformat');
        $most = $tables['MESSAGE_MOST_BYTES'] ?? null;
        self::assertIsInt($most);
        $accented = Pseudo::preset('accented');
        // An accented letter is two bytes.
        $half = intdiv($most, 2);

        self::assertSame($most, \strlen($accented->write(str_repeat('a', $half), 'mf1')));
        try {
            $accented->write(str_repeat('a', $half + 1), 'mf1');
            self::fail('the message was written');
        } catch (PseudoRefused $refused) {
            self::assertSame(
                ['pseudo_too_long', "the pseudo-localised message is longer than {$most} bytes"],
                [$refused->reason, $refused->getMessage()],
            );
        }
        self::assertSame($most, \strlen($accented->laravel(str_repeat('a', $half))));
        try {
            $accented->laravel(str_repeat('a', $half + 1));
            self::fail('the message was written');
        } catch (PseudoRefused $refused) {
            self::assertSame('pseudo_too_long', $refused->reason);
        }
    }
}
