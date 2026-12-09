<?php

declare(strict_types=1);

namespace Lunarlight\Codegen;

use Lunarlight\Codegen\Internal\Escape;
use Lunarlight\Codegen\Internal\Reserved;
use SensitiveParameter;
use ValueError;

/**
 * A language code is generated in: Rust (edition 2024), TypeScript (and JavaScript as ECMAScript
 * 2025 writes it, in a module), PHP 8.4 and 8.5, and Python 3. These are the languages generated
 * SDKs, typed accessors and plugins are written in, and Python, in which a plugin that writes
 * them may itself be written.
 */
enum Language: string
{
    case Rust = 'rust';
    case TypeScript = 'typescript';
    case Php = 'php';
    case Python = 'python';

    /**
     * How a level of the language's code is indented where nothing else is asked for: four spaces
     * in Rust (rustfmt), PHP (PSR-12) and Python (PEP 8), and two in TypeScript, as Prettier
     * writes it.
     */
    public function indent(): Indent
    {
        return Indent::spaces($this === self::TypeScript ? 2 : 4);
    }

    /**
     * Every word a name in `place` cannot be, in the order of their bytes.
     *
     * @return list<string>
     */
    public function reserved(Place $place): array
    {
        $words = array_merge(...$this->kept($place));
        sort($words, SORT_STRING);

        return $words;
    }

    /** Whether `word` cannot be a name in `place`. PHP's keywords are read in any case, so `Class` is one. */
    public function isReserved(string $word, Place $place): bool
    {
        $folded = $this === self::Php && $place !== Place::Variable;
        foreach ($this->kept($place) as $list) {
            foreach ($list as $kept) {
                if ($folded ? strcasecmp($kept, $word) === 0 : $kept === $word) {
                    return true;
                }
            }
        }

        return false;
    }

    /**
     * `word`, written so that it can be a name in `place`: as it is where it is not reserved
     * there, and otherwise as a raw identifier in Rust (`r#type`), or with `_` after it
     * (`class_`), as PEP 8 writes it and as Rust does where a raw identifier cannot be (`self_`).
     */
    public function unreserved(string $word, Place $place): string
    {
        return match (true) {
            !$this->isReserved($word, $place) => $word,
            $this === self::Rust && !\in_array($word, Reserved::RUST_NOT_RAW, true) => "r#{$word}",
            default => "{$word}_",
        };
    }

    /**
     * `text` as a name in `place`: its words joined in `casing`, with `_` before it where it starts
     * with a digit, and kept clear of the words the language reserves there. Null where `text`
     * holds no ASCII letter or digit, and in kebab case, whose `-` no language here takes in a
     * name.
     */
    public function identifier(#[SensitiveParameter] string $text, Casing $casing, Place $place): ?string
    {
        $cased = $casing->of($text);
        if ($casing === Casing::Kebab || $cased === '') {
            return null;
        }

        return $this->unreserved(strspn($cased, '0123456789') > 0 ? "_{$cased}" : $cased, $place);
    }

    /**
     * `text` as a string literal of this language, quotes included, which the language reads back
     * as exactly `text` and as nothing else.
     *
     * The backslash and the quote are escaped, and so is `$` in PHP's double quotes. Every control
     * character, every character that shows as nothing or ends a line without being a line feed,
     * and every space that is not U+0020 is written as an escape, and with {@see Style::$ascii}
     * every character beyond ASCII too. The quote is the preferred one unless the other needs
     * fewer escapes (PHP's double quotes count each `$` too); PHP's single quotes give way to
     * double ones where a character needs any escape but `\\` and `\'`, and Rust has only double
     * quotes.
     *
     * @throws ValueError where `text` is not UTF-8
     */
    public function literal(#[SensitiveParameter] string $text, Style $style = new Style()): string
    {
        $characters = Escape::characters($text);
        $quote = $this->quote($text, $characters, $style);
        $mark = $quote->mark();
        $written = $mark;
        foreach ($characters as $character) {
            $written .= match (true) {
                $character === '\\' => '\\\\',
                $character === $mark => "\\{$mark}",
                $character === '$' && $this === self::Php && $quote === Quote::Double => '\$',
                Escape::hidden($character, $style->ascii) => Escape::spell($this, $character),
                default => $character,
            };
        }

        return $written . $mark;
    }

    /**
     * The quote `text` is written in: the one that needs fewer escapes, and the preferred one where
     * both need as many.
     *
     * @param list<string> $characters
     */
    private function quote(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        array $characters,
        Style $style,
    ): Quote {
        if ($this === self::Rust) {
            return Quote::Double;
        }
        $single = substr_count($text, "'");
        $double = substr_count($text, '"');
        if ($this === self::Php) {
            foreach ($characters as $character) {
                if (Escape::hidden($character, $style->ascii)) {
                    return Quote::Double;
                }
            }
            $double += substr_count($text, '$');
        }

        return match ($style->quote) {
            Quote::Single => $double < $single ? Quote::Double : Quote::Single,
            Quote::Double => $single < $double ? Quote::Single : Quote::Double,
        };
    }

    /**
     * The lists a name in `place` cannot be in.
     *
     * @return list<list<string>>
     */
    private function kept(Place $place): array
    {
        return match ($this) {
            self::Rust => [Reserved::RUST],
            self::TypeScript => match ($place) {
                Place::Type => [Reserved::ECMASCRIPT, Reserved::ECMASCRIPT_STRICT, Reserved::TYPESCRIPT_TYPES],
                Place::Function, Place::Variable => [Reserved::ECMASCRIPT, Reserved::ECMASCRIPT_STRICT],
                Place::Member => [Reserved::ECMASCRIPT_MEMBERS],
            },
            self::Php => match ($place) {
                Place::Type => [Reserved::PHP, Reserved::PHP_TYPES],
                Place::Function => [Reserved::PHP],
                Place::Variable => [Reserved::PHP_VARIABLES],
                Place::Member => [Reserved::PHP_MEMBERS],
            },
            self::Python => [Reserved::PYTHON],
        };
    }
}
