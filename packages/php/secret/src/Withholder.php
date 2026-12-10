<?php

declare(strict_types=1);

namespace Lunarlight\Secret;

use Closure;
use InvalidArgumentException;
use Lunarlight\Bytes\Bounds;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Secret\Internal\Address;
use Lunarlight\Secret\Internal\Jwts;
use Lunarlight\Secret\Internal\Names;
use SensitiveParameter;

/**
 * Keeping a credential out of anything an operator is shown.
 *
 * A service that fails while authenticating says so with the credential in hand, and that
 * sentence becomes an error's detail, a condition, and a notification. So the withholding
 * happens at the one place every such sentence passes through, rather than at the dozens of
 * places that produce them.
 *
 * Two shapes arrive here and they are told apart by shape. A settings line is a name, a
 * separator and a value, and its name is one word with a value after it rather than a
 * clause. A sentence has a colon in it because English does, and reading the front of a
 * sentence as the name of what follows deletes the diagnosis instead of the credential. So
 * where there is a name, the name decides and withholding is the default
 * ({@see Withholder::withheldBy()}, with the caller's allow-list). Where there is none, only
 * the narrow rules that read as configuration wherever they appear fire
 * ({@see Withholder::withheld()}).
 *
 * What a caller chooses is the list and the marker, never the splitting: one line cannot be
 * read as a setting on one surface and as a sentence on another. Text that is not UTF-8 is
 * read with each piece that is not replaced by U+FFFD.
 */
final readonly class Withholder
{
    /**
     * What is shown in place of a value unless a project words it otherwise: the marker of the
     * secret package, so a scan for it finds what any component took out.
     */
    public const string REDACTED = Secret::REDACTED;

    /**
     * The one rule a JWT is told by, as a pattern PCRE, JavaScript and Rust read alike: what may
     * stand before it, then the token itself as the first group. It is the Rust crate's, which
     * `lunarlight-redact` takes as its `jwt` shape, so a token is the same token to every reader.
     *
     * - The header is a JSON object, which every JOSE library writes opening `{"`, so it starts
     *   `eyJ`. It names its algorithm, so it is at least `{"alg":""}`, fourteen characters: `eyJ`
     *   and eleven more, which keeps out a short word that happens to start `eyJ`. A header whose
     *   JSON opens with white space (`eyAi`) is not taken: no JOSE library writes one, and a start
     *   widened to every encoding of `{` would take in words of prose.
     * - A signed token is the header, the payload and the signature. The payload of a JWT is its
     *   claims, a JSON object (RFC 7519, section 7.2), so it starts `eyJ` too; that second anchor
     *   keeps a dotted name after a header out, so no part needs a length of its own. The
     *   signature may be empty: an unsecured JWT still carries the claims somebody presents.
     * - An encrypted token is the header and four parts: the encrypted key, empty where the key is
     *   agreed beforehand (`dir`, ECDH-ES), then the initialization vector, the ciphertext and the
     *   tag, none of them empty. Five parts are what tell one, and it is tried first, so that no
     *   two of its parts are left showing.
     * - What stands before it is the start, a byte base64url does not write, or an escape, `\n`,
     *   `\r`, `\t` or a percent-encoded byte: a token logged inside a JSON string or a URL follows
     *   one, and the escape's last characters are base64url's own.
     * - It ends at its last part: a full stop after it is the sentence's.
     *
     * Each place a search may start reads at most five parts, so the time stays linear in the
     * text, also where PCRE goes back to try another way.
     */
    public const string JWT = '(?:^|[^A-Za-z0-9_-]|\\\\[nrt]|%[0-9A-Fa-f]{2})'
        . '(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+'
        . '|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))';

    /**
     * The words that name a credential itself: a setting called by one is secret, and a path
     * segment after one is the credential it names.
     *
     * With {@see Withholder::ACCOUNT_WORDS} and {@see Withholder::WHOLE_WORDS} they are the one
     * rule for a setting's name that holds a credential, which {@see Withholder::isSecret()}
     * answers and the redact package reads an application's settings by.
     */
    public const array CREDENTIAL_WORDS = ['KEY', 'PASS', 'SECRET', 'TOKEN', 'PRIVATE', 'CREDENTIAL', 'BEARER'];

    /**
     * The words that name the account or the sign-in a credential belongs to: a setting called
     * by one is secret too. A path segment after one is not withheld, because a path names
     * accounts and sign-ins by their routes.
     */
    public const array ACCOUNT_WORDS = ['AUTH', 'USER', 'SESSION', 'COOKIE'];

    /**
     * Names that are a credential only as a whole word, being too short to look for inside a
     * longer one: a session cookie is called `SID`, and `INSIDE` is not one; PHP calls its own
     * `PHPSESSID`, which holds no word of the lists above. A word of a name is what stands
     * between characters that are no ASCII letter or digit.
     */
    public const array WHOLE_WORDS = ['SID', 'PHPSESSID'];

    private function __construct(
        /** What is shown in place of a value. */
        public string $marker,
    ) {}

    /** The rules, showing {@see Withholder::REDACTED} in place of a value. */
    public static function standard(): self
    {
        return new self(self::REDACTED);
    }

    /**
     * The rules, showing `marker` in place of a value. Null where the marker is empty or only
     * white space: a value replaced by nothing reads as a value that was never there, and a
     * later pass could not tell what an earlier one had taken.
     */
    public static function marking(string $marker): ?self
    {
        return Text::trimmed($marker) === '' ? null : new self($marker);
    }

    /**
     * Whether a setting's value must be withheld when configuration is displayed: its name holds
     * one of {@see Withholder::CREDENTIAL_WORDS} or {@see Withholder::ACCOUNT_WORDS} anywhere, read
     * without its `_`, `-` and spaces as the redact package reads a key, or one of
     * {@see Withholder::WHOLE_WORDS} as a word of its own, without regard to case.
     */
    public static function isSecret(string $name): bool
    {
        return Names::isSecret($name);
    }

    /**
     * `name` as a setting's name or a key is compared: in lower case, without the `_`, `-` and
     * spaces that part its words, so `TO_KEN`, `to-ken` and `token` are one name.
     * {@see Withholder::isSecret} and the redact package both read a name through it, so a name is
     * withheld exactly where it is redacted.
     */
    public static function plainName(#[SensitiveParameter] string $name): string
    {
        return strtolower(str_replace(['_', '-', ' '], '', $name));
    }

    /**
     * Where a URL carries a login in front of its host: what stands before `://`, the login,
     * and the rest of the value from its `@` on.
     *
     * @return array{string, string, string}|null
     */
    public static function login(#[SensitiveParameter] string $value): ?array
    {
        return Address::login($value);
    }

    /**
     * One line of prose as it is safe to show, with the marker words answering about names.
     *
     * The door for text no allow-list can answer for: the technical detail under an error, a
     * condition, a log line quoted back.
     */
    public function withheld(#[SensitiveParameter] string $line): string
    {
        return $this->withheldBy($line, static fn(string $name): bool => !Names::isSecret($name));
    }

    /**
     * Every line of `text`, each withheld where it carries a credential, joined with a line
     * feed. A line ends at a line feed, and a carriage return before it belongs to the ending.
     */
    public function withheldText(#[SensitiveParameter] string $text): string
    {
        $lines = explode("\n", $text);
        $last = array_pop($lines);
        $lines = Lists::map(
            static fn(
                #[SensitiveParameter]
                string $line,
            ): string => str_ends_with($line, "\r") ? substr($line, 0, -1) : $line,
            $lines,
        );
        if ($last !== '') {
            $lines[] = $last;
        }

        return implode("\n", array_map($this->withheld(...), $lines));
    }

    /**
     * At most `most` characters of `said`, withheld before it is cut, so that a credential the
     * cut goes through is withheld whole: a URL's password is known by the `@` after it, which a
     * cut before it takes away. A character is a Unicode scalar value, of `said` read as UTF-8.
     *
     * A credential that starts inside the excerpt ends within a few hundred characters of it,
     * so four times as many, and 1024 at the least, are withheld before the cut. The cut is
     * withheld again: what reads as a sentence whole, such as `token: a b`, can read as a
     * credential cut short, and is withheld as one, which may make the excerpt longer.
     *
     * @throws InvalidArgumentException where `most` is negative, which no count is
     */
    public function excerpt(#[SensitiveParameter] string $said, int $most): string
    {
        $most = Bounds::count($most);
        $said = Utf8::lossy($said);
        // No text has more characters than bytes, so a larger `most` keeps no more of it.
        $read = Utf8::first($said, max(4 * min($most, \strlen($said)), 1024));

        return $this->withheldText(Utf8::first($this->withheldText($read), $most));
    }

    /**
     * One line as it is safe to show: a setting whose name is not vouched for keeps its name
     * and loses its value.
     *
     * The separator is whichever of `:` or `=` comes first, because either can appear inside
     * the other's value, and splitting on the later one would leave part of the value in the
     * name. What stands before it is taken as a name only where it is one, and only where what
     * follows is a value rather than a clause; a sentence is read for the credentials inside it
     * instead. `vouchedFor` says which names keep their values.
     *
     * @param Closure(string): bool $vouchedFor
     */
    public function withheldBy(#[SensitiveParameter] string $line, Closure $vouchedFor): string
    {
        // A JWT is known by its shape wherever it stands, before the line is read for a name: no
        // list vouches for one.
        $line = Jwts::withheld(Utf8::lossy($line), $this->marker);
        $at = strcspn($line, ':=');
        if ($at === \strlen($line)) {
            return $line;
        }
        $name = substr($line, 0, $at);
        $separator = $line[$at];
        $value = substr($line, $at + 1);
        // A name with nothing after it opens a block rather than setting a value, and a value
        // an earlier pass withheld has nothing left to take.
        if (Text::trimmed($value) === '' || $this->alreadyWithheld($value)) {
            return $line;
        }
        $named = Text::trimmed($name);
        if (Names::hidesTheLine($named)) {
            return "{$name}{$separator} {$this->marker}";
        }
        if (!Names::readsAsName($named) || !Names::readsAsSetting($named, $value) || $vouchedFor($named)) {
            // Not a setting line, or one whose value is vouched for: prose can still carry a
            // credential, and so can a value that is an address.
            return $this->withheldWithin($line);
        }

        return "{$name}{$separator} {$this->marker}";
    }

    /**
     * A value with anything after its question mark withheld.
     *
     * A service's address is worth showing and the key riding in its query string is not, and
     * which parameter holds it is the service's to name. A query nobody reads is a smaller loss
     * than a key everybody can.
     */
    public function withoutQuery(#[SensitiveParameter] string $value): string
    {
        $value = Utf8::lossy($value);
        $cut = Text::cut($value, '?');

        return $cut === null ? $value : "{$cut[0]}?{$this->marker}";
    }

    /**
     * A value with every place a URL can carry a credential in withheld: the query, a fragment
     * of parameters, the login in front of each host, and a path segment that is a key.
     *
     * The login goes whole, because a service reached as `https://<token>@host` authenticates
     * by the name alone, and every address in the value loses its own, since a value can be a
     * list of addresses or carry one inside another's path. A path segment goes where the one
     * in front of it names a credential, and where it is long and dense enough to read as one
     * on its own.
     */
    public function withoutCredentials(#[SensitiveParameter] string $value): string
    {
        return $this->withoutFragment($this->withoutQuery($this->addressed(Utf8::lossy($value))));
    }

    /**
     * A value with a fragment of parameters withheld wholesale, as a query is: a sign-in hands its
     * token back to a page after the `#`. Only in an address, and only where the fragment holds a
     * parameter, since `#top` and `#/settings` are a place on a page.
     */
    private function withoutFragment(#[SensitiveParameter] string $value): string
    {
        $cut = Text::cut($value, '#');

        return $cut !== null && str_contains($cut[0], '://') && str_contains($cut[1], '=')
            ? "{$cut[0]}#{$this->marker}"
            : $value;
    }

    /** The value with the login and the path keys of its addresses withheld. */
    private function addressed(#[SensitiveParameter] string $value): string
    {
        return $this->withoutPathKeys($this->withoutLogins($value));
    }

    /** The value with the login in front of every host in it withheld. */
    private function withoutLogins(#[SensitiveParameter] string $value): string
    {
        $shown = '';
        $rest = $value;
        while (($found = Text::cut($rest, '://')) !== null) {
            [$before, $after] = $found;
            $at = Address::loginEnds($after);
            $shown .= $at === null ? "{$before}://" : "{$before}://{$this->marker}";
            $rest = $at === null ? $after : substr($after, $at);
        }

        return $shown . $rest;
    }

    private function withoutPathKeys(#[SensitiveParameter] string $value): string
    {
        $parts = Address::parts($value);
        if ($parts === null) {
            return $value;
        }
        [$scheme, $authority, $path, $tail] = $parts;
        $afterAName = false;
        $segments = [];
        foreach (explode('/', $path) as $segment) {
            $named = Names::namesAKey($segment);
            $keyed = ($afterAName && !$named) || Address::readsAsKey($segment);
            $afterAName = $named;
            $segments[] = $keyed && $segment !== '' && !$this->alreadyWithheld($segment) ? $this->marker : $segment;
        }

        return "{$scheme}://{$authority}/" . implode('/', $segments) . $tail;
    }

    /**
     * Whether what stands after a separator is the marker itself, left by an earlier pass. The
     * front of the marker is the marker, so a marker of several words is not withheld in half.
     */
    private function alreadyWithheld(#[SensitiveParameter] string $value): bool
    {
        return str_starts_with($this->marker, Text::trimmed($value));
    }

    /**
     * A line of prose, with any credential embedded in it withheld: a header whose value is a
     * credential takes the rest of the line, a token that is a whole setting or carries a query
     * or a login loses those, and `api_key: abc123` loses the token after a name spelled like a
     * field. The line is rebuilt from its words only where something was withheld.
     *
     * The rules for one word are applied in turn, each to what the one before it left, rather
     * than the first that matches answering alone: each shows the rest of the word as it was
     * written, and the rest can hold what another rule is for. In
     * `https://ana:<password>@host/v1?apikey=<key>` the setting rule shows everything in front of
     * its equals sign as a name, password and all. So the address rules go first, the setting
     * rule next, then each pair of the word, since the setting rule reads only its first name,
     * and the query and fragment rules last, which leaves nothing for a second pass to take.
     */
    private function withheldWithin(#[SensitiveParameter] string $line): string
    {
        $safe = [];
        $redactNext = false;
        foreach (Text::words($line) as $token) {
            if ($redactNext) {
                $redactNext = false;
                $safe[] = $this->alreadyWithheld($token) ? $token : $this->marker;
                continue;
            }
            $name = str_ends_with($token, ':') ? substr($token, 0, -1) : null;
            if ($name !== null && Names::hidesTheLine($name)) {
                $safe[] = $token;
                $safe[] = $this->marker;
                break;
            }
            $addressed = $this->addressed($token);
            $set = $this->joined($addressed) ?? $addressed;
            $paired = $this->paired($set);
            $shown = $this->withoutFragment($this->queried($paired) ?? $paired);
            if ($shown !== $token) {
                $safe[] = $shown;
                continue;
            }
            $redactNext = $name !== null && Names::isSecret($name) && Names::namesAField($name);
            $safe[] = $token;
        }
        $rebuilt = implode(' ', $safe);

        return str_contains($rebuilt, $this->marker) ? $rebuilt : $line;
    }

    /**
     * One token that is a whole setting, `api_key=abc123` or `api_key:abc123`, withheld.
     *
     * The value starts at the first `:` or `=` whose name is secret, whichever of the two that
     * is: a key in base64 ends on `=`, and the colon after an address's scheme names nothing
     * while an equals sign further on does.
     */
    private function joined(#[SensitiveParameter] string $token): ?string
    {
        $separators = [];
        foreach ([strpos($token, ':'), strpos($token, '=')] as $separator) {
            if ($separator !== false) {
                $separators[] = $separator;
            }
        }
        sort($separators);
        foreach ($separators as $at) {
            $name = substr($token, 0, $at);
            if (Names::isSecret($name)) {
                $value = substr($token, $at + 1);

                return $value !== '' && !$this->alreadyWithheld($value)
                    ? $name . $token[$at] . $this->marker
                    : null;
            }
        }

        return null;
    }

    /**
     * A word of pairs, `a=1&token=<token>`, with the value of every pair whose name is secret
     * withheld: each piece between `&` or `;` is asked as a setting of its own.
     */
    private function paired(#[SensitiveParameter] string $word): string
    {
        return Pcre::replacedBy('/[^&;]+/', fn(
            #[SensitiveParameter]
            array $pair,
        ): string => $this->joined($pair[0]) ?? $pair[0], $word);
    }

    /**
     * One token carrying a query string, with the query withheld wholesale, and asked after the
     * joined shapes: a key is reached by name only where it is the first parameter. A question
     * mark with nothing that reads as a parameter after it is somebody asking a question.
     */
    private function queried(#[SensitiveParameter] string $token): ?string
    {
        $cut = Text::cut($token, '?');

        return $cut !== null && str_contains($cut[1], '=') ? $this->withoutQuery($token) : null;
    }
}
