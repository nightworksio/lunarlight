<?php

declare(strict_types=1);

namespace Lunarlight\Codegen;

use Lunarlight\Bytes\Lists;
use Lunarlight\Codegen\Internal\Escape;
use SensitiveParameter;
use ValueError;

/**
 * A file of one language written a line at a time, each at the depth it is opened to, as the
 * Rust crate's `Writer` writes it.
 *
 * The writer indents and comments; the code on each line is the caller's, and is written as it is
 * given. A line ends with `\n` alone, and a line with nothing on it has no indentation either.
 *
 * A doc comment or a comment holds text from anywhere, and nothing in it can end the comment early
 * or hide in it: its lines are split where the text's lines end (at `\n`, `\r\n` or `\r`), the
 * white space at the end of each is dropped, and every character a string literal would escape
 * for being a control or showing as nothing is written as that escape. Rust writes `///` before
 * each line, and `//!` in a module's doc; TypeScript and PHP write a block, `/**` to `*` and `/`,
 * on one line where the text is one, with a `*` before a `/` in the text written with a
 * backslash between them; Python writes a docstring with the backslash, every `"` that follows
 * another, and a `"` that would stand against the closing quotes escaped. A comment is `//`
 * before each line, `#` in Python, and `?>` in PHP, which would end the PHP code there, is `?\>`.
 * In Python's first two lines a comment that names `coding:` or `coding=` would set the encoding
 * the file is read in (PEP 263), so a space is written before the `:` or `=`.
 */
final class Writer
{
    private readonly Indent $indent;

    private int $depth = 0;

    private string $written = '';

    private int $lines = 0;

    /** A writer of `language`, indenting each level by `indent`, or as {@see Language::indent()} says. */
    public function __construct(
        private readonly Language $language,
        ?Indent $indent = null,
    ) {
        $this->indent = $indent ?? $language->indent();
    }

    /** Writes `code`, each of its lines at the current depth. */
    public function line(string $code): static
    {
        foreach (self::lines($code) as $line) {
            $this->push($line);
        }

        return $this;
    }

    /** Writes a line with nothing on it. */
    public function blank(): static
    {
        $this->push('');

        return $this;
    }

    /** Writes `code`, such as `fn main() {`, and indents what follows one level deeper. */
    public function open(string $code): static
    {
        return $this->line($code)->indent();
    }

    /** Indents what follows one level less, and writes `code`, such as `}`. */
    public function close(string $code): static
    {
        return $this->dedent()->line($code);
    }

    /** Indents what follows one level deeper. */
    public function indent(): static
    {
        ++$this->depth;

        return $this;
    }

    /** Indents what follows one level less, and no less than not at all. */
    public function dedent(): static
    {
        $this->depth = max(0, $this->depth - 1);

        return $this;
    }

    /** How many levels the next line is indented. */
    public function depth(): int
    {
        return $this->depth;
    }

    /**
     * Writes `text` as the doc comment of what follows, or in Python, of what it follows.
     *
     * @throws ValueError where `text` is not UTF-8
     */
    public function doc(#[SensitiveParameter] string $text): static
    {
        return $this->documented($text, '///');
    }

    /**
     * Writes `text` as the doc comment of the module or file it is in: in Rust after `//!`, and in
     * the other languages as {@see Writer::doc()} writes it.
     *
     * @throws ValueError where `text` is not UTF-8
     */
    public function moduleDoc(#[SensitiveParameter] string $text): static
    {
        return $this->documented($text, '//!');
    }

    /**
     * Writes `text` as a comment, a line of comment for each of its lines.
     *
     * @throws ValueError where `text` is not UTF-8
     */
    public function comment(#[SensitiveParameter] string $text): static
    {
        $mark = $this->language === Language::Python ? '#' : '//';
        foreach (self::lines($text) as $line) {
            $said = $this->shown($line);
            if ($this->language === Language::Php) {
                $said = str_replace('?>', '?\>', $said);
            }
            $this->commented($mark, $said);
        }

        return $this;
    }

    /** What has been written. */
    public function text(): string
    {
        return $this->written;
    }

    /** @throws ValueError where `text` is not UTF-8 */
    private function documented(#[SensitiveParameter] string $text, #[SensitiveParameter] string $rust): static
    {
        $said = self::lines($text);
        switch ($this->language) {
            case Language::Rust:
                foreach ($said as $line) {
                    $this->commented($rust, $this->shown($line));
                }
                break;
            case Language::TypeScript:
            case Language::Php:
                $block = Lists::map(fn(
                    #[SensitiveParameter]
                    string $line,
                ): string => str_replace('*/', '*\/', $this->shown($line)), $said);
                if (\count($block) === 1) {
                    $this->push($block[0] === '' ? '/** */' : "/** {$block[0]} */");
                } else {
                    $this->push('/**');
                    foreach ($block as $line) {
                        $this->commented(' *', $line);
                    }
                    $this->push(' */');
                }
                break;
            case Language::Python:
                if (\count($said) === 1) {
                    $this->said('"""' . self::docstring($said[0], true) . '"""');
                } else {
                    foreach ($said as $at => $line) {
                        $line = self::docstring($line, false);
                        $this->said($at === 0 ? "\"\"\"{$line}" : $line);
                    }
                    $this->push('"""');
                }
                break;
        }

        return $this;
    }

    /**
     * `line` of a comment, its white space at the end dropped and each character shown as a
     * comment shows it.
     */
    private function shown(#[SensitiveParameter] string $line): string
    {
        $said = '';
        foreach (Escape::characters(rtrim($line, " \t")) as $character) {
            $said .= Escape::shown($this->language, $character);
        }

        return $said;
    }

    /** Writes a line of comment: `mark`, and after a space `said`, where it says anything. */
    private function commented(#[SensitiveParameter] string $mark, #[SensitiveParameter] string $said): void
    {
        $this->said($said === '' ? $mark : "{$mark} {$said}");
    }

    /**
     * Writes `line` of a comment or a doc comment at the current depth. PEP 263 reads a comment
     * on either of Python's first two lines that matches `coding[:=]` as the encoding of the
     * file, so one written there names none.
     */
    private function said(#[SensitiveParameter] string $line): void
    {
        if ($this->language === Language::Python && $this->lines < 2 && str_starts_with(ltrim($line, " \t"), '#')) {
            $line = str_replace(['coding:', 'coding='], ['coding :', 'coding ='], $line);
        }
        $this->push($line);
    }

    /** Writes `line` at the current depth, or an empty line where it is empty. */
    private function push(#[SensitiveParameter] string $line): void
    {
        if ($line !== '') {
            $this->written .= str_repeat($this->indent->level(), $this->depth) . $line;
        }
        $this->written .= "\n";
        ++$this->lines;
    }

    /**
     * The lines of `text`, each without its end: `\n`, `\r\n` or `\r`. An end at the end of the
     * text ends its last line and starts no other, and a text with nothing in it is one empty line.
     *
     * @return non-empty-list<string>
     */
    private static function lines(#[SensitiveParameter] string $text): array
    {
        $text = match (true) {
            str_ends_with($text, "\r\n") => substr($text, 0, -2),
            str_ends_with($text, "\n"), str_ends_with($text, "\r") => substr($text, 0, -1),
            default => $text,
        };

        return explode("\n", str_replace(["\r\n", "\r"], "\n", $text));
    }

    /**
     * `line` of a Python docstring, written so that the docstring reads it back: the backslash
     * escaped, as the string is not raw, each `"` that follows another escaped, so that no three
     * close it, and where `last`, a `"` at the end, which would stand against the closing quotes.
     * Every character a literal would escape for being a control or showing as nothing but the tab
     * is written as Python's escape of it.
     *
     * @throws ValueError where `line` is not UTF-8
     */
    private static function docstring(#[SensitiveParameter] string $line, bool $last): string
    {
        $characters = Escape::characters(rtrim($line, " \t"));
        $written = '';
        $before = null;
        foreach ($characters as $at => $character) {
            $written .= match (true) {
                $character === '\\' => '\\\\',
                $character === '"' && ($before === '"' || ($last && $at === \count($characters) - 1)) => '\"',
                $character === "\t" => "\t",
                Escape::hidden($character, false) => Escape::spell(Language::Python, $character),
                default => $character,
            };
            $before = $character;
        }

        return $written;
    }
}
