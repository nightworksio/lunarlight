<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Native\Redact\Keys as NativeKeys;
use Lunarlight\Redact\Internal\KeySets;
use Lunarlight\Redact\Internal\Meaning;
use Lunarlight\Secret\Withholder;
use SensitiveParameter;

/**
 * The keys whose value is removed whatever it contains.
 *
 * A key is compared without regard to case or to `_`, `-` and spaces, so
 * `client_secret`, `Client-Secret` and `clientSecret` are one entry. The sets that
 * ship are separate, so that no list has to lie about what it holds, and
 * {@see Keys::and()} puts them together.
 *
 * Where ext-lunarlight of this version is loaded, a set also holds the extension's, built
 * step by step as this one is, which is the one a {@see Redactor} reads keys by.
 */
final readonly class Keys
{
    private const int WHOLE = 0;
    private const int HOLDING = 1;
    private const int ENDING = 2;
    private const int LAST_WORD = 3;
    /** A word of {@see Keys::settings()} anywhere in a key, whose value goes whatever it says. */
    private const int SETTING = 4;
    /** A word of {@see Keys::settings()} as a word of a key's own. */
    private const int SETTING_WORD = 5;

    /**
     * Each entry as it was written, which is the name a report gives it.
     *
     * @internal
     *
     * @var list<string>
     */
    public array $written;

    /**
     * Where each entry that is a whole key stands among all of them, and the other
     * entries by where they stand. Most names in a text are no key, and are told so
     * without looking at every entry.
     *
     * @var array<string, int>
     */
    private array $whole;

    /** @var array<int, array{int, string}> */
    private array $parts;

    /**
     * @param list<array{int, string, string}> $entries how it is compared, as what, and as it was written
     * @param ?NativeKeys $native the extension's set of the same entries, where it answers
     */
    private function __construct(private array $entries, private ?NativeKeys $native = null)
    {
        $this->written = array_column($entries, 2);
        $whole = $parts = [];
        foreach ($entries as $position => [$how, $plain]) {
            if ($how === self::WHOLE) {
                $whole[$plain] ??= $position;
            } else {
                $parts[$position] = [$how, $plain];
            }
        }
        $this->whole = $whole;
        $this->parts = $parts;
    }

    /** No keys, for a set of one's own. */
    public static function none(): self
    {
        return new self([], Extension::answers('redact') ? NativeKeys::none() : null);
    }

    /**
     * The keys whose value is a credential: `authorization`, `cookie`, `password`,
     * `access_token` and their kind, and every key that ends as one of them does:
     * `DB_PASSWORD`, `stripe_secret_key`.
     */
    public static function credentials(): self
    {
        $entries = self::with([], self::WHOLE, KeySets::CREDENTIALS);
        $entries = self::with($entries, self::ENDING, KeySets::CREDENTIAL_ENDINGS);
        $entries = self::with($entries, self::LAST_WORD, KeySets::CREDENTIAL_LAST_WORDS);

        return new self($entries, Extension::answers('redact') ? NativeKeys::credentials() : null);
    }

    /**
     * The keys whose value is private content rather than a credential.
     *
     * An uploaded document's name is in it because a bank names a statement for the
     * account it covers, so a file's name routinely spells an account number or its
     * holder's name.
     */
    public static function privateContent(): self
    {
        return new self(
            self::with([], self::WHOLE, KeySets::PRIVATE_CONTENT),
            Extension::answers('redact') ? NativeKeys::privateContent() : null,
        );
    }

    /**
     * The keys that name a credential in an application's configuration, read by the
     * words in them: `mail.password`, `APP_KEY`, `relay_credentials`, `SESSION_ID`, `qbt_sid`.
     *
     * The words are the secret package's, which its {@see Withholder} reads a settings line
     * by, so a setting is withheld there exactly where it is redacted here: the words of a
     * credential and of the account it belongs to anywhere in the key, and `sid` as a word of
     * its own, between characters that are no ASCII letter or digit. Each entry is named in
     * lower case.
     *
     * What is under one goes whatever it says, as the withholder takes it: `MYAPP_PASS=12345`
     * and `BACKUP_PASS=ok` go, which under a key of another set are a count and a result of a
     * test and stay.
     *
     * Not part of what a {@see Redactor} is made with, because it is too broad for a
     * log: `token_count` holds one of its words.
     */
    public static function settings(): self
    {
        $held = array_map(strtolower(...), [...Withholder::CREDENTIAL_WORDS, ...Withholder::ACCOUNT_WORDS]);
        $entries = self::with([], self::SETTING, $held);
        $entries = self::with($entries, self::SETTING_WORD, array_map(strtolower(...), Withholder::WHOLE_WORDS));

        return new self($entries, Extension::answers('redact') ? NativeKeys::settings() : null);
    }

    /** These keys, and each of `names`. */
    public function named(string ...$names): self
    {
        return new self(self::with($this->entries, self::WHOLE, $names), $this->native?->named(...$names));
    }

    /** These keys, and every key that has one of `words` anywhere in it. */
    public function holding(string ...$words): self
    {
        return new self(self::with($this->entries, self::HOLDING, $words), $this->native?->holding(...$words));
    }

    /**
     * These keys, and every key that ends with one of `endings`: an ending and not a
     * word, so that `kind` is no `key`.
     */
    public function ending(string ...$endings): self
    {
        return new self(self::with($this->entries, self::ENDING, $endings), $this->native?->ending(...$endings));
    }

    /** These keys and the `others`. */
    public function and(self $others): self
    {
        $native = $this->native !== null && $others->native !== null ? $this->native->and($others->native) : null;

        return new self([...$this->entries, ...$others->entries], $native);
    }

    /**
     * The extension's set of these entries, where this one was made while it answered.
     *
     * @internal
     */
    public function native(): ?NativeKeys
    {
        return $this->native;
    }

    /**
     * Which entry `key` is, the first where it is several.
     *
     * @internal
     */
    public function position(#[SensitiveParameter] string $key): ?int
    {
        $plain = self::plain($key);
        $whole = $this->whole[$plain] ?? null;
        foreach ($this->parts as $position => [$how, $entry]) {
            // A whole key is no part, so no part has its position; and a part after it is
            // never asked for, whether the loop stops there or passes over the rest.
            if ($whole !== null && /* @infection-ignore-all equivalent: a whole key is no part */ $whole < $position) {
                // @infection-ignore-all equivalent: passing over the rest finds the same entry
                break;
            }
            if (self::holds($how, $entry, $key, $plain)) {
                return $position;
            }
        }

        return $whole;
    }

    /**
     * Whether one of {@see Keys::settings()} among these holds `key`, whichever entry is first:
     * its value then goes whatever it says.
     *
     * @internal
     */
    public function isSetting(#[SensitiveParameter] string $key): bool
    {
        $plain = self::plain($key);

        return array_any(
            $this->parts,
            static fn(
                #[SensitiveParameter]
                array $part,
            ): bool => ($part[0] === self::SETTING || $part[0] === self::SETTING_WORD)
                && self::holds($part[0], $part[1], $key, $plain),
        );
    }

    /** Whether the entry `entry`, compared as `how` says, holds `key`, which is `plain` compared. */
    private static function holds(
        int $how,
        #[SensitiveParameter]
        string $entry,
        #[SensitiveParameter]
        string $key,
        #[SensitiveParameter]
        string $plain,
    ): bool {
        return match ($how) {
            self::HOLDING, self::SETTING => str_contains($plain, $entry),
            self::ENDING => str_ends_with($plain, $entry),
            self::SETTING_WORD => \in_array($entry, Pcre::pieces('/[^a-z0-9]+/', strtolower($key)), true),
            default => str_ends_with($plain, $entry)
                && (Meaning::lastWord($key, $entry) || Meaning::account($key)),
        };
    }

    /**
     * `all` and each of `entries`, compared as `how` says. A blank entry is left out: it would
     * be held by every key there is.
     *
     * @param list<array{int, string, string}> $all
     * @param array<string> $entries
     *
     * @return list<array{int, string, string}>
     */
    private static function with(#[SensitiveParameter] array $all, int $how, array $entries): array
    {
        foreach ($entries as $written) {
            $plain = self::plain($written);
            if ($plain !== '') {
                $all[] = [$how, $plain, $written];
            }
        }

        return $all;
    }

    /** `key` as it is compared: in lower case, without what separates its words. */
    private static function plain(#[SensitiveParameter] string $key): string
    {
        return strtolower(str_replace(['_', '-', ' '], '', $key));
    }
}
