<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Closure;
use SensitiveParameter;

/**
 * Reading MF2.
 *
 * @internal
 */
final class Mf2
{
    /** What a statement starts with, or the pattern after them. */
    private const array STATEMENTS = ['.input', '.local', '.match', '{{'];

    private function __construct(private readonly Reader $reader) {}

    /**
     * Reads a message: its declarations, and what it says.
     *
     * @return array{list<Declaration>, list<Text|Expression|Markup|Select>, list<Mistake>} its declarations and
     *                                                                                      what it says, and what
     *                                                                                      is wrong with it
     */
    public static function parse(#[SensitiveParameter] string $text): array
    {
        $mf2 = new self(new Reader($text));
        $start = 0;
        $points = Chars::points($text);
        while ($start < \count($points) && (Chars::isSpace($points[$start]) || Chars::isBidi($points[$start]))) {
            ++$start;
        }
        $first = $points[$start] ?? null;
        $complex = $first === 0x2E || ($first === 0x7B && ($points[$start + 1] ?? null) === 0x7B);
        [$declarations, $pattern] = $complex ? $mf2->complex() : [[], $mf2->pattern(false)];

        return [$declarations, $pattern, $mf2->reader->errors];
    }

    /**
     * A message that starts with declarations, or whose pattern is quoted.
     *
     * @return array{list<Declaration>, list<Text|Expression|Markup|Select>}
     */
    private function complex(): array
    {
        $declarations = [];
        $reader = $this->reader;
        while (true) {
            $this->space();
            $start = $reader->at;
            try {
                if ($reader->eat('.input')) {
                    $declarations[] = $this->input($start);
                } elseif ($reader->eat('.local')) {
                    $declarations[] = $this->local($start);
                } elseif ($reader->eat('.match')) {
                    return [$declarations, [$this->matcher($start)]];
                } elseif ($reader->eat('{{')) {
                    $pattern = $this->pattern(true);
                    $this->space();
                    if ($reader->peek() !== null) {
                        $reader->errors[] = $reader->expected('the end of the message');
                    }

                    return [$declarations, $pattern];
                } else {
                    throw $reader->expected('a declaration, or a pattern in {{ and }}');
                }
            } catch (Mistake $error) {
                $reader->fail($error);
                $reader->resume(self::STATEMENTS);
                if ($reader->peek() === null) {
                    return [$declarations, []];
                }
            }
        }
    }

    /** @throws Mistake */
    private function input(int $start): Declaration
    {
        $this->space();
        $value = $this->braced();
        if ($value->operand === null || !$value->operand->variable) {
            throw Mistake::syntax('a variable', $value->start, $value->end);
        }

        return new Declaration($value->operand->value, $value, true, $start, $this->reader->at);
    }

    /** @throws Mistake */
    private function local(int $start): Declaration
    {
        if (!$this->space()) {
            throw $this->reader->expected('white space');
        }
        $this->reader->need('$', 'a variable');
        $name = $this->name();
        $this->space();
        $this->reader->need('=', '=');
        $this->space();
        $value = $this->braced();

        return new Declaration($name, $value, false, $start, $this->reader->at);
    }

    /** @throws Mistake */
    private function braced(): Expression
    {
        $start = $this->reader->at;
        $this->reader->need('{', 'an expression in { and }');
        $this->space();

        return $this->expression($start);
    }

    /** @throws Mistake */
    private function matcher(int $start): Select
    {
        $reader = $this->reader;
        $selectors = [];
        $spaced = $this->space();
        while ($spaced && $reader->peek() === 0x24) {
            $at = $reader->at;
            $reader->next();
            $name = $this->name();
            $selectors[] = new Expression(new Operand($name, true), null, [], $at, $reader->at);
            $spaced = $this->space();
        }
        if ($selectors === []) {
            throw $reader->expected('white space and a variable');
        }
        if (!$spaced) {
            throw $reader->expected('white space and a variant');
        }
        $variants = [];
        while (true) {
            try {
                $variants[] = $this->variant();
            } catch (Mistake $error) {
                $reader->fail($error);
                $reader->resume(['{{']);
                if ($reader->eat('{{')) {
                    $this->pattern(true);
                }
            }
            $this->space();
            if ($reader->peek() === null) {
                return new Select($selectors, $variants, $start, $reader->at);
            }
        }
    }

    /** @throws Mistake */
    private function variant(): Variant
    {
        $reader = $this->reader;
        $start = $reader->at;
        $keys = [];
        $spaced = true;
        while (!$reader->eat('{{')) {
            if (!$spaced) {
                throw $reader->expected('white space, or a pattern in {{ and }}');
            }
            $keys[] = $reader->eat('*') ? null : Nfc::normal($this->literal());
            $spaced = $this->space();
        }
        $pattern = $this->pattern(true);

        return new Variant($keys, $pattern, $start, $reader->at);
    }

    /**
     * What a message says, to its end or to the `}}` of a `quoted` one.
     *
     * @return list<Text|Expression|Markup|Select>
     */
    private function pattern(bool $quoted): array
    {
        $reader = $this->reader;
        $pattern = [];
        while (true) {
            $start = $reader->at;
            $text = $this->text();
            if ($start < $reader->at) {
                $pattern[] = new Text($text, $start, $reader->at);
            }
            $start = $reader->at;
            if ($quoted && $reader->eat('}}')) {
                return $pattern;
            }
            $next = $reader->next();
            if ($next === 0x7B) {
                try {
                    $pattern[] = $this->placeholder($start);
                } catch (Mistake $error) {
                    $reader->fail($error);
                    $reader->resume(['{', '}']);
                    $reader->eat('}');
                }
            } elseif ($next !== null) {
                $reader->errors[] = Mistake::syntax(
                    'a \\ before this character, or another character',
                    $start,
                    $reader->at,
                );
            } else {
                if ($quoted) {
                    $reader->errors[] = $reader->expected('}}');
                }

                return $pattern;
            }
        }
    }

    /** Text, to the next character that is not. */
    private function text(): string
    {
        $text = '';
        while (true) {
            $text .= $this->reader->take(
                static fn(int $next): bool => !\in_array($next, [0x00, 0x5C, 0x7B, 0x7D], true),
            );
            $escaped = $this->escaped();
            if ($escaped === null) {
                return $text;
            }
            $text .= $escaped;
        }
    }

    /** A character that is written with a `\` before it. */
    private function escaped(): ?string
    {
        $reader = $this->reader;
        $next = $reader->text[$reader->at + 1] ?? '';
        if (!$reader->sees('\\') || !\in_array($next, ['\\', '{', '|', '}'], true)) {
            return null;
        }
        $reader->at += 2;

        return $next;
    }

    /**
     * What is after a `{`, with its `}`.
     *
     * @throws Mistake
     */
    private function placeholder(int $start): Expression|Markup
    {
        $this->space();
        if ($this->reader->eat('#')) {
            return $this->markup($start, 'open');
        }
        if ($this->reader->eat('/')) {
            return $this->markup($start, 'close');
        }

        return $this->expression($start);
    }

    /** @throws Mistake */
    private function markup(int $start, string $kind): Markup
    {
        $name = $this->identifier();
        $options = $this->options();
        $attributes = $this->attributes();
        $this->space();
        $alone = $kind === 'open' && $this->reader->eat('/');
        $this->reader->need('}', '}');

        return new Markup($alone ? 'standalone' : $kind, $name, $options, $attributes, $start, $this->reader->at);
    }

    /** @throws Mistake */
    private function expression(int $start): Expression
    {
        $reader = $this->reader;
        $operand = match ($reader->peek()) {
            0x3A => null,
            0x24 => $this->variable(),
            default => new Operand($this->literal(), false),
        };
        $function = null;
        if ($operand === null || $this->afterSpace(static fn(int $next): bool => $next === 0x3A)) {
            $reader->need(':', 'a function');
            $name = $this->identifier();
            $function = new Annotation($name, $this->options());
        }
        $attributes = $this->attributes();
        $this->space();
        $reader->need('}', '}');

        return new Expression($operand, $function, $attributes, $start, $reader->at);
    }

    /** @throws Mistake */
    private function variable(): Operand
    {
        $this->reader->next();

        return new Operand($this->name(), true);
    }

    /**
     * @return list<Setting>
     *
     * @throws Mistake
     */
    private function options(): array
    {
        $options = [];
        while ($this->afterSpace(Chars::startsName(...))) {
            $start = $this->reader->at;
            $name = $this->identifier();
            $this->space();
            $this->reader->need('=', '=');
            $this->space();
            $value = $this->reader->eat('$') ? new Operand($this->name(), true) : new Operand($this->literal(), false);
            $options[] = new Setting($name, $value, $start, $this->reader->at);
        }

        return $options;
    }

    /**
     * @return list<Attribute>
     *
     * @throws Mistake
     */
    private function attributes(): array
    {
        $reader = $this->reader;
        $attributes = [];
        while ($this->afterSpace(static fn(int $next): bool => $next === 0x40)) {
            $reader->next();
            $name = $this->identifier();
            $before = $reader->at;
            $this->space();
            $value = null;
            if ($reader->eat('=')) {
                $this->space();
                $value = $this->literal();
            } else {
                $reader->at = $before;
            }
            $attributes[] = new Attribute($name, $value);
        }

        return $attributes;
    }

    /** @throws Mistake */
    private function identifier(): string
    {
        $name = $this->name();
        if ($this->reader->eat(':')) {
            return "{$name}:{$this->name()}";
        }

        return $name;
    }

    /**
     * A name, which may have one mark of direction before it and after it.
     *
     * @throws Mistake
     */
    private function name(): string
    {
        $this->bidi();
        $next = $this->reader->peek();
        if ($next === null || !Chars::startsName($next)) {
            throw $this->reader->expected('a name');
        }
        $name = $this->reader->take(Chars::inName(...));
        $this->bidi();

        return Nfc::normal($name);
    }

    private function bidi(): void
    {
        $next = $this->reader->peek();
        if ($next !== null && Chars::isBidi($next)) {
            $this->reader->next();
        }
    }

    /**
     * A value, with or without its quotes.
     *
     * @throws Mistake
     */
    private function literal(): string
    {
        $reader = $this->reader;
        if (!$reader->eat('|')) {
            $literal = $reader->take(Chars::inName(...));
            if ($literal === '') {
                throw $reader->expected('a value');
            }

            return $literal;
        }
        $literal = '';
        while (true) {
            $literal .= $reader->take(static fn(int $next): bool => !\in_array($next, [0x00, 0x5C, 0x7C], true));
            if ($reader->eat('|')) {
                return $literal;
            }
            $escaped = $this->escaped() ?? throw $reader->expected('the | after a value');
            $literal .= $escaped;
        }
    }

    /** Passes over white space and marks of direction, and answers whether there was white space. */
    private function space(): bool
    {
        $taken = $this->reader->take(static fn(int $next): bool => Chars::isSpace($next) || Chars::isBidi($next));

        return array_any(Chars::points($taken), Chars::isSpace(...));
    }

    /**
     * Passes over white space when there is some and a `wanted` character is after it.
     *
     * @param Closure(int): bool $wanted
     */
    private function afterSpace(Closure $wanted): bool
    {
        $before = $this->reader->at;
        $next = null;
        $found = $this->space() && ($next = $this->reader->peek()) !== null && $wanted($next);
        if (!$found) {
            $this->reader->at = $before;
        }

        return $found;
    }
}
