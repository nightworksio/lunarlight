<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Redact\Keys;
use SensitiveParameter;

/**
 * Credentials on a command line, for one line.
 *
 * A flag is only read where a word starts, and no further than the word after it. So
 * each word is looked at for itself and for the flag before it.
 *
 * @internal
 */
final class Flags
{
    /** Flags that take a user and a password, `name:password`. */
    public const array LOGINS = ['-u', '-U', '--user', '--proxy-user'];

    /** Commands whose `-p` has the password right after it, with no space. */
    public const array DATABASES = [
        'mysql', 'mysqldump', 'mysqladmin', 'mysqlimport', 'mariadb', 'mariadb-dump', 'mariadb-admin',
    ];

    /** What a flag ends at. */
    private const string FLAG_END = Scan::WORD_END . '=,';

    /** What is between a flag and its argument. */
    private const string GAP = Scan::WORD_END . ',';

    /** Words between two flags that a sentence is about. */
    public const array BETWEEN = [
        'or', 'and', 'with', 'without', 'before', 'after', 'not', 'plus', 'to', 'from',
    ];

    /**
     * Which commands the line has in it. Read once for the whole line, and not before a
     * flag has made them matter.
     *
     * @var array<string, bool>
     */
    private array $commands = [];

    public function __construct(private readonly Keys $keys) {}

    /**
     * The value of the flag that starts at `at`, where it is one that has a credential.
     *
     * @return ?array{int, int, int}
     */
    public function read(#[SensitiveParameter] string $line, int $at): ?array
    {
        if ($at > 0 && strcspn($line, Scan::WORD_END, $at - 1, 1) === 1) {
            return null;
        }
        $flag = substr($line, $at, strcspn($line, self::FLAG_END, $at));
        $end = $at + \strlen($flag);
        // Its dashes are no part of a key's name, which leaves out what separates words.
        $named = Words::key($flag, $this->keys);
        if ($named !== null) {
            $value = $this->named($line, $end);

            return $value === null ? null : [$named[0], ...$value];
        }
        $short = strtolower(substr($flag, 0, 2));
        $value = match (true) {
            \in_array(strtolower($flag), self::LOGINS, true) => $this->login($line, $end),
            $short === '-u' => $this->login($line, $at + 2),
            str_starts_with($flag, '-p') => $this->password($line, $at + 2, $flag === '-p'),
            default => null,
        };
        $key = $value === null ? null : $this->keys->position('password');

        return $value === null || $key === null ? null : [$key, ...$value];
    }

    /**
     * The value after a flag that is named for a key and ends at `end`.
     *
     * @return ?array{int, int}
     */
    private function named(#[SensitiveParameter] string $line, int $end): ?array
    {
        $argument = $this->argument($line, $end);
        if ($argument === null || $argument[0] === $end) {
            return null;
        }
        [$start, $quoted] = $argument;
        if ($quoted !== null) {
            return $quoted;
        }
        $word = $this->word($line, $start);
        if ($word === null) {
            return null;
        }
        $text = substr($line, $start, $word[1] - $start);
        $flag = ($line[$word[1] + strspn($line, Scan::SPACE, $word[1])] ?? '') === '-';
        $told = Words::random($text) || ($flag && !\in_array(strtolower($text), self::BETWEEN, true));

        return $told ? $word : null;
    }

    /**
     * The `name:password` after a flag that ends at `end`.
     *
     * @return ?array{int, int}
     */
    private function login(#[SensitiveParameter] string $line, int $end): ?array
    {
        $value = $this->value($line, $end);
        if ($value === null) {
            return null;
        }
        $password = strstr(substr($line, $value[0], $value[1] - $value[0]), ':');
        if ($password === false || !Words::real($password, 1, \strlen($password))) {
            return null;
        }
        $password = substr($password, 1);
        $told = \strlen($password) >= Words::SHORTEST_PASSWORD && Words::random($password);

        return $told || $this->has($line, ['curl']) ? $value : null;
    }

    /**
     * The password after a `-p` that ends at `end`, and is a flag `alone` or has
     * something right after it.
     *
     * @return ?array{int, int}
     */
    private function password(#[SensitiveParameter] string $line, int $end, bool $alone): ?array
    {
        if (!$this->has($line, ['sshpass']) && ($alone || !$this->has($line, self::DATABASES))) {
            return null;
        }

        return $this->value($line, $end);
    }

    /**
     * The argument after a flag that ends at `end`, as it is.
     *
     * @return ?array{int, int}
     */
    private function value(#[SensitiveParameter] string $line, int $end): ?array
    {
        $argument = $this->argument($line, $end);

        return $argument === null ? null : $argument[1] ?? $this->word($line, $argument[0]);
    }

    /**
     * Where the argument starts after a flag that ends at `end`, and where it is between
     * its quotes, if it has any. As a command line writes it, and as a list does:
     * `["--password", "…"]`.
     *
     * @return ?array{int, ?array{int, int}}
     */
    private function argument(#[SensitiveParameter] string $line, int $end): ?array
    {
        $gap = strspn($line, self::GAP, $end);
        $start = $end + $gap;
        if (($line[$start] ?? '-') === '-') {
            return null;
        }
        $quote = \strlen(rtrim(substr($line, $end, $gap), '"\'\\'));

        return [$start, $quote > 0 ? Scan::quoted($line, $end + $quote) : null];
    }

    /**
     * The word that starts at `start`, where it can be a value.
     *
     * @return ?array{int, int}
     */
    private function word(#[SensitiveParameter] string $line, int $start): ?array
    {
        $end = $start + strcspn($line, Scan::WORD_END, $start);

        return Words::real($line, $start, $end) ? [$start, $end] : null;
    }

    /** @param list<string> $commands */
    private function has(#[SensitiveParameter] string $line, #[SensitiveParameter] array $commands): bool
    {
        return $this->commands[$commands[0]] ??= preg_match(
            '~(?<![^ \t"\'\\\\/;|&($`])(?:' . implode('|', $commands) . ')(?![^ \t"\'\\\\/;|&($`])~i',
            $line,
        ) !== 0;
    }
}
