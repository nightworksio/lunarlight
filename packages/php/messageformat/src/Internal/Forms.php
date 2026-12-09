<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Locale\Tag;
use SensitiveParameter;

/**
 * The `Plural-Forms` of a PO file: how many forms a message has, and the C expression that says
 * which of them goes with the count `n`, read as GNU gettext reads it and evaluated as gettext
 * evaluates it.
 *
 * The grammar is that of gettext's `plural.y`. Every operator is C's, with C's precedence, from
 * the loosest: `?:`, which groups from the right, then `||`, `&&`, `==` `!=`, `<` `>` `<=` `>=`,
 * `+` `-` and `*` `/` `%`, which group from the left, and `!`, which binds tightest. There is no
 * unary minus and no bitwise operator. Space and tab may stand between any two tokens. A number
 * is decimal even with a zero before it, because gettext reads its digits itself rather than as
 * C would, as octal.
 *
 * @internal
 */
final readonly class Forms
{
    /** The longest value that is read, in bytes. */
    public const int MOST_BYTES = 1024;

    /** The most nodes an expression may have: each `n`, number and operator is one, and a parenthesis none. */
    public const int MOST_NODES = 256;

    /** The most parentheses, `!` and `?` that may be open at once while an expression is read. */
    public const int MOST_DEPTH = 32;

    /** The most forms there may be: one for each category of CLDR. */
    public const int MOST_FORMS = 6;

    /** How deep a node may be and still be evaluated, the root being 1 deep: gettext's own `EVAL_MAXDEPTH`. */
    public const int EVALUATED_DEPTH = 100;

    /** The counts the forms are matched by: each from 0 to this, which is what `msgfmt` checks a header with. */
    private const int COUNTED = 1000;

    private function __construct(public int $nplurals, private FormsNode $plural) {}

    /** @throws FormsMistake */
    public static function parse(#[SensitiveParameter] string $value): self
    {
        return self::read($value, 0);
    }

    /**
     * The `Plural-Forms` of a PO header, one `Name: value` field to a line, its name matched
     * without regard to case, and nothing where it has none.
     *
     * @throws FormsMistake
     */
    public static function fromHeader(#[SensitiveParameter] string $header): ?self
    {
        $found = null;
        $start = 0;
        foreach (explode("\n", $header) as $line) {
            $at = $start;
            $start = $at + \strlen($line) + 1;
            $colon = strpos($line, ':');
            if ($colon === false) {
                continue;
            }
            $name = substr($line, 0, $colon);
            $trimmed = trim($name, " \t");
            if (strtolower($trimmed) !== 'plural-forms') {
                continue;
            }
            if ($found !== null) {
                $nameAt = $at + strspn($name, " \t");
                throw new FormsMistake('duplicate_field', $nameAt, $nameAt + \strlen($trimmed));
            }
            $found = self::read(substr($line, $colon + 1), $at + $colon + 1);
        }

        return $found;
    }

    /**
     * Reads `value`, which begins at `base` in what the caller gave.
     *
     * @throws FormsMistake
     */
    private static function read(#[SensitiveParameter] string $value, int $base): self
    {
        if (\strlen($value) > self::MOST_BYTES) {
            throw new FormsMistake('too_long', $base, $base + \strlen($value));
        }
        $fields = [];
        $start = $base;
        foreach (explode(';', $value) as $field) {
            self::field($field, $start, $fields);
            $start += \strlen($field) + 1;
        }
        $end = $base + \strlen($value);
        if (!isset($fields['nplurals'])) {
            throw new FormsMistake('missing_nplurals', $end, $end);
        }
        if (!isset($fields['plural'])) {
            throw new FormsMistake('missing_plural', $end, $end);
        }

        return new self($fields['nplurals'], $fields['plural']);
    }

    /**
     * Reads the field between two `;`, which begins at `base`.
     *
     * @param array{nplurals?: int, plural?: FormsNode} $fields
     *
     * @throws FormsMistake
     */
    private static function field(
        #[SensitiveParameter]
        string $field,
        int $base,
        #[SensitiveParameter]
        array &$fields,
    ): void {
        $expected = static fn(
            #[SensitiveParameter]
            string $expected,
            int $at,
        ): FormsMistake => new FormsMistake(
            'syntax_error',
            $base + $at,
            $base + $at + ($at < \strlen($field) ? Chars::width($field[$at]) : 0),
            $expected,
        );
        $start = strspn($field, " \t");
        if ($start === \strlen($field)) {
            return;
        }
        $end = $start + strcspn($field, "= \t", $start);
        if ($end === $start) {
            throw $expected('a field name', $start);
        }
        if (($field[$end] ?? '') !== '=') {
            throw $expected('`=`', $end);
        }
        $name = substr($field, $start, $end - $start);
        if ($name !== 'nplurals' && $name !== 'plural') {
            throw new FormsMistake('unknown_field', $base + $start, $base + $end);
        }
        if (isset($fields[$name])) {
            throw new FormsMistake('duplicate_field', $base + $start, $base + $end);
        }
        $equals = $end + 1;
        if ($name === 'plural') {
            $fields['plural'] = FormsParser::read(substr($field, $equals), $base + $equals);

            return;
        }
        $first = $equals + strspn($field, " \t", $equals);
        $last = $first + strspn($field, '0123456789', $first);
        if ($last === $first) {
            throw $expected('a number', $first);
        }
        $after = $last + strspn($field, " \t", $last);
        if ($after < \strlen($field)) {
            throw $expected('`;`', $after);
        }
        $digits = ltrim(substr($field, $first, $last - $first), '0');
        if (\strlen($digits) > 1 || $digits === '' || (int) $digits > self::MOST_FORMS) {
            throw new FormsMistake('forms_out_of_range', $base + $first, $base + $last);
        }
        $fields['nplurals'] = (int) $digits;
    }

    /**
     * The value of the expression for `count`, as 64 bits, or why it has none:
     * `division_by_zero` or `too_deep`.
     */
    public function evaluate(int $count): int|string
    {
        return $this->plural->value($count, self::EVALUATED_DEPTH);
    }

    /**
     * The form that goes with `count`, as gettext chooses it: the value of the expression, or
     * the first form where it has none or it is not below `nplurals`.
     */
    public function form(int $count): int
    {
        $value = $this->evaluate($count);

        return \is_int($value) && U64::compare($value, $this->nplurals) < 0 ? $value : 0;
    }

    /**
     * The value of the field, with a space after each `;`, and the expression with the parentheses
     * C needs and no others.
     */
    public function __toString(): string
    {
        return "nplurals={$this->nplurals}; plural={$this->plural};";
    }

    /**
     * Which CLDR cardinal categories of `locale` each form is for, and where the header and
     * CLDR disagree.
     *
     * gettext numbers the forms of a message, and CLDR names them. The two are matched by
     * counting: each count from 0 to 1000, and the first whole number CLDR gives for each of the
     * locale's categories, such as the million of `many` in French. Each count goes in the form
     * gettext chooses for it and has the category CLDR gives it, and so the form is for that
     * category. A count is whole, so a category for fractions alone is the category of no form.
     *
     * @return array{
     *     forms: list<list<string>>,
     *     names: list<?string>,
     *     findings: list<array<string, mixed>>,
     *     agrees: bool,
     * }
     */
    public function categories(Tag $locale): array
    {
        $rules = Plural::cardinal($locale);
        $counts = range(0, self::COUNTED);
        foreach ($rules->categories() as [, $first]) {
            if (preg_match('/^[0-9]+$/D', $first) === 1) {
                $counts[] = (int) $first;
            }
        }
        $forms = array_fill(0, $this->nplurals, []);
        $byCategory = [];
        $unevaluable = null;
        $outOfRange = null;
        foreach ($counts as $count) {
            $category = $rules->category(Decimal::integer($count));
            $value = $this->evaluate($count);
            if (\is_string($value)) {
                $unevaluable ??= ['kind' => 'unevaluable', 'count' => (string) $count, 'error' => $value];
            } elseif (U64::compare($value, $this->nplurals) >= 0) {
                $outOfRange ??= ['kind' => 'out_of_range', 'count' => (string) $count, 'value' => U64::write($value)];
            }
            $form = $this->form($count);
            $forms[$form][$category] = true;
            $byCategory[$category][$form] = true;
        }
        $order = array_flip(Plural::CATEGORIES);
        $forms = Lists::map(static function (
            #[SensitiveParameter]
            array $categories,
        ) use ($order): array {
            $categories = array_keys($categories);
            $categories = Lists::sorted($categories, static fn(
                #[SensitiveParameter]
                string $a,
                #[SensitiveParameter]
                string $b,
            ): int => $order[$a] <=> $order[$b]);

            return $categories;
        }, $forms);
        $findings = array_values(array_filter([$unevaluable, $outOfRange]));
        foreach ($forms as $form => $categories) {
            if ($categories === []) {
                $findings[] = ['kind' => 'unused_form', 'form' => $form];
            } elseif (\count($categories) > 1) {
                $findings[] = ['kind' => 'shared_form', 'form' => $form, 'categories' => $categories];
            }
        }
        foreach (Plural::CATEGORIES as $category) {
            $in = array_keys($byCategory[$category] ?? []);
            sort($in);
            if (\count($in) > 1) {
                $findings[] = ['kind' => 'split_category', 'category' => $category, 'forms' => $in];
            }
        }
        $names = [];
        foreach (array_keys($forms) as $form) {
            $names[] = self::named($forms, $form);
        }

        return ['forms' => $forms, 'names' => $names, 'findings' => $findings, 'agrees' => $findings === []];
    }

    /**
     * The one category that names a form, as a variant of a message would: its only one, or
     * `other` when it is for several and `other` is among them, because a message's `other` is
     * for every count no variant names. None for a form that is for several and not `other`, for
     * no count, or whose name another form has too.
     *
     * @param list<list<string>> $forms
     */
    private static function named(#[SensitiveParameter] array $forms, int $form): ?string
    {
        $named = self::name($forms[$form]);
        if ($named === null) {
            return null;
        }
        foreach ($forms as $at => $categories) {
            if ($at !== $form && self::name($categories) === $named) {
                return null;
            }
        }

        return $named;
    }

    /**
     * The category of these that a form would be named by.
     *
     * @param list<string> $categories
     */
    private static function name(#[SensitiveParameter] array $categories): ?string
    {
        return match (true) {
            \count($categories) === 1 => $categories[0],
            \in_array('other', $categories, true) => 'other',
            default => null,
        };
    }
}
