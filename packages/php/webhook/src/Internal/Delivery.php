<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use Lunarlight\Bytes\Form;
use Lunarlight\Bytes\Json;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Text as BytesText;
use Lunarlight\Bytes\Utf8;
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


    /** @param array<array<?string>|string> $headers */
    public function __construct(
        private Scheme $scheme,
        #[SensitiveParameter]
        private array $headers,
        #[SensitiveParameter]
        private string $body,
        private Sent $sent,
    ) {}

    /**
     * What the delivery claims.
     *
     * @throws Refused where it does not carry that, or not in its form
     */
    public function claim(): Claim
    {
        [$header, $text] = $this->carried();
        $split = $this->split($text);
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
        $moment = null;
        if ($this->scheme->time !== null) {
            $from = $this->scheme->time->header;
            $time = $from === null ? $time : Headers::one($this->headers, $from);
            $moment = $this->scheme->time->moment($time) ?? throw new Refused(Reason::Malformed, $from ?? $header);
        }

        return new Claim($signatures, $time, $moment, $this->scheme->id === null ? null : $this->id($this->scheme->id));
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
        return $this->covered($claim->time, $claim->id, $key->id);
    }

    /**
     * The bytes the scheme signs of this delivery, at `time`, with the id `id` and the key named
     * `keyId`: received or sent, a delivery is signed over the same. Nothing where the scheme
     * signs an id, or the id of a key, that is not there.
     */
    public function covered(
        #[SensitiveParameter]
        string $time,
        #[SensitiveParameter]
        ?string $id,
        #[SensitiveParameter]
        ?string $keyId,
    ): ?string {
        $content = '';
        foreach ($this->scheme->content as $part) {
            $piece = match ($part) {
                Part::Body => $this->body,
                Part::Time => $time,
                Part::Id => $id,
                Part::KeyId => $keyId,
                Part::Method => $this->sent->method,
                Part::Url => $this->sent->expose(),
                Part::DecodedUrl => self::decodedUrl($this->sent->expose()),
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
     * The name of where the proof is, and the text it is in.
     *
     * @return array{string, string}
     *
     * @throws Refused
     */
    private function carried(): array
    {
        $header = $this->scheme->header;
        if ($this->scheme->carried === Carried::Several) {
            $copies = Headers::all($this->headers, $header);

            return [$header, $copies === [] ? throw new Refused(Reason::Missing, $header) : implode(',', $copies)];
        }
        if ($this->scheme->carried === Carried::Field) {
            $text = (Json::object($this->body) ?? [])[$header] ?? null;

            return [$header, \is_string($text) ? $text : throw new Refused(Reason::Missing, $header)];
        }
        if ($this->scheme->carried === Carried::Either && Headers::all($this->headers, $header) === []) {
            $or = $this->scheme->or;

            return Headers::all($this->headers, $or) === []
                ? throw new Refused(Reason::Missing, "{$header} or {$or}")
                : [$or, Headers::one($this->headers, $or)];
        }

        return [$header, Headers::one($this->headers, $header)];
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
            Carried::Whole, Carried::Either, Carried::Field => str_starts_with($text, $prefix)
                ? ['', [substr($text, \strlen($prefix))]]
                : null,
            Carried::Several => ['', self::after($prefix, self::entries($text))],
            Carried::Labelled => ['', self::after($prefix, explode(' ', $text))],
            Carried::Paired => self::paired(BytesText::cut($text, ';')),
            Carried::Stamped => self::stamped($text, $prefix),
        };
    }

    /**
     * The entries of a list in a header, each without Unicode's white space around it, as the
     * crate trims them. PHP's `trim()` takes NUL and leaves the form feed and everything past
     * ASCII, and a header that one language reads as signed and another does not is a bug. A
     * header that is not UTF-8 is read as the extension reads it, each piece that is none as
     * U+FFFD.
     *
     * @return list<string>
     */
    public static function entries(#[SensitiveParameter] string $text): array
    {
        return Lists::map(
            static fn(#[SensitiveParameter] string $entry): string => BytesText::trimmed(Utf8::lossy($entry)),
            explode(',', $text),
        );
    }

    /**
     * @param ?array{string, string} $pair
     *
     * @return ?array{string, list<string>}
     */
    private static function paired(#[SensitiveParameter] ?array $pair): ?array
    {
        return $pair === null ? null : [$pair[0], [$pair[1]]];
    }

    /** @return ?array{string, list<string>} */
    private static function stamped(#[SensitiveParameter] string $text, #[SensitiveParameter] string $label): ?array
    {
        $entries = self::entries($text);
        $times = self::after('t=', $entries);

        // Two times would let the one that is signed and the one that is judged be different.
        return \count($times) === 1 && self::namesASignature($label)
            ? [$times[0], self::after("{$label}=", $entries)]
            : null;
    }

    /**
     * Whether `label` can name the signatures of a stamped delivery. An empty one would take an
     * entry with no name for a signature, `t` would take the time, and one holding a `,` or a `=` is
     * split apart before it is read. {@see \Lunarlight\Webhook\Signer} refuses to sign under one that
     * cannot.
     */
    public static function namesASignature(#[SensitiveParameter] string $label): bool
    {
        return $label !== '' && $label !== 't' && strpbrk($label, ',=') === false;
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
    private function id(#[SensitiveParameter] string $header): string
    {
        $id = Headers::one($this->headers, $header);

        return $id === '' || str_contains($id, '.') ? throw new Refused(Reason::Malformed, $header) : $id;
    }

    private function bodyHash(): ?string
    {
        foreach (Form::fields(BytesText::cut($this->sent->expose(), '?')[1] ?? '') as [$name, $value]) {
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
        // As strings, because PHP orders two texts of digits as numbers.
        array_multisort(array_column($fields, 0), SORT_STRING, array_column($fields, 1), SORT_STRING, $fields);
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
        $url = explode('#', $url)[0];
        $path = explode('?', $url)[0];

        return $path . str_replace(array_keys(self::DECODED), self::DECODED, substr($url, \strlen($path)));
    }
}
