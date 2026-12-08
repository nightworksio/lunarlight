<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Text;
use Lunarlight\Codeowners\CodeownersError;
use Lunarlight\Codeowners\Kind;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\OwnerKind;
use Lunarlight\Codeowners\Reason;
use Lunarlight\Codeowners\Rule;
use Lunarlight\Codeowners\Skip;
use Lunarlight\Codeowners\Skipped;
use SensitiveParameter;

/**
 * A file as Forgejo reads it.
 *
 * Forgejo reads each line as its `GetCodeOwnersFromReader` does: the line is split into words at
 * spaces and tabs, a `\` takes the character after it into its word and is dropped, and an
 * unescaped `#` ends the line. The first word is a Go regular expression, matched between `^`
 * and `$` exactly as Forgejo writes it, ungrouped, so `a|b` is `^a|b$`; the rest are owners.
 * Because the `\` is dropped, `README\.md` is the expression `README.md`, whose `.` is any
 * character: a regular expression's escape is written `\\`.
 *
 * @internal
 */
final class Forgejo
{
    /**
     * The longest line Go's `bufio.Scanner` reads, its line end included: at a longer one Forgejo
     * stops reading the file.
     */
    public const int MOST_SCANNED = 64 * 1024;

    /**
     * `text`, which is UTF-8, read as Forgejo reads it.
     *
     * @throws CodeownersError compiled, where its expressions compile to more than `limits`
     *                         allow together
     */
    public static function read(#[SensitiveParameter] string $text, Limits $limits): Parts
    {
        $parts = new Parts();
        $compiled = 0;
        foreach (Lines::of($text) as $at => $line) {
            $number = $at + 1;
            if (\strlen($line) >= self::MOST_SCANNED) {
                $parts->skipped[] = new Skipped($number, new Reason(Skip::EndsReading));

                break;
            }
            $read = self::rule($line, $number, $limits);
            if ($read instanceof Reason) {
                $parts->skipped[] = new Skipped($number, $read);
            } elseif ($read !== null) {
                [$parts->rules[], $program] = $read;
                $parts->matchers[] = $program;
                $compiled += $program->bytes();
            }
        }
        if ($compiled > $limits->mostCompiled()) {
            throw new CodeownersError(Kind::Compiled, $limits->mostCompiled());
        }

        return $parts;
    }

    /**
     * The words of `line`, as Forgejo's `TokenizeCodeOwnersLine` splits it.
     *
     * @return list<string>
     */
    public static function words(#[SensitiveParameter] string $line): array
    {
        $words = [];
        $word = '';
        $escaped = false;
        foreach (Pcre::pieces('//u', Text::trimmed($line)) as $character) {
            if ($escaped) {
                $word .= $character;
                $escaped = false;
            } elseif ($character === '\\') {
                $escaped = true;
            } elseif ($character === '#') {
                break;
            } elseif ($character === ' ' || $character === "\t") {
                if ($word !== '') {
                    $words[] = $word;
                    $word = '';
                }
            } else {
                $word .= $character;
            }
        }
        if ($word !== '') {
            $words[] = $word;
        }

        return $words;
    }

    /**
     * The owner `word` names, where Forgejo could find one: a login, or an organisation's team,
     * `org/team`, with or without an `@` before it.
     */
    public static function owner(#[SensitiveParameter] string $word): ?Owner
    {
        $name = str_starts_with($word, '@') ? substr($word, 1) : $word;
        if ($name === '' || str_contains($name, '@') || !GitHub::parted($name)) {
            return null;
        }

        return match (substr_count($name, '/')) {
            0 => new Owner(OwnerKind::User, "@{$name}"),
            1 => new Owner(OwnerKind::Team, "@{$name}"),
            default => null,
        };
    }

    /**
     * The rule `line` writes, and the program it matches a path by; null where it holds no word.
     *
     * @return Reason|array{Rule, Program}|null
     */
    private static function rule(#[SensitiveParameter] string $line, int $number, Limits $limits): Reason|array|null
    {
        if (\strlen($line) > $limits->mostLineBytes()) {
            return new Reason(Skip::TooLong, \strlen($line));
        }
        $named = self::words($line);
        $written = array_shift($named);
        if ($written === null) {
            return null;
        }
        if ($named === []) {
            return new Reason(Skip::NoOwner);
        }
        if (\count($named) > $limits->mostOwners()) {
            return new Reason(Skip::TooManyOwners, \count($named));
        }
        $negated = str_starts_with($written, '!');
        $pattern = $negated ? substr($written, 1) : $written;
        try {
            $expression = Go::read("^{$pattern}$");
        } catch (Refused $refused) {
            return new Reason(Skip::Regex, said: $refused->getMessage());
        }
        $program = Program::compile($expression, $limits->mostCompiledLine());
        if ($program === null) {
            return new Reason(Skip::Compiled, $limits->mostCompiledLine());
        }
        $owners = [];
        foreach ($named as $word) {
            $owner = self::owner($word);
            if ($owner !== null) {
                $owners[] = $owner;
            }
        }
        if ($owners === []) {
            return new Reason(Skip::NoOwner);
        }

        return [new Rule($number, $pattern, $negated, $owners), $program];
    }
}
