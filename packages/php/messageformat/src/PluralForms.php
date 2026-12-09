<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use LogicException;
use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use Lunarlight\MessageFormat\Internal\Forms;
use Lunarlight\MessageFormat\Internal\FormsMistake;
use Lunarlight\MessageFormat\Internal\U64;
use Lunarlight\Native\MessageFormat\PluralForms as NativeForms;
use Lunarlight\Native\MessageFormat\Unevaluable as NativeUnevaluable;
use Lunarlight\Native\MessageFormat\Unreadable as NativeUnreadable;
use SensitiveParameter;
use Stringable;
use ValueError;

/**
 * gettext's `Plural-Forms`, the field of a PO file's header that says how many forms a message
 * has, and the C expression that says which of them goes with a count: read within bounds,
 * evaluated for a count as gettext does, and held against CLDR's categories.
 *
 * A count and the value of an expression are 64-bit unsigned numbers, as C's `unsigned long`
 * is where it has 64 bits, which a PHP integer does not hold: both are decimal text. `+`, `-`
 * and `*` wrap around, so `n - 1` of 0 is the largest one.
 */
final readonly class PluralForms implements Stringable
{
    /** The longest value that is read, in bytes. */
    public const int MOST_BYTES = 1024;

    /** The most nodes an expression may have: each `n`, number and operator is one, and a parenthesis none. */
    public const int MOST_NODES = 256;

    /**
     * The most parentheses, `!` and `?` that may be open at once while an expression is read.
     * A `(` is open until its `)`, a `!` until its operand is read, and a `?` until its last
     * branch is.
     */
    public const int MOST_DEPTH = 32;

    /** The most forms there may be: one for each category of CLDR. */
    public const int MOST_FORMS = 6;

    /** How deep a node may be and still be evaluated, the root being 1 deep: gettext's own limit. */
    public const int EVALUATED_DEPTH = 100;

    private function __construct(private ?Forms $forms, private ?NativeForms $native) {}

    /**
     * The value of a `Plural-Forms` field, such as `nplurals=2; plural=(n != 1);`.
     *
     * It has the fields `nplurals` and `plural`, in either order, each with a `;` after it,
     * which may be left out after the last. A field's name is followed by `=` at once: gettext
     * would find neither in `nplurals = 2`. Space and tab may stand anywhere else. `nplurals`
     * is a decimal number from 1 to {@see self::MOST_FORMS}.
     *
     * @throws Unreadable with the first thing that is wrong and its place
     * @throws ValueError where `value` is not UTF-8
     */
    public static function parse(#[SensitiveParameter] string $value): self
    {
        self::utf8($value);
        if (Extension::answers('messageformat')) {
            try {
                return new self(null, NativeForms::parse($value));
            } catch (NativeUnreadable $unreadable) {
                throw Message::unreadable($unreadable);
            }
        }
        try {
            return new self(Forms::parse($value), null);
        } catch (FormsMistake $error) {
            throw self::unreadable($error);
        }
    }

    /**
     * The `Plural-Forms` of a PO header, the `msgstr` of the entry with an empty `msgid` with
     * its escapes undone, one `Name: value` field to a line, its name matched without regard to
     * case; and nothing where it has none, in which case gettext takes
     * `nplurals=2; plural=n != 1;`.
     *
     * @throws Unreadable where the field cannot be read or is there twice, with its place in the header
     * @throws ValueError where `header` is not UTF-8
     */
    public static function fromHeader(#[SensitiveParameter] string $header): ?self
    {
        self::utf8($header);
        if (Extension::answers('messageformat')) {
            try {
                $native = NativeForms::fromHeader($header);
            } catch (NativeUnreadable $unreadable) {
                throw Message::unreadable($unreadable);
            }

            return $native === null ? null : new self(null, $native);
        }
        try {
            $forms = Forms::fromHeader($header);
        } catch (FormsMistake $error) {
            throw self::unreadable($error);
        }

        return $forms === null ? null : new self($forms, null);
    }

    /** How many forms a message has: its `msgstr[0]` to `msgstr[n - 1]`. */
    public function nplurals(): int
    {
        return $this->native?->nplurals() ?? $this->own()->nplurals;
    }

    /**
     * The value of the expression for `count`. `||`, `&&` and a choice evaluate only what they
     * need, as in C.
     *
     * @param string $count a whole number from 0 to 18446744073709551615, in decimal
     *
     * @return string the value, in decimal
     *
     * @throws ValueError where `count` is no count
     * @throws Unevaluable for a division or a remainder by zero, and a node more than
     *                     {@see self::EVALUATED_DEPTH} deep, where they are reached
     */
    public function evaluate(#[SensitiveParameter] string $count): string
    {
        if ($this->native !== null) {
            // The extension refuses digits past 64 bits with the ValueError noCount() makes.
            try {
                return $this->native->evaluate(self::digits($count));
            } catch (NativeUnevaluable $unevaluable) {
                throw new Unevaluable(
                    $unevaluable->getMessage(),
                    \is_string($unevaluable->kind) ? $unevaluable->kind : '',
                );
            }
        }
        $value = $this->own()->evaluate(self::count($count));
        if (\is_string($value)) {
            throw new Unevaluable(
                $value === 'too_deep'
                    ? 'the expression is more than ' . self::EVALUATED_DEPTH . ' nodes deep'
                    : 'the expression divides by zero',
                $value,
            );
        }

        return U64::write($value);
    }

    /**
     * The form gettext takes for `count`: the value of the expression, or the first form where
     * it has none or the value is not below {@see self::nplurals()}.
     *
     * @param string $count a whole number from 0 to 18446744073709551615, in decimal
     *
     * @throws ValueError where `count` is no count
     */
    public function form(#[SensitiveParameter] string $count): int
    {
        if ($this->native !== null) {
            // The extension refuses digits past 64 bits with the ValueError noCount() makes.
            return $this->native->form(self::digits($count));
        }

        return $this->own()->form(self::count($count));
    }

    /**
     * How the forms go with the cardinal categories CLDR gives `locale`: `forms`, the
     * categories of each form; `names`, the category that names each form, or `null`;
     * `findings`, where the header and CLDR disagree, each with its `kind` and what it is about;
     * and `agrees`, whether there is none.
     *
     * The findings are `unevaluable`, with the first count and why, `out_of_range`, with the
     * first count and its value, `unused_form` with the form, `shared_form` with the form and its
     * categories, and `split_category` with the category and its forms, in that order.
     *
     * @return array{
     *     agrees: bool,
     *     findings: list<array<string, mixed>>,
     *     forms: list<list<string>>,
     *     names: list<?string>,
     * }
     *
     * @throws ValueError where `locale` is no language tag
     */
    public function categories(#[SensitiveParameter] string $locale): array
    {
        if ($this->native !== null) {
            Language::tag($locale);
            $mapping = $this->native->categories($locale);
            $mapping['findings'] = Message::sorted($mapping['findings']);
            ksort($mapping, SORT_STRING);

            /**
             * @var array{
             *     agrees: bool,
             *     findings: list<array<string, mixed>>,
             *     forms: list<list<string>>,
             *     names: list<?string>,
             * }
             */
            return $mapping;
        }
        $mapping = $this->own()->categories(Language::tag($locale));
        $mapping['findings'] = Lists::map(static function (
            #[SensitiveParameter]
            array $finding,
        ): array {
            ksort($finding, SORT_STRING);

            return $finding;
        }, $mapping['findings']);
        ksort($mapping, SORT_STRING);

        return $mapping;
    }

    /** The field as it is written back: `nplurals=N; plural=EXPR;`, with the parentheses C needs and no others. */
    public function __toString(): string
    {
        return $this->native !== null ? (string) $this->native : (string) $this->own();
    }

    /** @throws ValueError */
    private static function utf8(#[SensitiveParameter] string $text): void
    {
        if (!Utf8::is($text)) {
            throw new ValueError('the plural forms are not UTF-8');
        }
    }

    /**
     * The count `text` writes, as the 64 bits of an integer.
     *
     * @throws ValueError where it is none
     */
    private static function count(#[SensitiveParameter] string $text): int
    {
        return U64::read(self::digits($text)) ?? throw self::noCount($text);
    }

    /**
     * `text`, where it is decimal digits alone.
     *
     * @throws ValueError where it is not
     */
    private static function digits(#[SensitiveParameter] string $text): string
    {
        return preg_match('/^[0-9]+$/D', $text) === 1 ? $text : throw self::noCount($text);
    }

    private static function noCount(#[SensitiveParameter] string $text): ValueError
    {
        return new ValueError(
            Text::debugQuoted($text)
                . ' is no count: a count is a whole number from 0 to 18446744073709551615, in decimal',
        );
    }

    private static function unreadable(FormsMistake $error): Unreadable
    {
        return new Unreadable(
            $error->getMessage(),
            [['end' => $error->end, 'kind' => $error->kind, 'start' => $error->start]],
        );
    }

    private function own(): Forms
    {
        return $this->forms ?? throw new LogicException('forms of their own are the package\'s');
    }
}
