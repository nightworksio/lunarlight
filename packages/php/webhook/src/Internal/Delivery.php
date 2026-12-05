<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use SensitiveParameter;

/**
 * A delivery, as it was received, read by its vendor's scheme and not yet believed.
 *
 * @internal
 */
final readonly class Delivery
{
    /**
     * The most signatures of one delivery that are tried. A vendor sends one for each key it is
     * replacing, and everything past that only costs time.
     */
    private const int MOST_SIGNATURES = 16;

    /** The query parameter that holds the hash of a body that is no form. */
    private const string BODY_HASH = 'bodySHA256';

    /** What HubSpot decodes in the query before it signs it, and nothing else. */
    private const array DECODED = [
        '%3A' => ':',
        '%2F' => '/',
        '%3F' => '?',
        '%40' => '@',
        '%21' => '!',
        '%24' => '$',
        '%27' => "'",
        '%28' => '(',
        '%29' => ')',
        '%2A' => '*',
        '%2C' => ',',
        '%3B' => ';',
    ];

    /** The last second there is a date for: the end of the year 9999, wherever one is. */
    private const int LAST_SECOND = 253_402_207_200;

    /** @param array<array<?string>|string> $headers */
    public function __construct(
        private Scheme $scheme,
        #[SensitiveParameter]
        private array $headers,
        #[SensitiveParameter]
        private string $body,
        private ?Sent $sent,
    ) {}

    /**
     * What the delivery claims.
     *
     * @throws Refused where it does not carry that, or not in its form
     */
    public function claim(): Claim
    {
        $header = $this->scheme->header;
        $split = $this->split($this->carried());
        $signatures = [];
        foreach (\array_slice($split[1] ?? [], 0, self::MOST_SIGNATURES) as $written) {
            $signature = Text::decoded($this->scheme->encoding, $written) ?? '';
            if ($signature !== '') {
                $signatures[] = $signature;
            }
        }
        if ($split === null || $signatures === []) {
            throw new Refused(Reason::Malformed, $header);
        }
        $time = $split[0];
        $at = null;
        if ($this->scheme->time !== null) {
            $from = $this->scheme->time->header;
            $time = $from === null ? $time : Headers::one($this->headers, $from);
            $at = self::instant($time, $this->scheme->time->perSecond) ?? throw new Refused(Reason::Malformed, $from ?? $header);
        }

        return new Claim($signatures, $time, $at, $this->scheme->id === null ? null : $this->id($this->scheme->id));
    }

    /** Whether the scheme's signature covers what this delivery does not say. */
    public function unaddressed(): bool
    {
        return $this->sent === null && array_any(
            $this->scheme->content,
            static fn(Part|string $part): bool => \in_array($part, [Part::Method, Part::Url, Part::DecodedUrl], true),
        );
    }

    /** Whether the address names another body than the one that came. */
    public function anotherBody(): bool
    {
        $hash = \in_array(Part::Fields, $this->scheme->content, true) ? $this->bodyHash() : null;

        return $hash !== null && !hash_equals(hash('sha256', $this->body), strtolower($hash));
    }

    /**
     * The bytes that were signed, if `key` signed them. Nothing where the signature covers the id of
     * a key that has none.
     */
    public function content(#[SensitiveParameter] Claim $claim, Key $key): ?string
    {
        $content = '';
        foreach ($this->scheme->content as $part) {
            $piece = match ($part) {
                Part::Body => $this->body,
                Part::Time => $claim->time,
                Part::Id => $claim->id,
                Part::KeyId => $key->id,
                Part::Method => $this->sent?->method,
                Part::Url => $this->sent?->expose(),
                Part::DecodedUrl => self::decodedUrl((string) $this->sent?->expose()),
                Part::Fields => $this->bodyHash() === null ? $this->fields() : '',
                default => $part,
            };
            if ($piece === null) {
                return null;
            }
            $content .= $piece;
        }

        return $content;
    }

    /**
     * The text the proof is in.
     *
     * @throws Refused
     */
    private function carried(): string
    {
        $header = $this->scheme->header;
        if ($this->scheme->carried === Carried::Several) {
            $copies = Headers::all($this->headers, $header);

            return $copies === [] ? throw new Refused(Reason::Missing, $header) : implode(',', $copies);
        }
        if ($this->scheme->carried === Carried::Field) {
            return Json::text(Json::read($this->body) ?? [], $header) ?? throw new Refused(Reason::Missing, $header);
        }

        return Headers::one($this->headers, $header);
    }

    /**
     * The time and the signatures in `text`, each as it is written. The time is empty where the
     * scheme has none.
     *
     * @return ?array{string, list<string>}
     */
    private function split(#[SensitiveParameter] string $text): ?array
    {
        $prefix = $this->scheme->prefix;

        return match ($this->scheme->carried) {
            Carried::Whole, Carried::Field => str_starts_with($text, $prefix) ? ['', [substr($text, \strlen($prefix))]] : null,
            Carried::Several => ['', self::after($prefix, self::entries($text))],
            Carried::Labelled => ['', self::after($prefix, explode(' ', $text))],
            Carried::Paired => preg_match('/^([^;]*);(.*)$/Ds', $text, $pair) === 1 ? [$pair[1], [$pair[2]]] : null,
            Carried::Stamped => self::stamped($text),
        };
    }

    /** @return list<string> */
    private static function entries(#[SensitiveParameter] string $text): array
    {
        return array_map(trim(...), explode(',', $text));
    }

    /** @return ?array{string, list<string>} */
    private static function stamped(#[SensitiveParameter] string $text): ?array
    {
        $entries = self::entries($text);
        $times = self::after('t=', $entries);

        // Two times would let the one that is signed and the one that is judged be different.
        return \count($times) === 1 ? [$times[0], self::after('v1=', $entries)] : null;
    }

    /**
     * What is after `prefix` in each of the `entries` that begins with it.
     *
     * @param list<string> $entries
     *
     * @return list<string>
     */
    private static function after(string $prefix, #[SensitiveParameter] array $entries): array
    {
        $after = [];
        foreach ($entries as $entry) {
            if (str_starts_with($entry, $prefix)) {
                $after[] = substr($entry, \strlen($prefix));
            }
        }

        return $after;
    }

    /**
     * The id in `header`.
     *
     * It is signed with a full stop after it. One that holds a full stop itself could be cut in two
     * places, and the same signature would then cover another time and body.
     *
     * @throws Refused
     */
    private function id(string $header): string
    {
        $id = Headers::one($this->headers, $header);

        return $id === '' || str_contains($id, '.') ? throw new Refused(Reason::Malformed, $header) : $id;
    }

    /**
     * The microsecond `written` counts to, in digits alone: a sign or a space is read by some parsers
     * and not by others.
     */
    private static function instant(#[SensitiveParameter] string $written, int $perSecond): ?int
    {
        if (preg_match('/^0*([0-9]{1,15})$/D', $written, $digits) !== 1) {
            return null;
        }
        $count = (int) $digits[1];

        return intdiv($count, $perSecond) > self::LAST_SECOND ? null : $count * intdiv(1_000_000, $perSecond);
    }

    private function bodyHash(): ?string
    {
        $query = strstr((string) $this->sent?->expose(), '?');
        foreach (Form::fields(substr((string) $query, 1)) as [$name, $value]) {
            if ($name === self::BODY_HASH) {
                return $value;
            }
        }

        return null;
    }

    /** The fields of the form, sorted, and each of them once. */
    private function fields(): string
    {
        $fields = Form::fields($this->body);
        // Bytes are compared, because `<=>` reads two texts of digits as numbers.
        usort(
            $fields,
            static fn(array $one, array $other): int => [strcmp($one[0], $other[0]), strcmp($one[1], $other[1])] <=> [0, 0],
        );
        $content = '';
        $last = null;
        foreach ($fields as $field) {
            $content .= $field === $last ? '' : $field[0] . $field[1];
            $last = $field;
        }

        return $content;
    }

    /**
     * `url` as HubSpot signs it: without its fragment, and with the characters it lists decoded in
     * the query.
     */
    private static function decodedUrl(#[SensitiveParameter] string $url): string
    {
        $url = explode('#', $url, 2)[0];
        $path = explode('?', $url, 2)[0];

        return $path . str_replace(array_keys(self::DECODED), array_values(self::DECODED), substr($url, \strlen($path)));
    }
}
