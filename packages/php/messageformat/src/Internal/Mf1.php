<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * Reading MF1, as ICU reads it.
 *
 * What it asks for is written in the tree as the functions of MF2 that do it, so nothing after
 * this has to know which of the two it was.
 *
 * @internal
 */
final class Mf1
{
    /** How many messages within each other are read. */
    public const int MOST_DEPTH = 32;

    private function __construct(private readonly Reader $reader) {}

    /**
     * Reads what a message says.
     *
     * @return array{list<Text|Expression|Markup|Select>, list<Mistake>} what it says, and what is wrong with it
     */
    public static function parse(#[SensitiveParameter] string $text): array
    {
        $mf1 = new self(new Reader($text));
        $pattern = $mf1->message(0, null);

        return [$pattern, $mf1->reader->errors];
    }

    /** Whether it may be in the name of an argument, a type or a case, which has no punctuation but `_`. */
    private static function inWord(int $point): bool
    {
        return Chars::inName($point) && $point !== 0x2B && $point !== 0x2D && $point !== 0x2E;
    }

    private static function isBlank(int $point): bool
    {
        return Chars::isWhitespace($point) || $point === 0x200E || $point === 0x200F;
    }

    /** What formats a value of this type in this style. */
    private static function formatted(
        string $kind,
        #[SensitiveParameter]
        string $style,
        int $start,
        int $end,
    ): Annotation {
        [$name, $options] = match ("{$kind},{$style}") {
            'number,' => ['number', []],
            'number,integer' => ['integer', []],
            'number,percent' => ['percent', []],
            'date,', 'date,medium' => ['date', []],
            'date,short' => ['date', ['length' => 'short']],
            'date,long' => ['date', ['length' => 'long']],
            'date,full' => ['date', ['fields' => 'year-month-day-weekday', 'length' => 'long']],
            'time,', 'time,medium' => ['time', ['precision' => 'second']],
            'time,short' => ['time', []],
            default => ["icu:{$kind}", ['style' => $style]],
        };

        return self::annotation($name, $options, $start, $end);
    }

    /** @param array<string, string> $options */
    private static function annotation(
        string $name,
        #[SensitiveParameter]
        array $options,
        int $start,
        int $end,
    ): Annotation {
        $settings = [];
        foreach ($options as $option => $value) {
            $settings[] = new Setting($option, new Operand($value, false), $start, $end);
        }

        return new Annotation($name, $settings);
    }

    private static function expression(string $name, ?Annotation $function, int $start, int $end): Expression
    {
        return new Expression(new Operand($name, true), $function, [], $start, $end);
    }

    /**
     * What the variants of an argument are chosen by: with an offset there are two, the value
     * itself for `=1` and the value less the offset for a category. And what `#` is in the
     * variants of a plural.
     *
     * @return array{list<Expression>, ?Expression}
     */
    private static function cases(string $name, string $kind, int $offset, int $start, int $end): array
    {
        $ordinal = $kind === 'selectordinal' ? ['select' => 'ordinal'] : [];
        if ($kind === 'select') {
            return [[self::by($name, 'string', [], $start, $end)], null];
        }
        $plain = self::by($name, 'number', [], $start, $end);
        if ($offset === 0) {
            return [[self::by($name, 'number', $ordinal, $start, $end)], $plain];
        }
        $subtract = ['subtract' => (string) $offset];

        return [
            [
                self::by($name, 'number', ['select' => 'exact'], $start, $end),
                self::by($name, 'offset', $subtract + $ordinal, $start, $end),
            ],
            self::by($name, 'offset', $subtract, $start, $end),
        ];
    }

    /**
     * The argument `name`, through the function `called` with `options`.
     *
     * @param array<string, string> $options
     */
    private static function by(
        string $name,
        #[SensitiveParameter]
        string $called,
        #[SensitiveParameter]
        array $options,
        int $start,
        int $end,
    ): Expression {
        return self::expression($name, self::annotation($called, $options, $start, $end), $start, $end);
    }

    /**
     * A message within `depth` others. A `hash` is what `#` is in it.
     *
     * @return list<Text|Expression|Markup|Select>
     */
    private function message(int $depth, ?Expression $hash): array
    {
        $reader = $this->reader;
        $pattern = [];
        while (true) {
            $start = $reader->at;
            $text = $this->words($depth, $hash !== null);
            if ($start < $reader->at) {
                $pattern[] = new Text($text, $start, $reader->at);
            }
            $start = $reader->at;
            if ($reader->eat('{')) {
                try {
                    $pattern[] = $this->argument($start, $depth);
                } catch (Mistake $error) {
                    $reader->fail($error);
                    $this->leave();
                }
            } elseif ($hash !== null && $reader->eat('#')) {
                $pattern[] = $hash->at($start, $reader->at);
            } else {
                return $pattern;
            }
        }
    }

    /**
     * Text, to the next character that is not. An apostrophe makes text of the characters after
     * it when the first of them would not be, and is itself text otherwise.
     */
    private function words(int $depth, bool $hash): string
    {
        $reader = $this->reader;
        $isSyntax = static fn(int $next): bool => $next === 0x7B || $next === 0x7D || ($hash && $next === 0x23);
        $quote = static fn(int $next): bool => $next !== 0x27;
        $text = '';
        while (true) {
            $text .= $reader->take(
                static fn(int $next): bool => $next !== 0x27 && (!$isSyntax($next) || ($next === 0x7D && $depth === 0)),
            );
            if (!$reader->eat("'")) {
                return $text;
            }
            $next = $reader->peek();
            if ($next !== null && $isSyntax($next)) {
                $text .= $reader->take($quote);
                while ($reader->eat("''")) {
                    $text .= "'" . $reader->take($quote);
                }
                $reader->eat("'");
            } else {
                $reader->eat("'");
                $text .= "'";
            }
        }
    }

    /** Goes on after the `}` of the argument this is in. */
    private function leave(): void
    {
        $within = 1;
        while ($within > 0) {
            $next = $this->reader->next();
            if ($next === null) {
                return;
            }
            $within += match ($next) {
                0x7B => 1,
                0x7D => -1,
                default => 0,
            };
        }
    }

    /**
     * What is after a `{`, with its `}`.
     *
     * @throws Mistake
     */
    private function argument(int $start, int $depth): Expression|Select
    {
        $reader = $this->reader;
        $name = Nfc::normal($this->word('the name of an argument'));
        if ($reader->eat('}')) {
            return self::expression($name, null, $start, $reader->at);
        }
        $reader->need(',', ', or }');
        $this->blank();
        $named = $reader->at;
        $kind = strtolower($this->word('a type'));
        if (\in_array($kind, ['plural', 'selectordinal', 'select'], true)) {
            $reader->need(',', ', and the cases');

            return $this->select($start, $name, $kind, $depth);
        }
        if ($kind === 'choice') {
            throw Mistake::syntax('plural or select, which replaced choice,', $named, $named + \strlen($kind));
        }
        $style = $reader->eat(',') ? $this->style() : '';
        $reader->need('}', ', or }');

        return self::expression($name, self::formatted($kind, $style, $start, $reader->at), $start, $reader->at);
    }

    /** The style of a type, to the `}` of its argument. It may have braces and quoted text of its own. */
    private function style(): string
    {
        $reader = $this->reader;
        $start = $reader->at;
        $quoted = false;
        $within = 0;
        while (($next = $reader->peek()) !== null) {
            if ($next === 0x27) {
                $quoted = !$quoted;
            } elseif ($next === 0x7B && !$quoted) {
                ++$within;
            } elseif ($next === 0x7D && !$quoted) {
                if ($within === 0) {
                    break;
                }
                --$within;
            }
            $reader->next();
        }

        return Chars::trim(substr($reader->text, $start, $reader->at - $start));
    }

    /**
     * A word, and the white space around it.
     *
     * @throws Mistake
     */
    private function word(#[SensitiveParameter] string $expected): string
    {
        $this->blank();
        $word = $this->reader->take(self::inWord(...));
        if ($word === '') {
            throw $this->reader->expected($expected);
        }
        $this->blank();

        return $word;
    }

    private function blank(): void
    {
        $this->reader->take(self::isBlank(...));
    }

    /** @throws Mistake */
    private function select(int $start, string $name, string $kind, int $depth): Select
    {
        $reader = $this->reader;
        $this->blank();
        $numeric = $kind !== 'select';
        $offset = 0;
        if ($numeric && $reader->eat('offset:')) {
            $this->blank();
            $error = $reader->expected('a number under 100');
            $digits = $reader->take(Chars::isDigit(...));
            if ($digits === '' || \strlen(ltrim($digits, '0')) > 2) {
                throw $error;
            }
            $offset = (int) $digits;
        }
        [$selectors, $hash] = self::cases($name, $kind, $offset, $start, $reader->at);
        $variants = [];
        $this->blank();
        while (!$reader->eat('}')) {
            $variants[] = $this->case(\count($selectors), $hash, $numeric, $depth);
            $this->blank();
        }

        return new Select($selectors, $variants, $start, $reader->at);
    }

    /** @throws Mistake */
    private function case(int $selectors, ?Expression $hash, bool $numeric, int $depth): Variant
    {
        $reader = $this->reader;
        $start = $reader->at;
        $exact = $numeric && $reader->eat('=');
        if ($exact) {
            $error = $reader->expected('a number');
            $number = $reader->take(
                static fn(int $next): bool => Chars::isDigit($next) || $next === 0x2D || $next === 0x2E,
            );
            $key = (Decimal::number($number) ?? throw $error)->shortest();
            $this->blank();
        } else {
            $word = $this->word('a case, or }');
            $key = $word === 'other' ? null : Nfc::normal($word);
        }
        if ($depth === self::MOST_DEPTH) {
            throw new Mistake('too_deep', $start, $reader->at);
        }
        $reader->need('{', 'a message in { and }');
        $pattern = $this->message($depth + 1, $hash);
        $reader->need('}', '}');
        $keys = match (true) {
            $selectors === 1 => [$key],
            $exact => [$key, null],
            default => [null, $key],
        };

        return new Variant($keys, $pattern, $start, $reader->at);
    }
}
