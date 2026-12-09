<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\OwnerKind;
use SensitiveParameter;

/**
 * The owners a GitLab entry's text names, found as GitLab's `ReferenceExtractor` finds them:
 * anywhere in the text, so a word that names no owner is passed over, and a comment after `#` is
 * read too.
 *
 * @internal
 */
final class References
{
    /** The most characters of an email address's local part GitLab reads. */
    private const int MOST_LOCAL = 100;

    /** The most characters of an email address's domain GitLab reads. */
    private const int MOST_DOMAIN = 255;

    /** The most characters of one part of a group's or a person's path. */
    private const int MOST_PART = 256;

    /** The most parents a group's path names before its last part. */
    private const int MOST_PARENTS = 20;

    /** The characters Ruby's `\w` takes. */
    private const string WORD = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_';

    /** The roles GitLab reads after `@@`. */
    private const array ROLES = ['developer', 'maintainer', 'owner'];

    /**
     * The owners `text` names, as GitLab lists them: each `@name` and `@group/subgroup`, then each
     * `@@role`, then each email address, each once.
     *
     * @return list<Owner>
     */
    public static function owners(#[SensitiveParameter] string $text): array
    {
        $characters = Pcre::pieces('//u', $text);
        $found = [];
        foreach (self::names($characters) as $name) {
            $found[] = new Owner(str_contains($name, '/') ? OwnerKind::Group : OwnerKind::Name, "@{$name}");
        }
        foreach (self::roles($characters) as $role) {
            $found[] = new Owner(OwnerKind::Role, "@@{$role}");
        }
        foreach (self::emails($characters) as $email) {
            $found[] = new Owner(OwnerKind::Email, $email);
        }
        $owners = [];
        foreach ($found as $owner) {
            if (!array_any($owners, $owner->equals(...))) {
                $owners[] = $owner;
            }
        }

        return $owners;
    }

    /**
     * Each `@name` of `characters`, without its `@`, as GitLab's `NAME_REGEXP` finds it: an `@`
     * no word character or `@` stands before, and the longest path of a group or person after it.
     * A path holds no `@`, so no name starts within another.
     *
     * @param list<string> $characters
     *
     * @return list<string>
     */
    public static function names(#[SensitiveParameter] array $characters): array
    {
        $names = [];
        foreach ($characters as $at => $character) {
            if ($character === '@' && self::opens($characters, $at)) {
                $length = self::path(\array_slice($characters, $at + 1));
                if ($length !== null) {
                    $names[] = implode('', \array_slice($characters, $at + 1, $length));
                }
            }
        }

        return $names;
    }

    /**
     * Each `@@role` of `characters`, without its `@@`, as GitLab's `ROLE_REGEXP` finds it:
     * `developer`, `maintainer` or `owner` in any case, an `s` after it or not, and then a space
     * or the end. A role and the space after it hold no `@`, so no role starts within another.
     *
     * @param list<string> $characters
     *
     * @return list<string>
     */
    public static function roles(#[SensitiveParameter] array $characters): array
    {
        $roles = [];
        foreach ($characters as $at => $character) {
            if ($character === '@' && ($characters[$at + 1] ?? null) === '@' && self::opens($characters, $at)) {
                $length = self::role(\array_slice($characters, $at + 2));
                if ($length !== null) {
                    $roles[] = implode('', \array_slice($characters, $at + 2, $length));
                }
            }
        }

        return $roles;
    }

    /**
     * Each email address of `characters`, as GitLab's `EMAIL_REGEXP` finds one: one to 100
     * characters that are no `@` or space, an `@`, and one to 255 more, the last of them a word
     * character, the leftmost first.
     *
     * @param list<string> $characters
     *
     * @return list<string>
     */
    public static function emails(#[SensitiveParameter] array $characters): array
    {
        $emails = [];
        while (($found = self::email($characters)) !== null) {
            [$start, $end] = $found;
            $emails[] = implode('', \array_slice($characters, $start, $end - $start));
            $characters = \array_slice($characters, $end);
        }

        return $emails;
    }

    /** Whether Ruby's `\w` takes `character`. */
    private static function word(#[SensitiveParameter] ?string $character): bool
    {
        return $character !== null && str_contains(self::WORD, $character);
    }

    /** Whether Ruby's `\s` takes `character`. */
    private static function space(#[SensitiveParameter] ?string $character): bool
    {
        return \in_array($character, [' ', "\t", "\n", "\v", "\f", "\r"], true);
    }

    /**
     * Whether an `@` at `at` may begin a reference: no word character and no `@` stands right
     * before it.
     *
     * @param list<string> $characters
     */
    private static function opens(#[SensitiveParameter] array $characters, int $at): bool
    {
        $before = $characters[$at - 1] ?? null;

        return !self::word($before) && $before !== '@';
    }

    /**
     * How many characters the longest path at the start of `characters` is, as GitLab's
     * `FULL_NAMESPACE_FORMAT_REGEX` reads one: up to twenty parts each followed by `/`, then a
     * last part; null where none is.
     *
     * @param list<string> $characters
     */
    private static function path(#[SensitiveParameter] array $characters): ?int
    {
        // The parts that run from here, each with where it starts.
        $parts = [];
        $at = 0;
        while (true) {
            $run = 0;
            while (self::partCharacter($characters[$at + $run] ?? null)) {
                ++$run;
            }
            $parts[] = [$at, $run];
            $after = $at + $run;
            if (\count($parts) > self::MOST_PARENTS || ($characters[$after] ?? null) !== '/') {
                break;
            }
            $at = $after + 1;
        }
        // The parts before the last that stand whole, as each must, being followed by its `/`.
        $whole = 0;
        // The last part is counted too where it stands whole, and passed over as a parent below.
        foreach ($parts as [$from, $run]) {
            if (self::part($characters, $from, $run) !== $run) {
                break;
            }
            ++$whole;
        }
        for ($parents = min($whole, \count($parts) - 1); $parents >= 0; --$parents) {
            [$from, $run] = $parts[$parents];
            $length = self::part($characters, $from, $run);
            if ($length !== null) {
                return $from + $length;
            }
        }

        return null;
    }

    /** Whether a part of a path may hold `character`. */
    private static function partCharacter(#[SensitiveParameter] ?string $character): bool
    {
        return self::word($character) || $character === '.' || $character === '-';
    }

    /**
     * How long the longest part at `from` is, within the `run` of characters a part may hold, as
     * GitLab's `NAMESPACE_FORMAT_REGEX` reads one: two to 256 characters that start with a
     * letter, a digit, `_` or `.` and end with a letter, a digit, `_` or `-`, or one letter, digit
     * or `_`; and never ending in `.git` or `.atom`. Null where none is.
     *
     * @param list<string> $characters
     */
    private static function part(#[SensitiveParameter] array $characters, int $from, int $run): ?int
    {
        if ($run === 0) {
            return null;
        }
        $written = implode('', \array_slice($characters, $from, $run));
        $first = $written[0];
        if (self::word($first) || $first === '.') {
            for ($length = min($run, self::MOST_PART); $length >= 2; --$length) {
                $part = substr($written, 0, $length);
                $last = $part[$length - 1];
                if (
                    (self::word($last) || $last === '-')
                    && !str_ends_with($part, '.git')
                    && !str_ends_with($part, '.atom')
                ) {
                    return $length;
                }
            }
        }

        return self::word($first) ? 1 : null;
    }

    /**
     * How long the role at the start of `characters` is, its `s` included.
     *
     * @param list<string> $characters
     */
    private static function role(#[SensitiveParameter] array $characters): ?int
    {
        $ends = static fn(int $length): bool => !isset($characters[$length]) || self::space($characters[$length]);
        foreach (self::ROLES as $name) {
            $length = \strlen($name);
            $written = implode('', \array_slice($characters, 0, $length));
            if (\count(\array_slice($characters, 0, $length)) !== $length || strcasecmp($written, $name) !== 0) {
                continue;
            }
            if (\in_array($characters[$length] ?? null, ['s', 'S'], true) && $ends($length + 1)) {
                return $length + 1;
            }

            return $ends($length) ? $length : null;
        }

        return null;
    }

    /**
     * Where the leftmost email address of `characters` starts and ends.
     *
     * @param list<string> $characters
     *
     * @return ?array{int, int}
     */
    private static function email(#[SensitiveParameter] array $characters): ?array
    {
        $free = static fn(
            #[SensitiveParameter]
            ?string $character,
        ): bool => $character !== null && $character !== '@'
            && !self::space($character);
        foreach (array_keys($characters) as $start) {
            // A local part longer than the most read is no `@` away from here, and is read from
            // a later start.
            $local = 0;
            while ($local < self::MOST_LOCAL && $free($characters[$start + $local] ?? null)) {
                ++$local;
            }
            $at = $start + $local;
            if ($local === 0 || ($characters[$at] ?? null) !== '@') {
                continue;
            }
            $run = 0;
            while ($run < self::MOST_DOMAIN && $free($characters[$at + 1 + $run] ?? null)) {
                ++$run;
            }
            for ($length = $run; $length >= 1; --$length) {
                if (self::word($characters[$at + $length])) {
                    return [$start, $at + 1 + $length];
                }
            }
        }

        return null;
    }
}
