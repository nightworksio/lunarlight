<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Text;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\OwnerKind;
use Lunarlight\Codeowners\Reason;
use Lunarlight\Codeowners\Rule;
use Lunarlight\Codeowners\Skip;
use Lunarlight\Codeowners\Skipped;
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use SensitiveParameter;

/**
 * A file as GitHub reads it.
 *
 * GitHub's patterns follow gitignore, with what GitHub documents as not working left out: a
 * pattern starting with `!` or `\#`, and `[ ]`. A `\` is left out too, as GitHub reads no
 * escape. A line GitHub cannot read is skipped whole, and so is one that names an owner GitHub
 * does not read.
 *
 * @internal
 */
final class GitHub
{
    /** What begins a comment, a whole line's or the rest of one's after its pattern. */
    private const string COMMENT = '#';

    /** `text`, which is UTF-8, read as GitHub reads it. */
    public static function read(#[SensitiveParameter] string $text, Limits $limits): Parts
    {
        $parts = new Parts();
        foreach (Lines::of($text) as $at => $line) {
            $number = $at + 1;
            $read = self::rule($line, $limits);
            if ($read instanceof Reason) {
                $parts->skipped[] = new Skipped($number, $read);
            } elseif ($read !== null) {
                [$pattern, $owners, $globs] = $read;
                $parts->rules[] = new Rule($number, $pattern, false, $owners);
                $parts->matchers[] = $globs;
            }
        }

        return $parts;
    }

    /**
     * The owner `word` names, where GitHub reads one: `@login`, `@org/team` or an email address.
     */
    public static function owner(#[SensitiveParameter] string $word): ?Owner
    {
        if (!str_starts_with($word, '@')) {
            return self::email($word) ? new Owner(OwnerKind::Email, $word) : null;
        }
        $name = substr($word, 1);
        if (str_contains($name, '@') || !self::parted($name)) {
            return null;
        }

        return match (substr_count($name, '/')) {
            0 => new Owner(OwnerKind::User, $word),
            1 => new Owner(OwnerKind::Team, $word),
            default => null,
        };
    }

    /** Whether `name` is written, and each of its `/`-parted parts is. */
    public static function parted(string $name): bool
    {
        return !\in_array('', explode('/', $name), true);
    }

    /**
     * The rule `line` writes, its pattern, owners and globs; null where it is blank or a comment.
     *
     * @return Reason|array{string, list<Owner>, list<Glob>}|null
     */
    private static function rule(#[SensitiveParameter] string $line, Limits $limits): Reason|array|null
    {
        if (\strlen($line) > $limits->mostLineBytes()) {
            return new Reason(Skip::TooLong, \strlen($line));
        }
        $words = Text::words($line);
        $pattern = array_shift($words);
        if ($pattern === null || str_starts_with($pattern, self::COMMENT)) {
            return null;
        }
        $named = [];
        foreach ($words as $word) {
            if (str_starts_with($word, self::COMMENT)) {
                break;
            }
            $named[] = $word;
        }
        if (\count($named) > $limits->mostOwners()) {
            return new Reason(Skip::TooManyOwners, \count($named));
        }
        $globs = self::globs($pattern);
        if ($globs instanceof Reason) {
            return $globs;
        }
        $owners = [];
        foreach ($named as $word) {
            $owners[] = self::owner($word) ?? new Reason(Skip::NotAnOwner, said: $word);
        }
        $refused = array_find($owners, static fn(Owner|Reason $owner): bool => $owner instanceof Reason);
        if ($refused instanceof Reason) {
            return $refused;
        }

        return [$pattern, array_values(array_filter($owners, static fn(Owner|Reason $owner): bool => $owner instanceof Owner)), $globs];
    }

    /**
     * The globs a path matches `pattern` by, any one of them, following gitignore: a `/` first or
     * within anchors it at the root, and otherwise it matches at any depth; `**` stands for any
     * directories; a `/` last takes everything within; a last segment `*` takes only the files
     * directly within; and any other pattern takes the path it names and everything within it.
     *
     * @return list<Glob>|Reason
     */
    public static function globs(#[SensitiveParameter] string $pattern): array|Reason
    {
        $refused = match (true) {
            str_starts_with($pattern, '!') => Skip::Negated,
            str_starts_with($pattern, '\#') => Skip::EscapedComment,
            str_contains($pattern, '[') => Skip::Bracket,
            str_contains($pattern, '\\') => Skip::Escape,
            default => null,
        };
        if ($refused !== null) {
            return new Reason($refused);
        }
        $rooted = str_starts_with($pattern, '/');
        $body = $rooted ? substr($pattern, 1) : $pattern;
        $directory = str_ends_with($body, '/');
        $body = $directory ? substr($body, 0, -1) : $body;
        $segments = explode('/', $body);
        if (\in_array('', $segments, true)) {
            return new Reason(Skip::NoPath);
        }
        $anchored = $rooted || \count($segments) > 1 ? $body : "**/{$body}";
        $within = "{$anchored}/**";
        $written = match (true) {
            $directory => [$within],
            end($segments) === '*' => [$anchored],
            default => [$anchored, $within],
        };
        try {
            return array_map(Glob::new(...), $written);
        } catch (GlobError) {
            return new Reason(Skip::PatternTooLong);
        }
    }

    /** Whether `word` is an email address: something, an `@`, and a domain, with no `/`. */
    private static function email(#[SensitiveParameter] string $word): bool
    {
        $at = strpos($word, '@');
        if ($at === false) {
            return false;
        }
        $domain = substr($word, $at + 1);

        return $at > 0 && $domain !== '' && !str_contains($domain, '@') && !str_contains($word, '/');
    }
}
