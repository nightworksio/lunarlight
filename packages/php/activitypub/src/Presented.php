<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Base64;
use Lunarlight\ActivityPub\Internal\Date;
use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Reference;
use SensitiveParameter;

/**
 * What one signature says of itself, and its bytes: the `Signature` header of the draft RFC 9421
 * came of, `draft-cavage-http-signatures`, read, demanded of and written as
 * `lunarlight-signature`'s `cavage` does. One header of `keyId`, `algorithm`, `headers`,
 * `signature`, `created` and `expires`, made over a signing string of the request's method and
 * path and the headers it names.
 */
final readonly class Presented
{
    /** How much of a `Signature` header a receiver reads by default: 8192 bytes, covering 16 names. */
    public const int MOST = 8192;
    public const int MOST_COVERED = 16;

    private const array SENTENCES = [
        'unsigned' => 'the request carries no Signature header',
        'too_long' => 'the Signature header holds more than the bytes read',
        'malformed' => 'a header is not in its form',
        'algorithm' => 'the signature names an algorithm that is not read',
        'too_many' => 'the signature covers more than the names read',
        'component' => 'the signature covers a name in parentheses that is not known',
        'nothing' => 'the signature covers nothing',
        'key_id' => "the key's id cannot be written in a header",
        'missing' => 'the request has no value that the signature covers',
        'broken' => 'a value the signature covers holds a line break, so it cannot be signed',
        'target' => "the request's target is not an absolute URI with a host and no user information",
        'legacy' => 'the signature covers its own times under an algorithm name older than them',
        'uncovered' => 'the signature does not cover a name the receiver demands',
        'undated' => 'the signature covers no time it was made at',
        'early' => 'the signature was made later than now',
        'expired' => 'the signature has expired',
        'stale' => "the signature was made too long ago, so it is taken for a replay; check that the sender's clock "
            . "and the receiver's are set right",
    ];

    /** The names the draft's registry gives an algorithm, and whether each says which algorithm it is. */
    private const array NAMED = [
        'hs2019' => false,
        'rsa-sha256' => true,
        'hmac-sha256' => true,
        'ecdsa-sha256' => true,
    ];

    /** The latest moment the Rust crate holds, in seconds since 1970. */
    private const int LATEST = 253_402_207_200;

    /**
     * @param list<string> $covered the names covered, in order and in lower case
     * @param ?array{string, int} $created as it is written, which is what is signed, and when that is in milliseconds
     * @param ?array{string, int} $expires likewise
     */
    private function __construct(
        #[SensitiveParameter]
        public string $keyId,
        public ?string $algorithm,
        #[SensitiveParameter]
        public array $covered,
        #[SensitiveParameter]
        public string $signature,
        #[SensitiveParameter]
        private ?array $created,
        #[SensitiveParameter]
        private ?array $expires,
    ) {}

    /**
     * The error of a signature refused for `kind`.
     *
     * @internal
     */
    public static function refusal(string $kind): ActivityPubError
    {
        return ActivityPubError::signature($kind, self::SENTENCES[$kind] ?? $kind);
    }

    /**
     * The signature the `Signature` header of `headers` carries, read within `most` bytes and
     * `most covered` names.
     *
     * @param list<array{string, string}> $headers
     *
     * @internal
     */
    public static function find(#[SensitiveParameter] array $headers, int $most, int $mostCovered): self
    {
        $lines = self::all($headers, 'signature');
        if ($lines === []) {
            throw self::refusal('unsigned');
        }
        if (\count($lines) > 1) {
            throw self::refusal('malformed');
        }

        return self::read($lines[0], $most, $mostCovered);
    }

    /** Whether it covers `name`. */
    public function covers(string $name): bool
    {
        return \in_array($name, $this->covered, true);
    }

    /**
     * The bytes the key signs: a line of `name: value` for each name covered, in order.
     *
     * @param list<array{string, string}> $headers
     *
     * @internal
     */
    public function signingString(
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $target,
        #[SensitiveParameter]
        array $headers,
    ): string {
        return self::stringOf(
            $this->covered,
            $this->algorithm,
            $method,
            $target,
            $headers,
            $this->created,
            $this->expires,
        );
    }

    /**
     * Whether it meets what is demanded of it at `now`, in milliseconds since 1970: it covers
     * `covered`, was not made later than now and has not expired, within `skew`, and was signed no
     * longer ago than `skew`. When it was signed is its `created` where it covers `(created)`, and
     * the request's `Date` where it covers that.
     *
     * @param list<string> $covered
     * @param list<array{string, string}> $headers
     *
     * @internal
     */
    public function meets(
        #[SensitiveParameter]
        array $covered,
        int $skew,
        #[SensitiveParameter]
        array $headers,
        int $now,
    ): void {
        if (!array_all($covered, $this->covers(...))) {
            throw self::refusal('uncovered');
        }
        $created = $this->created[1] ?? null;
        $expires = $this->expires[1] ?? null;
        if ($created !== null && $created > $now + $skew) {
            throw self::refusal('early');
        }
        if ($expires !== null && $expires < $now - $skew) {
            throw self::refusal('expired');
        }
        $signed = match (true) {
            $this->covers('(created)') => $created,
            $this->covers('date') => self::dated($headers),
            default => null,
        };
        if ($signed === null) {
            throw self::refusal('undated');
        }
        if ($signed > $now + $skew) {
            throw self::refusal('early');
        }
        if ($now - $signed - $skew > 0) {
            throw self::refusal('stale');
        }
    }

    /**
     * When the `Date` header of `headers` says the request was made.
     *
     * @param list<array{string, string}> $headers
     */
    private static function dated(#[SensitiveParameter] array $headers): int
    {
        $written = Headers::first($headers, 'date') ?? throw self::refusal('missing');

        return (Utf8::is($written) ? Date::rfc2822(Text::trimmed($written)) : null)
            ?? throw self::refusal('malformed');
    }

    /** The signature `value` writes, read within `most` bytes and `mostCovered` names. */
    private static function read(#[SensitiveParameter] string $value, int $most, int $mostCovered): self
    {
        if (\strlen($value) > $most) {
            throw self::refusal('too_long');
        }
        $parameters = self::parametersOf($value) ?? throw self::refusal('malformed');
        $keyId = $parameters['keyId'] ?? '';
        $signature = Base64::decoded($parameters['signature'] ?? '');
        if ($keyId === '' || $signature === null || $signature === '') {
            throw self::refusal('malformed');
        }
        $name = $parameters['algorithm'] ?? null;
        if ($name !== null && !\array_key_exists($name, self::NAMED)) {
            throw self::refusal('algorithm');
        }
        $created = self::stamp($parameters['created'] ?? null);
        $expires = self::stamp($parameters['expires'] ?? null);
        $unnamed = $created === null ? 'date' : '(created)';
        $names = array_values(array_filter(
            explode(' ', $parameters['headers'] ?? $unnamed),
            static fn(#[SensitiveParameter] string $one): bool => $one !== '',
        ));
        if (\count($names) > $mostCovered) {
            throw self::refusal('too_many');
        }
        if ($names === []) {
            throw self::refusal('nothing');
        }
        $covered = array_map(strtolower(...), $names);
        array_walk($covered, self::coveredOf(...));

        return new self($keyId, $name, $covered, $signature, $created, $expires);
    }

    /**
     * The time `written` says, where it is given: seconds since 1970, with or without a fraction.
     *
     * @return ?array{string, int}
     */
    private static function stamp(#[SensitiveParameter] ?string $written): ?array
    {
        if ($written === null) {
            return null;
        }
        $sound = preg_match('/^(?<seconds>[0-9]+)(?:\.[0-9]+)?$/D', $written, $parts) === 1
            && \strlen(ltrim($parts['seconds'], '0')) <= 12;
        if (!$sound) {
            throw self::refusal('malformed');
        }

        return self::moment($written, (int) $parts['seconds']);
    }

    /**
     * `written`, which says `seconds` since 1970, and when that is in milliseconds; refused past
     * the latest moment the Rust crate holds.
     *
     * @return array{string, int}
     */
    private static function moment(#[SensitiveParameter] string $written, int $seconds): array
    {
        if ($seconds > self::LATEST) {
            throw self::refusal('malformed');
        }

        return [$written, $seconds * 1000];
    }

    /**
     * The parameters of `header`, each a name and its value without its quotes; nothing where it
     * is not a list of them, or names one twice. A header of space alone names none, and is
     * refused where its `keyId` is asked for.
     *
     * @return ?array<string, string>
     */
    private static function parametersOf(string $header): ?array
    {
        $found = [];
        $rest = trim($header, " \t");
        while ($rest !== '') {
            $at = strpos($rest, '=');
            if ($at === false) {
                return null;
            }
            $key = rtrim(substr($rest, 0, $at), " \t");
            if (preg_match('/^[a-zA-Z0-9]+$/D', $key) !== 1 || isset($found["k{$key}"])) {
                return null;
            }
            $after = ltrim(substr($rest, $at + 1), " \t");
            if (str_starts_with($after, '"')) {
                $close = strpos($after, '"', 1);
                if ($close === false) {
                    return null;
                }
                $value = substr($after, 1, $close - 1);
                $after = substr($after, $close + 1);
            } else {
                $end = strcspn($after, ',');
                $value = rtrim(substr($after, 0, $end), " \t");
                $after = substr($after, $end);
                if ($value === '' || strpbrk($value, "\"= \t") !== false) {
                    return null;
                }
            }
            $found["k{$key}"] = $value;
            $rest = ltrim($after, " \t");
            if (str_starts_with($rest, ',')) {
                $rest = ltrim(substr($rest, 1), " \t");
            } elseif ($rest !== '') {
                return null;
            }
        }
        $named = [];
        foreach ($found as $key => $value) {
            $named[substr($key, 1)] = $value;
        }

        return $named;
    }

    /** What `name` names: one of the three in parentheses, or a header by its name. */
    private static function coveredOf(string $name): void
    {
        if (\in_array($name, ['(request-target)', '(created)', '(expires)'], true)) {
            return;
        }
        if (str_starts_with($name, '(')) {
            throw self::refusal('component');
        }
        if (preg_match('/^[a-z0-9!#$%&\'*+\-.^_`|~]+$/D', $name) !== 1) {
            throw self::refusal('malformed');
        }
    }

    /**
     * The signing string of a request for a signature covering `covered`.
     *
     * @param list<string> $covered
     * @param list<array{string, string}> $headers
     * @param ?array{string, int} $created
     * @param ?array{string, int} $expires
     *
     * @internal
     */
    public static function stringOf(
        #[SensitiveParameter]
        array $covered,
        ?string $algorithm,
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $target,
        #[SensitiveParameter]
        array $headers,
        #[SensitiveParameter]
        ?array $created = null,
        #[SensitiveParameter]
        ?array $expires = null,
    ): string {
        if ($covered === []) {
            throw self::refusal('nothing');
        }
        $legacy = $algorithm !== null && (self::NAMED[$algorithm] ?? false);
        $stamped = static function (#[SensitiveParameter] ?string $given) use ($legacy): string {
            if ($legacy) {
                throw self::refusal('legacy');
            }

            return $given === null ? throw self::refusal('missing') : $given;
        };
        $lines = [];
        foreach ($covered as $name) {
            self::coveredOf($name);
            $value = match ($name) {
                '(request-target)' => self::requestTarget($method, $target),
                '(created)' => $stamped($created[0] ?? null),
                '(expires)' => $stamped($expires[0] ?? null),
                default => self::joined($headers, $name),
            };
            if (strpbrk($value, "\r\n") !== false) {
                throw self::refusal('broken');
            }
            $lines[] = "{$name}: {$value}";
        }

        return implode("\n", $lines);
    }

    /**
     * The value `(request-target)` covers: the method in lower case, a space, and the path and the
     * query as they were sent.
     */
    private static function requestTarget(
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $target,
    ): string {
        $split = Reference::split($target);
        [$scheme, $authority, $path, $query] = [$split->scheme, $split->authority, $split->path, $split->query];
        $held = $authority ?? '';
        // A port follows the last colon after the last `]`, which closes an IPv6 literal, and the
        // host before it is not empty: it is where that colon is not the first character.
        $tail = substr($held, (int) strrpos($held, ']'));
        $colon = strrpos($tail, ':');
        $port = $colon === false ? '' : substr($tail, $colon + 1);
        $sound = preg_match('/^[a-zA-Z][a-zA-Z0-9+\-.]*$/D', $scheme ?? '') === 1
            && $authority !== null
            && !str_contains($held, '@')
            && $held !== ''
            && $colon !== 0
            && preg_match('/^[0-9]*$/D', $port) === 1;
        if (!$sound) {
            throw self::refusal('target');
        }
        $path = $path === '' ? '/' : $path;

        return strtolower($method) . ' ' . $path . ($query === null ? '' : "?{$query}");
    }

    /**
     * Every value of the header `name` of `headers`, in any case, in the order they were sent.
     *
     * @param list<array{string, string}> $headers
     *
     * @return list<string>
     *
     * @internal
     */
    public static function all(#[SensitiveParameter] array $headers, string $name): array
    {
        $values = [];
        foreach ($headers as [$held, $value]) {
            if (strcasecmp($held, $name) === 0) {
                $values[] = $value;
            }
        }

        return $values;
    }

    /**
     * Every value of the header `name`, each trimmed and with its folded lines made one, joined by `, `.
     *
     * @param list<array{string, string}> $headers
     */
    private static function joined(#[SensitiveParameter] array $headers, string $name): string
    {
        $values = array_map(
            static fn(#[SensitiveParameter] string $value): string => self::unfolded(trim($value, " \t")),
            self::all($headers, $name),
        );

        return $values === [] ? throw self::refusal('missing') : implode(', ', $values);
    }

    /**
     * `value` with each line break that space follows, and the space around it, made one space.
     *
     * Each break is found from where the fold before it ended, as the Rust crate unfolds a value, so
     * a fold whose space is followed by a break of its own is a second fold, and every byte is read
     * once. The first break that is no fold, a lone carriage return or one no space follows, is
     * left where it is, for the signing string to refuse.
     */
    private static function unfolded(#[SensitiveParameter] string $value): string
    {
        $out = '';
        $from = 0;
        $length = \strlen($value);
        while (($at = $from + strcspn($value, "\r\n", $from)) < $length) {
            // A lone carriage return ends nothing, and is followed by no space where it stands.
            $next = $at + ($value[$at] === "\n" ? 1 : (substr($value, $at, 2) === "\r\n" ? 2 : 0));
            $folded = $next + strspn($value, " \t", $next);
            if ($folded === $next) {
                break;
            }
            $out .= rtrim(substr($value, $from, $at - $from), " \t") . ' ';
            $from = $folded;
        }

        return $out . substr($value, $from);
    }

    /**
     * The `Signature` header of a signature by `keyId` named `algorithm`, covering `covered`, up
     * to its bytes, which `signature` adds once they are made: so a key id that cannot be written
     * in a header is refused before anything is signed.
     *
     * @param list<string> $covered
     *
     * @internal
     */
    public static function header(
        #[SensitiveParameter]
        string $keyId,
        string $algorithm,
        #[SensitiveParameter]
        array $covered,
    ): string {
        if (preg_match('/^[ !#-~]+$/D', $keyId) !== 1) {
            throw self::refusal('key_id');
        }

        return implode(',', [
            "keyId=\"{$keyId}\"",
            "algorithm=\"{$algorithm}\"",
            'headers="' . implode(' ', $covered) . '"',
        ]);
    }

    /**
     * The `Signature` header `header` begins, ended by the bytes `signature`.
     *
     * @internal
     */
    public static function signed(#[SensitiveParameter] string $header, #[SensitiveParameter] string $signature): string
    {
        return "{$header},signature=\"" . base64_encode($signature) . '"';
    }
}
