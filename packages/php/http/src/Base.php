<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use LogicException;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;
use SensitiveParameterValue;
use Stringable;

/**
 * A URL a credential may be sent below: `https`, or `http` where the caller allows it, with a
 * host, and with no login and no fragment, as the Rust crate `lunarlight-http` reads one.
 *
 * A client that holds a token sends it with every request below the API it was given, so where
 * that API is decides who may read the token. A login in the URL would be sent on as a credential
 * of its own; a fragment is sent to no server; a base has no query, which the paths below it could
 * not keep, while an endpoint, a URL that is itself asked, may have one (RFC 6749, section 3.1).
 *
 * The rule is read from the text the caller gave, byte by byte, and the text is kept as written, so
 * every language refuses the same URLs and sends to the same ones. The scheme is written in lower
 * case, as a URL parser writes it back; the host is compared without regard to case.
 *
 * The text is split as RFC 3986 splits a URI, and sent by a client that reads it as the WHATWG URL
 * standard does, as a browser and {@see Url} do. The two agree on most URLs and not on all: to
 * WHATWG a `\` in an `http` or `https` URL is a `/`, so it ends the authority, and a tab or a
 * newline anywhere is dropped. So `https://evil.example\@api.example/` has the host `api.example`
 * to RFC 3986 and is sent to `evil.example`. A URL the two read differently where it matters is
 * given no origin and is below no base: what is judged here is where the request goes.
 *
 * A URL a credential is sent below may itself be one, as a push endpoint is, so a dump shows
 * whether it is plain and its origin alone: the text is kept in a `SensitiveParameterValue`, which
 * neither `var_export`, a cast to an array nor `json_encode` reads into, and a base is not
 * serialised. {@see Base::asStr()} writes it.
 */
final readonly class Base implements Stringable
{
    /** The hosts that are this machine's own, as a URL writes them. */
    private const array LOOPBACK = ['localhost', '127.0.0.1', '[::1]'];

    /**
     * The bytes of a host written as a name that RFC 3986 leaves in the host and WHATWG's URL
     * standard reads otherwise: `%`, which it decodes, and `<`, `>`, `[`, `]`, `^` and `|`, for which
     * it refuses the URL. They are the code points it forbids in a domain, less those that end a host
     * here before they can be in one (`#`, `/`, `:`, `?`, `@`), the `\` that ends the authority to
     * WHATWG alone, and those that are not printable.
     */
    private const string READ_OTHERWISE = '%<>[]^|';

    /** A byte that is not printable ASCII, or a `\`, which a WHATWG reader reads as `/`. */
    private const string NOT_AS_WRITTEN = '/[^\x21-\x5B\x5D-\x7E]/';

    /** The URL, as it was written, out of every dump's reach. */
    private SensitiveParameterValue $text;

    private function __construct(#[SensitiveParameter] string $text)
    {
        $this->text = new SensitiveParameterValue($text);
    }

    /**
     * `text` as a base: a root other URLs are below, with no query.
     *
     * @throws BaseError where it is no base, as its fault says
     */
    public static function new(#[SensitiveParameter] string $text, Plain $plain = Plain::Refused): self
    {
        return self::read($text, $plain, false);
    }

    /**
     * `text` as an endpoint: a URL that is itself asked, which may have a query, kept as parameters
     * are added to it.
     *
     * @throws BaseError where it is no endpoint: as {@see Base::new} refuses, but for a query
     */
    public static function endpoint(#[SensitiveParameter] string $text, Plain $plain = Plain::Refused): self
    {
        return self::read($text, $plain, true);
    }

    /**
     * The origin of `url`, its scheme, host and port as a browser compares them, where it is an
     * `http` or `https` URL with a host that every reader of it finds: the scheme and the host in
     * lower case, any login left out, and the port only where it is not the scheme's own, without
     * the zeros it began with.
     *
     * Nothing else is changed: a host is not decoded, mapped to its ASCII form or read as an
     * address, so two spellings of one address are two origins.
     *
     * A URL whose host a client could read as another has none: one with a `\`, a byte that is not
     * printable ASCII before its path, a host written as a name with a `%`, `<`, `>`, `[`, `]`, `^`
     * or `|` in it, or an address in brackets with more than hexadecimal digits, `:` and `.`. So
     * `https://evil.example\@blobs.example/`, which a client sends to `evil.example`, is given no
     * origin rather than that of `blobs.example`. A login, kept apart from the host by its last `@`
     * in both readings, is left out.
     */
    public static function originOf(#[SensitiveParameter] string $url): ?string
    {
        $site = self::site($url);

        return $site === null ? null : $site['origin'];
    }

    /**
     * A URL a service led to, such as a redirect's or one it handed out: its origin shown, so that
     * an error says where it led, and the rest held as a secret, because a service signs the URLs
     * it hands out and a signature in a query is a credential.
     *
     * The origin is shown where `url` begins with it as {@see Base::originOf} writes it, as a URL
     * parser writes a URL back. Anything else is held whole: a URL with a login in it, one written
     * with an upper-case scheme or host, and one that is not `http` or `https`.
     */
    public static function led(#[SensitiveParameter] string $url): SecretText
    {
        $origin = self::originOf($url);

        return $origin !== null && str_starts_with($url, $origin)
            ? SecretText::of($origin)->thenSecret(Secret::of(substr($url, \strlen($origin))))
            : SecretText::of(Secret::of($url));
    }

    /**
     * The origin of `url`, as {@see Base::originOf} writes it, and its host in lower case, where it
     * is an `http` or `https` URL whose host every reader finds: what a cookie jar keeps a cookie by.
     *
     * It is split as RFC 3986 splits it, and the host is the one a WHATWG reader finds only where
     * nothing before the path is read differently by it. To WHATWG a `\` ends the authority as a
     * `/` does, so a login before it is a host; a tab or a newline is dropped, and a byte that is
     * not printable ASCII is mapped or encoded; and a host written as a name is decoded, or refused
     * for a byte no domain holds. So the authority is printable ASCII with no `\`, the host after
     * its last `@`, where both readers find it, holds none of {@see Base::READ_OTHERWISE}, and an
     * address in brackets holds hexadecimal digits, `:` and `.` alone. A login is kept apart from
     * the host by its last `@` in both readings, so it is allowed here; a base refuses it on its own.
     *
     * @return ?array{origin: string, host: string}
     *
     * @internal
     */
    public static function site(#[SensitiveParameter] string $url): ?array
    {
        $parts = Reference::split($url);
        $scheme = strtolower($parts->scheme() ?? '');
        $own = match ($scheme) {
            'https' => '443',
            'http' => '80',
            default => null,
        };
        $authority = $parts->authority();
        if ($own === null || $authority === null || preg_match(self::NOT_AS_WRITTEN, $authority) === 1) {
            return null;
        }
        $at = strrpos($authority, '@');
        $found = self::hostAndPort($at === false ? $authority : substr($authority, $at + 1));
        if ($found === null) {
            return null;
        }
        [$host, $port] = $found;
        $alike = str_starts_with($host, '[')
            ? preg_match('/\A\[[0-9A-Fa-f:.]+\]\z/', $host) === 1
            : strpbrk($host, self::READ_OTHERWISE) === false;
        if (!$alike) {
            return null;
        }
        $host = strtolower($host);
        $origin = $scheme . '://' . $host;
        if ($port !== null) {
            $port = ltrim($port, '0');
            $port = $port === '' ? '0' : $port;
            if ($port !== $own) {
                $origin .= ':' . $port;
            }
        }

        return ['origin' => $origin, 'host' => $host];
    }

    /** The URL, as it was written. */
    public function asStr(): string
    {
        /** @var string */
        return $this->text->getValue();
    }

    /** The URL, as it was written: {@see Base::asStr}. */
    public function __toString(): string
    {
        return $this->asStr();
    }

    /** Whether it is plain `http`. */
    public function isPlain(): bool
    {
        return str_starts_with($this->asStr(), 'http:');
    }

    /** Its path, as it was written: empty where it has none. */
    public function path(): string
    {
        return Reference::split($this->asStr())->path();
    }

    /** Its query, as it was written, where it has one. */
    public function query(): ?string
    {
        return Reference::split($this->asStr())->query();
    }

    /** Whether it is an origin alone: a path of at most `/`, and no query. */
    public function isOrigin(): bool
    {
        return \in_array($this->path(), ['', '/'], true) && $this->query() === null;
    }

    /** Its origin, in the form origins are compared in, as {@see Base::originOf} writes it. */
    public function origin(): string
    {
        return self::originOf($this->asStr()) ?? '';
    }

    /**
     * Whether `url` is below it, where its credential may go: of the same origin, with no login,
     * with a path that is its path, its `/` at the end left out, and then a `/` and more.
     *
     * A URL with a login in it is below no base, as no base has one: a client sends the login on as
     * a credential of its own, beside the base's.
     *
     * The path is compared as it is written, so it is below only where a client sends that path:
     * one with a `\`, which a client reads as a `/`, a byte that is not printable ASCII, among them
     * the tab and the newline a client drops, or a dot segment, which a client resolves, is below no
     * base. `/api/v4/../../admin` begins with `/api/v4/` and is sent as `/admin`.
     */
    public function holds(#[SensitiveParameter] string $url): bool
    {
        $root = rtrim($this->path(), '/');
        $parts = Reference::split($url);
        $path = $parts->path();

        return self::originOf($url) === $this->origin()
            && !str_contains($parts->authority() ?? '', '@')
            && self::sentAsWritten($path)
            && str_starts_with($path, $root)
            && substr($path, \strlen($root), 1) === '/';
    }

    /** @return array{plain: bool, origin: string} */
    public function __debugInfo(): array
    {
        return ['plain' => $this->isPlain(), 'origin' => $this->origin()];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a base is not serialised: write it with asStr where it has to be kept');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a base is not unserialised: read it with Base::new or Base::endpoint');
    }

    private static function read(#[SensitiveParameter] string $text, Plain $plain, bool $query): self
    {
        if (preg_match('/[^\x21-\x7E]/', $text) === 1) {
            throw new BaseError(BaseFault::Character);
        }
        $parts = Reference::split($text);
        if ($parts->authority() === null || !\in_array($parts->scheme(), ['https', 'http'], true)) {
            throw new BaseError(BaseFault::Scheme);
        }
        if (str_contains($parts->authority(), '@')) {
            throw new BaseError(BaseFault::Login);
        }
        $found = self::site($text);
        if ($found === null) {
            throw new BaseError(BaseFault::Host);
        }
        if ($parts->fragment() !== null) {
            throw new BaseError(BaseFault::Fragment);
        }
        if ($parts->query() !== null && !$query) {
            throw new BaseError(BaseFault::Query);
        }
        $reached = $parts->scheme() === 'https' || match ($plain) {
            Plain::Refused => false,
            Plain::Loopback => \in_array($found['host'], self::LOOPBACK, true),
            Plain::Allowed => true,
        };
        if (!$reached) {
            throw new BaseError(BaseFault::Plain);
        }

        return new self($text);
    }

    /**
     * Whether a client sends `path` as it is written: it holds only printable ASCII, no `\` and no
     * dot segment.
     *
     * A WHATWG reader of an `http` or `https` URL reads a `\` as a `/`, drops a tab or a newline,
     * and resolves a segment of `.` or `..`, each dot written as itself or as `%2e`; it encodes what
     * else is not printable ASCII, which changes no segment, and this rule refuses it all the same,
     * as a base refuses it.
     */
    private static function sentAsWritten(#[SensitiveParameter] string $path): bool
    {
        if (preg_match(self::NOT_AS_WRITTEN, $path) === 1) {
            return false;
        }
        foreach (explode('/', $path) as $segment) {
            if (\in_array(str_replace('%2e', '.', strtolower($segment)), ['.', '..'], true)) {
                return false;
            }
        }

        return true;
    }

    /**
     * The host of `authority` and its port, where it has a host and any port is digits that name a
     * port: 65535 at most, with any zeros before.
     *
     * @return ?array{string, ?string}
     *
     * @internal
     */
    public static function hostAndPort(#[SensitiveParameter] string $authority): ?array
    {
        if (str_starts_with($authority, '[')) {
            $close = strpos($authority, ']');
            if ($close === false) {
                return null;
            }
            $host = substr($authority, 0, $close + 1);
            $after = substr($authority, $close + 1);
            if ($after === '') {
                $port = null;
            } elseif ($after[0] === ':') {
                $port = substr($after, 1);
            } else {
                return null;
            }
        } else {
            $parts = explode(':', $authority, 2);
            $host = $parts[0];
            $port = $parts[1] ?? null;
        }
        // A port is 16 bits; its digits are counted before any is read as a number, so a long run of
        // them is refused without overflow.
        $significant = $port === null ? '' : ltrim($port, '0');
        $digits = $port === null || ($port !== '' && strspn($port, '0123456789') === \strlen($port)
            && \strlen($significant) <= 5 && (int) $significant <= 65_535);

        return $host !== '' && $host !== '[]' && $digits ? [$host, $port] : null;
    }
}
