<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;
use Lunarlight\Http\Internal\Field;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * One cookie a service sets, or a server is to set, as RFC 6265 writes it and as the Rust crate's
 * `SetCookie` reads and writes it: a name, a value held as a secret, and the attributes that say
 * where it goes and how long it lives. A dump shows the value redacted.
 */
final readonly class SetCookie
{
    /** The most bytes of one `Set-Cookie` that are read, as RFC 6265 asks a user agent to hold. */
    public const int MOST_BYTES = 4096;

    /** The longest a cookie lives, in seconds: 400 days, at which RFC 6265bis caps a `Max-Age`. */
    public const int MOST_MAX_AGE = 400 * 24 * 60 * 60;

    /** The most seconds a written `Max-Age` holds: 32 bits, as the Rust crate holds one. */
    private const int MOST_SECONDS = 4_294_967_295;

    private function __construct(
        private string $name,
        private Secret $value,
        private ?int $expires = null,
        private ?int $maxAge = null,
        #[SensitiveParameter]
        private ?string $domain = null,
        #[SensitiveParameter]
        private ?string $path = null,
        private bool $secure = false,
        private bool $httpOnly = false,
        private ?SameSite $sameSite = null,
    ) {}

    /**
     * The cookie `name` of `value`, with no attribute, for a server to set.
     *
     * @throws CookieError where the name is no token, or the value holds a control, a space, `"`,
     *                     `,`, `;`, `\` or a byte past ASCII
     */
    public static function new(string $name, Secret $value): self
    {
        self::check($name, $value);

        return new self($name, $value);
    }

    /**
     * One `Set-Cookie` value read as a user agent reads it (RFC 6265, section 5.2); null where it is
     * longer than {@see SetCookie::MOST_BYTES}, or has no `=` or an empty name before its first `;`.
     * An attribute that cannot be read is read past, and the last that can holds, but a `Path` that
     * does not start with `/` and a `SameSite` that is none of the three are the default, read as
     * none in the place of the one before (RFC 6265, section 5.2.4; RFC 6265bis, section 5.6.7); a
     * `Max-Age` is 0 for none or less and at most {@see SetCookie::MOST_MAX_AGE}.
     */
    public static function parse(#[SensitiveParameter] string $text): ?self
    {
        if (\strlen($text) > self::MOST_BYTES) {
            return null;
        }
        $parts = explode(';', $text);
        $pair = explode('=', array_shift($parts), 2);
        $name = trim($pair[0], " \t");
        if (\count($pair) < 2 || $name === '') {
            return null;
        }
        $read = ['expires' => null, 'max-age' => null, 'domain' => null, 'path' => null,
            'secure' => false, 'httponly' => false, 'samesite' => null];
        foreach ($parts as $part) {
            [$attribute, $value] = [...explode('=', $part, 2), ''];
            $value = trim($value, " \t");
            $attribute = strtolower(trim($attribute, " \t"));
            $read = match (true) {
                $attribute === 'expires' => ['expires' => HttpDate::seconds($value) ?? $read['expires']] + $read,
                $attribute === 'max-age' => ['max-age' => self::seconds($value) ?? $read['max-age']] + $read,
                $attribute === 'domain' && $value !== '' => ['domain' => strtolower(
                    str_starts_with($value, '.') ? substr($value, 1) : $value,
                )] + $read,
                $attribute === 'path' => ['path' => str_starts_with($value, '/') ? $value : null] + $read,
                $attribute === 'secure', $attribute === 'httponly' => [$attribute => true] + $read,
                $attribute === 'samesite' => ['samesite' => SameSite::read($value)] + $read,
                default => $read,
            };
        }

        return new self(
            $name,
            Secret::of(trim($pair[1], " \t")),
            $read['expires'],
            $read['max-age'],
            $read['domain'],
            $read['path'],
            $read['secure'],
            $read['httponly'],
            $read['samesite'],
        );
    }

    /**
     * The cookie, expiring at `at`, in seconds since 1970.
     *
     * @throws InvalidArgumentException where `at` is before {@see Timestamp::EARLIEST} or after
     *                                  {@see Timestamp::LATEST}, which the Rust crate does not hold
     */
    public function expires(int $at): self
    {
        if ($at < Timestamp::EARLIEST || $at > Timestamp::LATEST) {
            throw new InvalidArgumentException('a cookie expires at a whole second the Rust crate holds');
        }

        return $this->with(['expires' => $at]);
    }

    /**
     * The cookie, living `seconds` from when it is set: 0 takes it away, as less does.
     *
     * @throws InvalidArgumentException where `seconds` is more than 32 bits hold, as the Rust crate
     *                                  holds one
     */
    public function maxAge(int $seconds): self
    {
        if ($seconds > self::MOST_SECONDS) {
            throw new InvalidArgumentException('a cookie lives a whole number of seconds that 32 bits hold');
        }

        return $this->with(['maxAge' => max(0, $seconds)]);
    }

    /**
     * The cookie, sent to `domain` and the hosts under it, kept without a `.` before it as
     * {@see SetCookie::parse()} keeps one.
     *
     * @throws CookieError where the domain is empty, once a `.` before it is taken off, or holds
     *                     anything but ASCII letters, digits, `-` and `.`
     */
    public function domain(#[SensitiveParameter] string $domain): self
    {
        $domain = str_starts_with($domain, '.') ? substr($domain, 1) : $domain;
        if (preg_match('/\A[A-Za-z0-9.-]+\z/', $domain) !== 1) {
            throw new CookieError(CookieKind::Attribute);
        }

        return $this->with(['domain' => strtolower($domain)]);
    }

    /**
     * The cookie, sent with a request for `path` and the paths below it.
     *
     * @throws CookieError where the path does not start with `/`, or holds a `;` or a control
     */
    public function path(#[SensitiveParameter] string $path): self
    {
        if (!str_starts_with($path, '/') || preg_match('/[;\x00-\x1F\x7F]|\xC2[\x80-\x9F]/', $path) === 1) {
            throw new CookieError(CookieKind::Attribute);
        }

        return $this->with(['path' => $path]);
    }

    /** The cookie, sent over a secure connection alone. */
    public function secure(): self
    {
        return $this->with(['secure' => true]);
    }

    /** The cookie, kept from a page's scripts. */
    public function httpOnly(): self
    {
        return $this->with(['httpOnly' => true]);
    }

    /** The cookie, sent from another site as `sameSite` says. */
    public function sameSite(SameSite $sameSite): self
    {
        return $this->with(['sameSite' => $sameSite]);
    }

    /** Its name, as written. */
    public function name(): string
    {
        return $this->name;
    }

    /** Its value, as written. */
    public function value(): Secret
    {
        return $this->value;
    }

    /** When it expires, in seconds since 1970, where its `Expires` says. */
    public function expiresAt(): ?int
    {
        return $this->expires;
    }

    /** How many seconds it lives from when it is set, where its `Max-Age` says; 0 takes it away. */
    public function maxAgeSeconds(): ?int
    {
        return $this->maxAge;
    }

    /** The domain it is sent to, in lower case and without a `.` before it, where it names one. */
    public function domainNamed(): ?string
    {
        return $this->domain;
    }

    /** The path it is sent below, where its `Path` names one. */
    public function pathNamed(): ?string
    {
        return $this->path;
    }

    /** Whether it is sent over a secure connection alone. */
    public function isSecure(): bool
    {
        return $this->secure;
    }

    /** Whether it is kept from a page's scripts. */
    public function isHttpOnly(): bool
    {
        return $this->httpOnly;
    }

    /** Where it may be sent from another site, where its `SameSite` says. */
    public function sameSiteNamed(): ?SameSite
    {
        return $this->sameSite;
    }

    /** The cookie as a `Set-Cookie` writes it, its value held as a secret. */
    public function header(): SecretText
    {
        $attributes = ($this->expires === null ? '' : '; Expires=' . gmdate('D, d M Y H:i:s \G\M\T', $this->expires))
            . ($this->maxAge === null ? '' : "; Max-Age={$this->maxAge}")
            . ($this->domain === null ? '' : "; Domain={$this->domain}")
            . ($this->path === null ? '' : "; Path={$this->path}")
            . ($this->secure ? '; Secure' : '')
            . ($this->httpOnly ? '; HttpOnly' : '')
            . ($this->sameSite === null ? '' : "; SameSite={$this->sameSite->value}");

        return SecretText::of("{$this->name}=")->thenSecret($this->value)->then($attributes);
    }

    /** @return array<string, mixed> */
    public function __debugInfo(): array
    {
        return [
            'name' => $this->name,
            'value' => $this->value,
            'expires' => $this->expires,
            'maxAge' => $this->maxAge,
            'domain' => $this->domain,
            'path' => $this->path,
            'secure' => $this->secure,
            'httpOnly' => $this->httpOnly,
            'sameSite' => $this->sameSite,
        ];
    }

    /**
     * Whether `name` is a cookie's name and `value` a cookie's value as a server writes them.
     *
     * @throws CookieError where either is not
     *
     * @internal
     */
    public static function check(string $name, Secret $value): void
    {
        $at = 0;
        if ($name === '' || Field::token($name, $at) === null || $at !== \strlen($name)) {
            throw new CookieError(CookieKind::Name);
        }
        if (preg_match('/[^\x21\x23-\x2B\x2D-\x3A\x3C-\x5B\x5D-\x7E]/', $value->expose()) === 1) {
            throw new CookieError(CookieKind::Value);
        }
    }

    /** @param array<string, mixed> $changed */
    private function with(#[SensitiveParameter] array $changed): self
    {
        /**
         * @var array{name: string, value: Secret, expires: ?int, maxAge: ?int, domain: ?string,
         *     path: ?string, secure: bool, httpOnly: bool, sameSite: ?SameSite} $all
         */
        $all = $changed + [
            'name' => $this->name,
            'value' => $this->value,
            'expires' => $this->expires,
            'maxAge' => $this->maxAge,
            'domain' => $this->domain,
            'path' => $this->path,
            'secure' => $this->secure,
            'httpOnly' => $this->httpOnly,
            'sameSite' => $this->sameSite,
        ];

        return new self(...$all);
    }

    /** A `Max-Age` as a user agent reads it: digits after an optional `-`; 0 for none or less. */
    private static function seconds(#[SensitiveParameter] string $value): ?int
    {
        if (preg_match('/\A(-?)(\d+)\z/', $value, $read) !== 1) {
            return null;
        }
        $significant = ltrim($read[2], '0');

        return match (true) {
            $read[1] === '-' => 0,
            \strlen($significant) > 8 => self::MOST_MAX_AGE,
            default => min((int) $significant, self::MOST_MAX_AGE),
        };
    }
}
