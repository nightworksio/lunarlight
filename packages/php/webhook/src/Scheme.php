<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Native\Webhook\Scheme as NativeScheme;
use Lunarlight\Webhook\Internal\Algorithm;
use Lunarlight\Webhook\Internal\Carried;
use Lunarlight\Webhook\Internal\Part;
use Lunarlight\Webhook\Internal\Text;
use Lunarlight\Webhook\Internal\Time;
use SensitiveParameter;

/**
 * How one vendor proves that a delivery is its own.
 *
 * It is a description and does nothing: which header, what was signed, with what algorithm and
 * in what encoding. A {@see Verifier} reads it. The vendors that are known are in {@see Vendor}.
 * For one that is not, its scheme is usually one of the three made here.
 */
final readonly class Scheme
{
    /** What the signatures of a stamped scheme are named, where nothing else is asked. */
    private const string STAMP_LABEL = 'v1';

    /**
     * Left out, the scheme is an HMAC-SHA256 of the body in hex.
     *
     * @internal
     *
     * @param list<Part|string> $content what was signed, in order
     */
    public function __construct(
        /** The vendor's name, or the header of a scheme made here. */
        public string $name,
        /** The header the proof is in, or the field of the body. */
        #[SensitiveParameter]
        public string $header,
        /**
         * What a signature is written after, or, where the proof is {@see Carried::Stamped}, the
         * label its signatures are named by.
         */
        public string $prefix = '',
        public Carried $carried = Carried::Whole,
        public Encoding $encoding = Encoding::Hex,
        public Algorithm $algorithm = Algorithm::HmacSha256,
        /** How the vendor writes its keys, which is after `keyPrefix` unless its users left that out. */
        public Encoding $key = Encoding::Text,
        public string $keyPrefix = '',
        #[SensitiveParameter]
        public array $content = [Part::Body],
        public ?Time $time = null,
        /** The header the signed id of the delivery is in. */
        #[SensitiveParameter]
        public ?string $id = null,
        /**
         * The header that names the key and the algorithm of a delivery, where the vendor lets its
         * customer choose them.
         */
        public ?string $settings = null,
        /** The header the proof is in where the delivery carries no `header`, for {@see Carried::Either}. */
        public string $or = '',
    ) {}

    /**
     * An HMAC of the body, keyed by a shared secret and written in `header` after `prefix`.
     *
     * No time is signed, so a delivery that was captured stays valid for as long as its key does.
     * {@see Verified::once()} refuses it the second time.
     */
    public static function body(
        #[SensitiveParameter]
        string $header,
        string $prefix = '',
        Hash $hash = Hash::Sha256,
        Encoding $encoding = Encoding::Hex,
    ): self {
        return new self($header, $header, $prefix, encoding: $encoding, algorithm: match ($hash) {
            Hash::Sha1 => Algorithm::HmacSha1,
            Hash::Sha256 => Algorithm::HmacSha256,
        });
    }

    /**
     * An HMAC-SHA256 of the time and the body, written in `header` as `t=<unix seconds>,<label>=<hex>`
     * over `<unix seconds>.<body>`: `v1=`, or `sha256=` as a sender that names its signatures by
     * their hash writes it.
     *
     * A label is a name and not a value: one that is empty, is `t`, or holds a `,` or a `=` names no
     * signature a delivery can carry, so every delivery is refused under it.
     */
    public static function stamped(
        #[SensitiveParameter]
        string $header,
        #[SensitiveParameter]
        string $label = self::STAMP_LABEL,
    ): self {
        return self::timed($header, $header, label: $label);
    }

    /**
     * A token both sides know, sent in `header` as it is.
     *
     * Nothing is signed. Whoever reads one delivery can write the next, so what it says happened is
     * asked of the vendor before it is acted on.
     */
    public static function token(#[SensitiveParameter] string $header): self
    {
        return self::shown($header, $header);
    }

    /** @internal */
    public static function timed(
        string $name,
        #[SensitiveParameter]
        string $header,
        Carried $carried = Carried::Stamped,
        Time $time = new Time(),
        #[SensitiveParameter]
        string $label = self::STAMP_LABEL,
    ): self {
        return new self(
            $name,
            $header,
            $carried === Carried::Stamped ? $label : '',
            $carried,
            content: [Part::Time, '.', Part::Body],
            time: $time,
        );
    }

    /** @internal */
    public static function shown(
        string $name,
        #[SensitiveParameter]
        string $header,
        string $prefix = '',
        Carried $carried = Carried::Whole,
        Encoding $encoding = Encoding::Text,
    ): self {
        return new self($name, $header, $prefix, $carried, $encoding, Algorithm::Token, content: []);
    }

    /**
     * Standard Webhooks, signed with a shared secret.
     *
     * @internal
     */
    public static function standard(string $name): self
    {
        return new self(
            $name,
            'webhook-signature',
            'v1,',
            Carried::Labelled,
            Encoding::Base64,
            key: Encoding::Base64,
            keyPrefix: 'whsec_',
            content: [Part::Id, '.', Part::Time, '.', Part::Body],
            time: new Time('webhook-timestamp'),
            id: 'webhook-id',
        );
    }

    /**
     * @internal The extension's scheme for this one, where it has one: a vendor's of the
     *           catalogue, and what {@see self::body()}, {@see self::stamped()} and
     *           {@see self::token()} make. Any other is the package's own to check.
     */
    public function native(): ?NativeScheme
    {
        if (!Utf8::is($this->header . $this->prefix)) {
            return null;
        }
        $vendor = Vendor::tryFrom($this->name);
        if ($vendor !== null && $this->is($vendor->scheme())) {
            return NativeScheme::vendor($vendor);
        }
        if ($this->is(self::stamped($this->header, $this->prefix))) {
            return NativeScheme::stamped($this->header, $this->prefix);
        }
        if ($this->is(self::token($this->header))) {
            return NativeScheme::token($this->header);
        }
        foreach (Hash::cases() as $hash) {
            foreach ([Encoding::Hex, Encoding::Base64] as $encoding) {
                if ($this->is(self::body($this->header, $this->prefix, $hash, $encoding))) {
                    return NativeScheme::body($this->header, $this->prefix, $hash, $encoding);
                }
            }
        }

        return null;
    }

    /** Whether `other` is this scheme: every part of the two written out is the same. */
    private function is(self $other): bool
    {
        return serialize($this) === serialize($other);
    }

    /**
     * @internal The bytes of `key`, or the empty text where it is not written as this scheme
     *           writes one. Anyone can sign with an empty key, so that is none either.
     */
    public function secretOf(Key $key): string
    {
        $written = $key->expose();

        return Text::decoded(
            $this->key,
            str_starts_with($written, $this->keyPrefix) ? substr($written, \strlen($this->keyPrefix)) : $written,
        ) ?? '';
    }

    /** @internal Whether a delivery is verified only with how it was {@see Sent}. */
    public function signsAddress(): bool
    {
        return Lists::any(
            $this->content,
            static fn(
                #[SensitiveParameter]
                Part|string $part,
            ): bool => \in_array($part, [Part::Method, Part::Url, Part::DecodedUrl], true),
        );
    }
}
