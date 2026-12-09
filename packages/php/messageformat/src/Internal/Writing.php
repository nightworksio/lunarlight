<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Locale\Direction;
use Lunarlight\Locale\Tag;
use SensitiveParameter;

/**
 * Writing a message. There is always an answer: what could not be written has its source in
 * the place of it, in braces, and what was wrong is in the errors.
 *
 * A part is text, as a string, or an array with one of `value`, `isolate`, `fallback`, `open`,
 * `close` and `standalone`, and where there are any its `id`, `direction` and `options`, in the
 * order of their names.
 *
 * @internal
 */
final class Writing
{
    /**
     * How many bytes of values are written before the rest are left out. A short message can use a
     * long value very often.
     */
    public const int MOST_BYTES = 1_048_576;

    /**
     * How many times one message calls the application's functions: a call past it is not made,
     * and is an error of its own. No message a translator writes calls them as often, and a host
     * asked each call across a boundary that cannot call back writes the message once for each.
     */
    public const int MOST_CALLS = 64;

    private const string LTR = "\u{2066}";

    private const string RTL = "\u{2067}";

    private const string FIRST_STRONG = "\u{2068}";

    private const string POP = "\u{2069}";

    /** @var array<string, Found> */
    private array $declared = [];

    /** @var array<string, true> the declared variables whose errors are in the answer */
    private array $told = [];

    /** How many bytes the values that were used have together. */
    private int $used = 0;

    /** How many times the application's functions were called. */
    private int $calls = 0;

    /** @var list<string|array<string, mixed>> */
    public array $parts = [];

    /** All the parts together: a markup is no text, and a value there is none of is its source in braces. */
    public string $text = '';

    /** @var list<Mistake> */
    public array $errors = [];

    private readonly bool $rtl;

    /** @param array<string, string|Decimal|list<string>> $arguments the values, by their names in NFC */
    private function __construct(
        private readonly Tag $locale,
        #[SensitiveParameter]
        private readonly array $arguments,
        private readonly ?Bridge $functions,
        private readonly bool $isolate,
    ) {
        $this->rtl = $locale->direction() === Direction::Rtl;
    }

    /**
     * Writes `message` with these values.
     *
     * @param array<string, string|Decimal|list<string>> $arguments the values, by their names in NFC
     * @param ?bool $isolate whether the characters are written that keep a value read in another
     *                       direction from moving the text around it; where it is null they are,
     *                       in MF2 and not in MF1
     */
    public static function format(
        Tree $message,
        Tag $locale,
        #[SensitiveParameter]
        array $arguments,
        ?bool $isolate,
        ?Bridge $functions,
    ): self {
        $writing = new self($locale, $arguments, $functions, $isolate ?? $message->mf2);
        foreach ($message->declarations as $declaration) {
            $writing->declared[$declaration->name] = $writing->resolve($declaration->value);
        }
        $writing->pattern($message->pattern);

        return $writing;
    }

    /** @param list<Text|Expression|Markup|Select> $pattern */
    private function pattern(#[SensitiveParameter] array $pattern): void
    {
        foreach ($pattern as $part) {
            if ($part instanceof Text) {
                $this->parts[] = $part->text;
                $this->text .= $part->text;
            } elseif ($part instanceof Expression) {
                $this->expression($part);
            } elseif ($part instanceof Markup) {
                $this->markup($part);
            } else {
                $variant = $this->choose($this->selectors($part->selectors), $part->variants);
                if ($variant !== null) {
                    $this->pattern($variant->pattern);
                }
            }
        }
    }

    private function expression(Expression $expression): void
    {
        $found = $this->resolve($expression);
        $value = $found->value;
        if ($value !== null && $value->textError === null) {
            $part = ['value' => $value->text];
            if ($found->direction !== null) {
                $part['direction'] = $found->direction;
            }
            if ($found->id !== null) {
                $part['id'] = $found->id;
            }
            ksort($part);
            $this->isolated($part, $value->text, $found->direction, $found->directed);
        } else {
            if ($value !== null) {
                $this->error((string) $value->textError, $expression);
            }
            $source = self::source($expression);
            $this->isolated(['fallback' => $source], "{{$source}}", null, false);
        }
        $this->tell($found);
    }

    /**
     * Adds a part that may be read in another direction than the message.
     *
     * @param array<string, mixed> $part
     * @param string $text how it is written
     */
    private function isolated(
        #[SensitiveParameter]
        array $part,
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        ?string $direction,
        bool $always,
    ): void {
        $mark = match ($direction) {
            'ltr' => $this->rtl || $always ? self::LTR : null,
            'rtl' => self::RTL,
            default => self::FIRST_STRONG,
        };
        if (!$this->isolate || $mark === null) {
            $this->parts[] = $part;
            $this->text .= $text;

            return;
        }
        $this->parts[] = ['isolate' => $mark];
        $this->parts[] = $part;
        $this->parts[] = ['isolate' => self::POP];
        $this->text .= $mark . $text . self::POP;
    }

    private function markup(Markup $markup): void
    {
        $found = new Found();
        [$options] = $this->options($markup->options, $found);
        if (isset($options['u:dir'])) {
            unset($options['u:dir']);
            $this->errors[] = new Mistake('bad_option', $markup->start, $markup->end);
        }
        $part = [$markup->kind => $markup->name];
        if (isset($options['u:id'])) {
            $part['id'] = $options['u:id'];
            unset($options['u:id']);
        }
        if ($options !== []) {
            $part['options'] = $options;
        }
        ksort($part);
        $this->parts[] = $part;
        $this->tell($found);
    }

    /**
     * The keys each selector chooses, best first, and whether they are those of a number.
     *
     * @param list<Expression> $selectors
     *
     * @return list<array{list<string>, bool}>
     */
    private function selectors(#[SensitiveParameter] array $selectors): array
    {
        $keys = [];
        foreach ($selectors as $selector) {
            $found = $this->resolve($selector);
            $value = $found->value;
            $chooses = $value?->chooses;
            $this->tell($found);
            if ($chooses === null) {
                $this->error('bad_selector', $selector);
            }
            $keys[] = [$chooses ?? [], $value !== null && $value->value instanceof Decimal];
        }

        return $keys;
    }

    /**
     * The best variant: the one whose first key is the best, then its second.
     *
     * @param list<array{list<string>, bool}> $keys
     * @param list<Variant> $variants
     */
    private function choose(#[SensitiveParameter] array $keys, #[SensitiveParameter] array $variants): ?Variant
    {
        $best = null;
        $bestRanks = null;
        foreach ($variants as $variant) {
            $ranks = [];
            // As many keys as both have, as Rust zips them.
            foreach (\array_slice($keys, 0, \count($variant->keys)) as $at => [$chooses, $number]) {
                $key = $variant->keys[$at];
                if ($key === null) {
                    $ranks[] = \PHP_INT_MAX;

                    continue;
                }
                if ($number && !Decimal::isNumber($key) && !\in_array($key, Plural::CATEGORIES, true)) {
                    $this->errors[] = new Mistake('bad_variant_key', $variant->start, $variant->end);
                }
                $rank = array_search($key, $chooses, true);
                $ranks[] = $rank === false ? null : $rank;
            }
            if (\in_array(null, $ranks, true)) {
                continue;
            }
            if ($bestRanks === null || $ranks < $bestRanks) {
                [$best, $bestRanks] = [$variant, $ranks];
            }
        }

        return $best;
    }

    private function resolve(Expression $expression): Found
    {
        $operand = $expression->operand;
        $found = match (true) {
            $operand === null => new Found(),
            $operand->variable => $this->variable($operand->value, $expression->start, $expression->end),
            default => new Found(new Resolved($operand->value, $operand->value)),
        };
        if ($expression->function !== null && ($operand === null || $found->value !== null)) {
            $this->call($expression->function, $expression, $found);
        }

        return $found;
    }

    private function variable(string $name, int $start, int $end): Found
    {
        if ($this->used > self::MOST_BYTES) {
            return new Found(errors: [new Mistake('too_long', $start, $end)]);
        }
        if (isset($this->declared[$name])) {
            $declared = $this->declared[$name];
            $found = new Found($declared->value, $declared->id, $declared->direction, $declared->directed, [], [$name]);
        } elseif (\array_key_exists($name, $this->arguments)) {
            $value = $this->given($this->arguments[$name]);
            $found = new Found($value, direction: $value->direction);
        } else {
            return new Found(errors: [new Mistake('unresolved_variable', $start, $end)]);
        }
        if ($found->value !== null && $found->value->textError === null) {
            $this->used += \strlen($found->value->text);
        }

        return $found;
    }

    /**
     * A value the message was given, as it is when no function says how.
     *
     * @param string|Decimal|list<string> $value
     */
    private function given(#[SensitiveParameter] string|Decimal|array $value): Resolved
    {
        return match (true) {
            \is_string($value) => new Resolved($value, $value),
            \is_array($value) => new Resolved($value, Builtin::listed($value)),
            default => Numeric::plain($value, $this->locale),
        };
    }

    /**
     * The application's functions, each call of them counted, whether or not there is one of the
     * name, and none made once {@see self::MOST_CALLS} were.
     *
     * @return Resolved|string|null what it resolved to, the kind of error, or nothing where there is no such function
     */
    private function others(string $name, Call $call): Resolved|string|null
    {
        if ($this->calls >= self::MOST_CALLS) {
            return 'too_many_calls';
        }
        ++$this->calls;

        return $this->functions?->call($name, $call);
    }

    /** Makes of `found` what a function makes of it. */
    private function call(Annotation $function, Expression $expression, Found $found): void
    {
        [$options, $variable] = $this->options($function->options, $found);
        $id = $options['u:id'] ?? null;
        $asked = $options['u:dir'] ?? null;
        unset($options['u:id'], $options['u:dir']);
        $answer = Builtin::call(
            $function->name,
            new Call($this->locale, $found->value, $options, $variable),
            $this->others(...),
        );
        $errors = [];
        $found->id = $id;
        if ($answer instanceof Resolved) {
            $errors = $answer->errors;
            $found->direction = $answer->direction;
            $found->value = $answer;
        } else {
            $errors[] = $answer;
            $found->value = null;
        }
        $found->directed = true;
        if ($asked === 'ltr' || $asked === 'rtl') {
            $found->direction = $asked;
        } elseif ($asked === 'auto') {
            $found->direction = null;
        } else {
            $found->directed = false;
            if ($asked !== null && $asked !== 'inherit') {
                $errors[] = 'bad_option';
            }
        }
        foreach ($errors as $kind) {
            $found->errors[] = new Mistake($kind, $expression->start, $expression->end);
        }
    }

    /**
     * The options that have a value, in the order of their names, and the names of those that
     * have it from a variable, in order. What is wrong with the others is added to `found`.
     *
     * @param list<Setting> $options
     *
     * @return array{array<string, string>, list<string>}
     */
    private function options(#[SensitiveParameter] array $options, Found $found): array
    {
        $known = [];
        $variable = [];
        foreach ($options as $option) {
            $value = $option->value;
            $text = $value->value;
            if ($value->variable) {
                $variable[] = $option->name;
                $other = $this->variable($value->value, $option->start, $option->end);
                $found->errors = [...$found->errors, ...$other->errors];
                $found->from = [...$found->from, ...$other->from];
                $given = $other->value?->value;
                $text = \is_array($given) ? null : ($given === null ? null : (string) $given);
            }
            if ($text === null) {
                $found->errors[] = new Mistake('bad_option', $option->start, $option->end);
            } else {
                $known[$option->name] = $text;
            }
        }
        ksort($known, SORT_STRING);
        $variable = array_values(array_unique($variable));
        sort($variable, SORT_STRING);

        return [$known, $variable];
    }

    /**
     * Adds what was wrong with something that is used, and with the declared variables it is
     * made of. One that nothing uses may be as wrong as it likes.
     */
    private function tell(Found $found): void
    {
        $this->errors = [...$this->errors, ...$found->errors];
        $from = $found->from;
        while ($from !== []) {
            $name = array_pop($from);
            if (isset($this->declared[$name]) && !isset($this->told[$name])) {
                $this->told[$name] = true;
                $declared = $this->declared[$name];
                $this->errors = [...$this->errors, ...$declared->errors];
                $from = [...$from, ...$declared->from];
            }
        }
    }

    private function error(string $kind, Expression $expression): void
    {
        $this->errors[] = new Mistake($kind, $expression->start, $expression->end);
    }

    /** What is written of an expression that has no value. */
    private static function source(Expression $expression): string
    {
        $operand = $expression->operand;
        if ($operand === null) {
            return ':' . ($expression->function->name ?? '');
        }

        return $operand->variable
            ? "\${$operand->value}"
            : '|' . str_replace(['\\', '|'], ['\\\\', '\\|'], $operand->value) . '|';
    }
}
