<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use DateTimeImmutable;
use InvalidArgumentException;
use LogicException;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Clock\Clock;
use Lunarlight\Http\Internal\Kept;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A cookie jar, as the Rust crate's `Jar` keeps one: the cookies responses set, kept within bounds
 * and offered back to the requests they belong to.
 *
 * RFC 6265 scopes a cookie to a host and leaves its port out, so a store that follows it hands a
 * session one service set to every other service on the same address. So a jar keeps cookies by
 * {@see Scope::Origin} unless asked otherwise: each held to the scheme, host and port that set it,
 * and sent back to that origin alone. {@see Scope::Host} keeps them as the RFC does. Either way a
 * cookie is checked as RFC 6265bis checks one before it is kept, and in origin scope a `Domain`
 * widens nothing.
 *
 * A cookie lives as its `Max-Age`, or else its `Expires`, says, read on a {@see Clock} and never
 * past 400 days. It holds at most {@see Jar::PER_KEY} cookies for one origin, or one domain by host,
 * and {@see Jar::TOTAL} in all, RFC 6265's minimums; past either, the expired go first and then the
 * one sent or set longest ago. A dump says how it keeps cookies and how many it holds, and shows no
 * name and no value, and it is not serialised. The cookies and the suffixes are held where neither
 * `var_export` nor a cast to an array reads them: a name, a domain or a path says whose session it
 * is.
 */
final class Jar
{
    /** How many cookies one origin, or one domain by host, holds unless the caller says otherwise. */
    public const int PER_KEY = 50;

    /** How many cookies a jar holds in all unless the caller says otherwise. */
    public const int TOTAL = 3000;

    private const int MICROSECONDS = 1_000_000;

    /** The last microsecond the Rust crate's clock holds: an expiry past it is it. */
    private const int LAST = (Timestamp::LATEST + 1) * self::MICROSECONDS - 1;

    private Scope $scope = Scope::Origin;

    private int $perKey = self::PER_KEY;

    private int $total = self::TOTAL;

    /** The public suffixes the caller named, a list of texts. */
    private SensitiveParameterValue $suffixes;

    /** The cookies held, Kept each. */
    private SensitiveParameterValue $cookies;

    /** Counts each cookie set and each header written, which orders what happens to them. */
    private int $tick = 0;

    /** An empty jar that keeps cookies by origin and reads the time from `clock`. */
    public function __construct(private readonly Clock $clock)
    {
        $this->suffixes = new SensitiveParameterValue([]);
        $this->cookies = new SensitiveParameterValue([]);
    }

    /** The same, keeping cookies as `scope` says. */
    public function scope(Scope $scope): self
    {
        $this->scope = $scope;

        return $this;
    }

    /**
     * The same, holding at most `perKey` cookies for one origin, or one domain by host, and `total` in
     * all.
     *
     * @throws InvalidArgumentException where either is below 1, as the Rust crate's never are
     */
    public function limits(int $perKey, int $total): self
    {
        if (min($perKey, $total) < 1) {
            throw new InvalidArgumentException('a jar holds a whole number of cookies above 0');
        }
        $this->perKey = $perKey;
        $this->total = $total;

        return $this;
    }

    /**
     * The same, refusing a `Domain` that is one of `suffixes`, such as `co.uk`, unless it is the host
     * itself, beside a domain of one label, which always is one. Which names are public is the
     * Public Suffix List's to say, and it changes, so the caller hands over the list it keeps.
     *
     * @param list<string> $suffixes
     */
    public function publicSuffixes(#[SensitiveParameter] array $suffixes): self
    {
        $this->suffixes = new SensitiveParameterValue(Lists::map(
            static fn(
                #[SensitiveParameter]
                string $suffix,
            ): string => strtolower(str_starts_with($suffix, '.') ? substr($suffix, 1) : $suffix),
            $suffixes,
        ));

        return $this;
    }

    /** How it keeps cookies. */
    public function keptBy(): Scope
    {
        return $this->scope;
    }

    /**
     * Every cookie `response` sets kept for `url`, the URL the request it answered was sent to; each
     * refused, with why, in the order they were sent.
     *
     * @return list<JarError>
     */
    public function store(#[SensitiveParameter] string $url, Response $response): array
    {
        $refused = [];
        foreach ($response->cookies() as $cookie) {
            try {
                $this->set($url, $cookie);
            } catch (JarError $error) {
                $refused[] = $error;
            }
        }

        return $refused;
    }

    /**
     * `cookie` kept, as the answer to a request sent to `url` set it, in the place of one of the same
     * name, domain and path, keeping when that one was made; one that has expired takes the one it
     * names away.
     *
     * @throws JarError where RFC 6265bis would not keep it; nothing held changes then
     */
    public function set(#[SensitiveParameter] string $url, SetCookie $cookie): void
    {
        $place = self::place($url) ?? throw new JarError(JarKind::Url);
        $now = self::microseconds($this->clock->now());
        $name = $cookie->name();
        $value = $cookie->value()->expose();
        $path = $cookie->pathNamed() ?? self::defaultPath($place['path']);
        $written = $cookie->domainNamed() ?? '';
        $controlled = static fn(
            #[SensitiveParameter]
            string $part,
        ): bool => Pcre::at('/[\x00-\x08\x0A-\x1F\x7F]/', $part) !== null;
        if (Lists::any([$name, $value, $path, $written], $controlled)) {
            throw new JarError(JarKind::Character);
        }
        if (\strlen($name) + \strlen($value) > SetCookie::MOST_BYTES) {
            throw new JarError(JarKind::TooLong);
        }
        $named = $written === '' ? null : $written;
        // In origin scope a cookie is held to the origin that set it, and a domain widens nothing.
        $byHost = $this->scope === Scope::Host;
        $domain = $place['host'];
        $hostOnly = true;
        if ($named !== null && $this->public($named)) {
            if ($named !== $place['host']) {
                throw new JarError(JarKind::PublicSuffix);
            }
        } elseif ($named !== null) {
            if (!self::domainsMatch($place['host'], $named)) {
                throw new JarError(JarKind::Domain);
            }
            if ($byHost) {
                $domain = $named;
                $hostOnly = false;
            }
        }
        $key = $byHost ? $domain : $place['origin'];
        $secure = $cookie->isSecure();
        if ($secure && !$place['secure']) {
            throw new JarError(JarKind::Secure);
        }
        $this->prune($now);
        if ($byHost && !$secure && !$place['secure']) {
            foreach ($this->held() as $old) {
                if (
                    $old->secure
                    && $old->name === $name
                    && (self::domainsMatch($old->domain, $domain) || self::domainsMatch($domain, $old->domain))
                    && self::pathsMatch($path, $old->path)
                ) {
                    throw new JarError(JarKind::Overwrite);
                }
            }
        }
        if ($cookie->sameSiteNamed() === SameSite::None && !$secure) {
            throw new JarError(JarKind::SameSite);
        }
        $lowered = strtolower($name);
        if (
            (str_starts_with($lowered, '__secure-') && !$secure)
            || (str_starts_with($lowered, '__host-')
                && !($secure && $named === null && $cookie->pathNamed() === '/'))
        ) {
            throw new JarError(JarKind::Prefix);
        }
        $expires = self::expiry($cookie, $now);
        $same = array_find(
            $this->held(),
            static fn(Kept $old): bool => $old->key === $key
                && $old->name === $name
                && $old->domain === $domain
                && $old->hostOnly === $hostOnly
                && $old->path === $path,
        );
        $tick = ++$this->tick;
        $this->without($same);
        if ($expires !== null && $expires <= $now) {
            return;
        }
        $kept = new Kept(
            $key,
            $name,
            $cookie->value(),
            $domain,
            $hostOnly,
            $path,
            $secure,
            $expires,
            $same->created ?? $tick,
            $tick,
        );
        $this->hold([...$this->held(), $kept]);
        $this->trim($key, $this->perKey);
        $this->trim(null, $this->total);
    }

    /**
     * The `Cookie` header a request to `url` carries: every cookie held for it, those of the longest
     * path first and of a path as long the one made first first, each value held as a secret. Null
     * where it holds none, or `url` is no `http` or `https` URL with a host. A client's every
     * request is its own, so `SameSite` and `HttpOnly` hold nothing back.
     */
    public function header(#[SensitiveParameter] string $url): ?SecretText
    {
        $place = self::place($url);
        if ($place === null) {
            return null;
        }
        $this->prune(self::microseconds($this->clock->now()));
        $tick = ++$this->tick;
        $sent = array_filter($this->held(), fn(Kept $kept): bool => $this->goes($kept, $place));
        if ($sent === []) {
            return null;
        }
        usort(
            $sent,
            static fn(Kept $one, Kept $other): int => [\strlen($other->path), $one->created]
                <=> [\strlen($one->path), $other->created],
        );
        $header = SecretText::empty();
        foreach ($sent as $order => $kept) {
            $kept->used = $tick;
            $header = $header->then(($order === 0 ? '' : '; ') . "{$kept->name}=")->thenSecret($kept->value);
        }

        return $header;
    }

    /** How many cookies it holds that have not expired. */
    public function len(): int
    {
        $this->prune(self::microseconds($this->clock->now()));

        return \count($this->held());
    }

    /** Whether it holds no cookie that has not expired. */
    public function isEmpty(): bool
    {
        return $this->len() === 0;
    }

    /** Every cookie let go, as at the end of a session. */
    public function clear(): void
    {
        $this->hold([]);
    }

    /** @return array<string, mixed> */
    public function __debugInfo(): array
    {
        return [
            'scope' => $this->scope,
            'perKey' => $this->perKey,
            'total' => $this->total,
            'suffixes' => \count($this->suffixes()),
            'held' => \count($this->held()),
        ];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a cookie jar is not serialised: its cookies are sessions');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a cookie jar is not unserialised: its cookies are set again');
    }

    /** Whether `domain` is a public suffix: one label, or one the caller named. */
    private function public(#[SensitiveParameter] string $domain): bool
    {
        $bare = str_ends_with($domain, '.') ? substr($domain, 0, -1) : $domain;

        return !str_contains($bare, '.') || \in_array($bare, $this->suffixes(), true);
    }

    /**
     * Whether `kept` goes with a request to `place`.
     *
     * @param array{origin: string, host: string, path: string, secure: bool} $place
     */
    private function goes(Kept $kept, #[SensitiveParameter] array $place): bool
    {
        $reaches = match (true) {
            $this->scope === Scope::Origin => $kept->key === $place['origin'],
            $kept->hostOnly => $kept->domain === $place['host'],
            default => self::domainsMatch($place['host'], $kept->domain),
        };

        return $reaches
            && self::pathsMatch($place['path'], $kept->path)
            && ($place['secure'] || !$kept->secure);
    }

    /** Every cookie that has expired by `now` let go. */
    private function prune(int $now): void
    {
        $this->hold(array_filter(
            $this->held(),
            static fn(Kept $kept): bool => $kept->expires === null || $kept->expires > $now,
        ));
    }

    /**
     * The cookies of `key`, or of every key where it is null, past the `most` used last let go: the
     * one used longest ago first, and of two used at once the one made first.
     */
    private function trim(#[SensitiveParameter] ?string $key, int $most): void
    {
        $among = array_filter($this->held(), static fn(Kept $kept): bool => $key === null || $kept->key === $key);
        usort(
            $among,
            static fn(Kept $one, Kept $other): int => [$other->used, $other->created] <=> [$one->used, $one->created],
        );
        foreach (array_slice($among, $most) as $gone) {
            $this->without($gone);
        }
    }

    /** The cookies held, `gone` among them no longer. */
    private function without(?Kept $gone): void
    {
        $this->hold(array_filter($this->held(), static fn(Kept $kept): bool => $kept !== $gone));
    }

    /**
     * The cookies held.
     *
     * @return array<int, Kept>
     */
    private function held(): array
    {
        /** @var array<int, Kept> */
        return $this->cookies->getValue();
    }

    /** @param array<int, Kept> $cookies */
    private function hold(#[SensitiveParameter] array $cookies): void
    {
        $this->cookies = new SensitiveParameterValue($cookies);
    }

    /**
     * The public suffixes the caller named.
     *
     * @return list<string>
     */
    private function suffixes(): array
    {
        /** @var list<string> */
        return $this->suffixes->getValue();
    }

    /**
     * The place of `url`, where it is an `http` or `https` URL with a host.
     *
     * @return ?array{origin: string, host: string, path: string, secure: bool}
     */
    private static function place(#[SensitiveParameter] string $url): ?array
    {
        $site = Base::site($url);
        if ($site === null) {
            return null;
        }
        $path = Reference::split($url)->path();

        return [
            'origin' => $site['origin'],
            'host' => $site['host'],
            'path' => $path === '' ? '/' : $path,
            'secure' => str_starts_with($site['origin'], 'https:'),
        ];
    }

    /** `time` in microseconds since 1970. */
    private static function microseconds(DateTimeImmutable $time): int
    {
        return $time->getTimestamp() * self::MICROSECONDS + $time->getMicrosecond();
    }

    /**
     * When `cookie`, set at `now`, expires: its `Max-Age` from now, or else its `Expires`, held to 400
     * days, as a cookie written with a longer `Max-Age` is too.
     */
    private static function expiry(SetCookie $cookie, int $now): ?int
    {
        $after = static fn(int $seconds): int => min($now + $seconds * self::MICROSECONDS, self::LAST);
        $maxAge = $cookie->maxAgeSeconds();
        if ($maxAge !== null) {
            return $after(min($maxAge, SetCookie::MOST_MAX_AGE));
        }
        $expires = $cookie->expiresAt();

        return $expires === null
            ? null
            : min($expires * self::MICROSECONDS, $after(SetCookie::MOST_MAX_AGE));
    }

    /** The path a cookie without a `Path` goes below: the request's up to its last `/`, or `/`. */
    private static function defaultPath(#[SensitiveParameter] string $path): string
    {
        $at = strrpos($path, '/');

        return $at === false || $at === 0 ? '/' : substr($path, 0, $at);
    }

    /** Whether a request's `path` is `below` or below it, the rest beginning after a `/`. */
    private static function pathsMatch(
        #[SensitiveParameter]
        string $path,
        #[SensitiveParameter]
        string $below,
    ): bool {
        if (!str_starts_with($path, $below)) {
            return false;
        }
        $rest = substr($path, \strlen($below));

        return $rest === '' || str_ends_with($below, '/') || str_starts_with($rest, '/');
    }

    /** Whether `host` is `domain` or a host under it: an address is under nothing but itself. */
    private static function domainsMatch(#[SensitiveParameter] string $host, #[SensitiveParameter] string $domain): bool
    {
        return $host === $domain || (!self::isAddress($host) && str_ends_with($host, ".{$domain}"));
    }

    /** Whether `host` is an address: bracketed IPv6, or a last label a URL parser reads as a number. */
    private static function isAddress(#[SensitiveParameter] string $host): bool
    {
        $bare = str_ends_with($host, '.') ? substr($host, 0, -1) : $host;
        $last = strrpos($bare, '.');

        $label = $last === false ? $bare : substr($bare, $last + 1);

        return str_starts_with($host, '[') || HostName::numeric($label);
    }
}
