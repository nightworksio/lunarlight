<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Closure;
use LogicException;
use Lunarlight\Http\Internal\Domain;
use Lunarlight\Http\Internal\Ip;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * A URL with a host, read and written back as the WHATWG URL parser, which a browser, a WebSocket
 * client and the Rust crate `url` follow, reads and writes one.
 *
 * The schemes the parser calls special with a host, `http`, `https`, `ws`, `wss` and `ftp`, are
 * read as it reads them. A host of one is a name, an IPv4 address in any of the forms the parser
 * reads, or an IPv6 one, and is written as the parser writes it: a name in lower case in its ASCII
 * form, four numbers, or the shortest form of eight groups in brackets. Any other scheme is read
 * where `//` and an authority follow it, as the parser reads one: its host opaque, kept in the
 * case it is written in with each control and each byte beyond ASCII escaped, an IPv6 address
 * still read as one, and no port its own. A URL with no authority, such as `mailto:`, has no host
 * to read and is refused, and so is a `file:` one, whose host the parser reads by rules of its own.
 *
 * A name in another script is mapped by the tables of UTS 46 where ext-intl is loaded, and
 * refused where it is not; a label in IDNA's ASCII form is held to those tables where ext-intl is
 * loaded, and taken where its Punycode decodes where it is not. So the answer for such a host
 * differs by the machine: load ext-intl for the parser's. A name in ASCII is read the same either
 * way.
 *
 * A dump shows the scheme, the host and the port, and how long the rest is: a login is a
 * credential, and a path or a query may hold a token. For the same reason a URL is neither
 * serialised nor made from a serialised text: {@see Url::href()} writes it, login and all.
 */
final readonly class Url
{
    /** The scheme the parser reads with a host, and the port each names by naming none. */
    private const array SCHEMES = ['http' => 80, 'https' => 443, 'ws' => 80, 'wss' => 443, 'ftp' => 21];

    /** What an opaque host may not hold: the forbidden host code points, `%` aside. */
    private const string FORBIDDEN_OPAQUE = "/[\\x00\\t\\n\\r #\\/:<>?@[\\\\\\]^|]/";

    /** What a host may not hold: the parser's forbidden domain code points. */
    private const string FORBIDDEN = "/[\\x00-\\x20\\x7F#%\\/:<>?@[\\\\\\]^|]/";

    /** What the parser writes as an escape in each part, beyond the bytes outside printable ASCII. */
    private const string PATH = '"#<>?^`{}';
    private const string QUERY = '"#<>\'';
    private const string OPAQUE_QUERY = '"#<>';
    private const string FRAGMENT = '"<>`';
    private const string USERINFO = '"#<>?^`{}/:;=@[\]|';

    private function __construct(
        /** The scheme, in lower case. */
        #[SensitiveParameter]
        public string $scheme,
        /** The user, written with its escapes: empty where there is none. */
        #[SensitiveParameter]
        public string $user,
        /**
         * The password, written with its escapes: empty where there is none. It is a credential, so
         * it is held as a secret.
         */
        public Secret $password,
        /** As the parser writes it: a name in lower case, four numbers, or eight groups in brackets. */
        #[SensitiveParameter]
        public string $host,
        /** Whether the host is a name, and not an address. */
        public bool $named,
        /** The port, or null where it is none or the scheme's own. */
        public ?int $port,
        /** The path, from its first `/`, written with its escapes. */
        #[SensitiveParameter]
        public string $path,
        /** The query, without its `?`, written with its escapes, where there is one. */
        #[SensitiveParameter]
        public ?string $query,
        /** The fragment, without its `#`, written with its escapes, where there is one. */
        #[SensitiveParameter]
        public ?string $fragment,
    ) {}

    /** `text` read as a URL of one of the four schemes, where it is one: null where it is not. */
    public static function parse(#[SensitiveParameter] string $text): ?self
    {
        return self::read($text, Domain::idna());
    }

    /**
     * As {@see Url::parse}, with `idna` mapping a name that needs the tables of UTS 46.
     *
     * @internal
     *
     * @param ?Closure(string): ?string $idna
     */
    public static function read(#[SensitiveParameter] string $text, ?Closure $idna): ?self
    {
        $text = str_replace(["\t", "\n", "\r"], '', trim($text, "\x00..\x20"));
        if (preg_match('/\A([A-Za-z][A-Za-z0-9+.-]*):[\/\\\\]*/', $text, $start) !== 1) {
            return null;
        }
        $scheme = strtolower($start[1]);
        $own = self::SCHEMES[$scheme] ?? null;
        $special = $own !== null;
        $after = substr($text, \strlen($start[1]) + 1);
        if (!$special && ($scheme === 'file' || !str_starts_with($after, '//'))) {
            return null;
        }
        $rest = $special ? substr($text, \strlen($start[0])) : substr($after, 2);
        $end = strcspn($rest, $special ? '/\\?#' : '/?#');
        $authority = substr($rest, 0, $end);
        $rest = substr($rest, $end);
        $at = strrpos($authority, '@');
        [$user, $password] = $at === false ? ['', ''] : [...explode(':', substr($authority, 0, $at), 2), ''];
        $split = self::port($at === false ? $authority : substr($authority, $at + 1), $own);
        $host = match (true) {
            $split === null, $at !== false && substr($authority, $at + 1) === '' => null,
            $special => self::host($split[0], $idna),
            default => self::opaque($split[0]),
        };
        if ($split === null || $host === null) {
            return null;
        }
        $hash = strpos($rest, '#');
        $fragment = $hash === false ? null : self::escaped(substr($rest, $hash + 1), self::FRAGMENT);
        $before = $hash === false ? $rest : substr($rest, 0, $hash);
        $ask = strpos($before, '?');
        $query = $ask === false
            ? null
            : self::escaped(substr($before, $ask + 1), $special ? self::QUERY : self::OPAQUE_QUERY);
        $path = self::path($ask === false ? $before : substr($before, 0, $ask), $special);

        return new self(
            $scheme,
            self::escaped($user, self::USERINFO),
            Secret::of(self::escaped($password, self::USERINFO)),
            $host[0],
            $host[1],
            $split[1],
            $path,
            $query,
            $fragment,
        );
    }

    /** The same, with `query` as its query, or none where it is null, as the parser writes it. */
    public function withQuery(#[SensitiveParameter] ?string $query): self
    {
        $set = isset(self::SCHEMES[$this->scheme]) ? self::QUERY : self::OPAQUE_QUERY;
        $query = $query === null ? null : self::escaped($query, $set);

        return new self(
            $this->scheme,
            $this->user,
            $this->password,
            $this->host,
            $this->named,
            $this->port,
            $this->path,
            $query,
            $this->fragment,
        );
    }

    /** The URL as the parser writes it, its login and all. */
    public function href(): string
    {
        $password = $this->password->expose();
        $login = $this->user . ($password === '' ? '' : ":{$password}");

        return "{$this->scheme}://"
            . ($login === '' ? '' : "{$login}@")
            . $this->host
            . ($this->port === null ? '' : ":{$this->port}")
            . $this->path
            . ($this->query === null ? '' : "?{$this->query}")
            . ($this->fragment === null ? '' : "#{$this->fragment}");
    }

    /** @return array<string, bool|int|string|null> */
    public function __debugInfo(): array
    {
        $length = static fn(?string $part): ?int => $part === null ? null : \strlen($part);

        return [
            'scheme' => $this->scheme,
            'login' => $this->user !== '' || $this->password->expose() !== '',
            'host' => $this->host,
            'port' => $this->port,
            'path' => \strlen($this->path),
            'query' => $length($this->query),
            'fragment' => $length($this->fragment),
        ];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a URL is not serialised: write it with href where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a URL is not unserialised: read it with Url::parse');
    }

    /**
     * The host `hosted` names and its port, where the port is digits and at most 65,535, and is
     * null where it is the scheme's own, `own`, where it has one.
     *
     * @return ?array{string, ?int}
     */
    private static function port(#[SensitiveParameter] string $hosted, ?int $own): ?array
    {
        $close = str_starts_with($hosted, '[') ? strpos($hosted, ']') : false;
        $colon = strpos($hosted, ':', $close === false ? 0 : $close);
        if ($colon === false) {
            return [$hosted, null];
        }
        $digits = substr($hosted, $colon + 1);
        $host = substr($hosted, 0, $colon);
        if ($digits === '') {
            return [$host, null];
        }
        if (!ctype_digit($digits)) {
            return null;
        }
        $digits = ltrim($digits, '0');
        $port = (int) $digits;
        if (\strlen($digits) > 5 || $port > 65_535) {
            return null;
        }

        return [$host, $port === $own ? null : $port];
    }

    /**
     * The host `written` names, as the parser writes it, and whether it is a name.
     *
     * @param ?Closure(string): ?string $idna
     *
     * @return ?array{string, bool}
     */
    private static function host(#[SensitiveParameter] string $written, ?Closure $idna): ?array
    {
        if (str_starts_with($written, '[')) {
            $groups = str_ends_with($written, ']') ? Ip::v6(substr($written, 1, -1)) : null;

            return $groups === null ? null : ['[' . Ip::v6Written($groups) . ']', false];
        }
        $name = Domain::ascii(rawurldecode($written), $idna);
        if ($name === null || $name === '' || preg_match(self::FORBIDDEN, $name) === 1) {
            return null;
        }
        // The last label, where one empty label after it is taken off as the parser takes it off.
        $labels = explode('.', str_ends_with($name, '.') ? substr($name, 0, -1) : $name);
        $last = end($labels);
        if ($last !== '' && (ctype_digit($last) || Ip::number($last) !== null)) {
            $address = Ip::v4($name);

            return $address === null ? null : [long2ip($address), false];
        }

        return [$name, true];
    }

    /**
     * The host `written` of a scheme that is not special, as the parser writes it: an IPv6 address
     * as for any scheme, and otherwise opaque, empty where it is not written, with each control
     * and each byte beyond ASCII escaped and its case kept. A space is refused before it.
     *
     * @return ?array{string, bool}
     */
    private static function opaque(#[SensitiveParameter] string $written): ?array
    {
        if (str_starts_with($written, '[')) {
            return self::host($written, null);
        }
        if (preg_match(self::FORBIDDEN_OPAQUE, $written) === 1) {
            return null;
        }

        return [self::escaped($written, ''), $written !== ''];
    }

    /**
     * The path `written`, from where the authority ends, as the parser writes it: each segment
     * escaped, `.` and `..` taken out with the segment before a `..`, and, for a special scheme, a
     * `\` read as a `/` and an empty path written as `/`.
     */
    private static function path(#[SensitiveParameter] string $written, bool $special): string
    {
        if ($written === '') {
            return $special ? '/' : '';
        }
        $segments = explode('/', $special ? str_replace('\\', '/', $written) : $written);
        // The path opens with its first separator, which leaves an empty piece before it.
        array_shift($segments);
        $kept = [];
        $last = \count($segments) - 1;
        foreach ($segments as $index => $segment) {
            $lower = strtolower($segment);
            $ends = $index === $last;
            if (\in_array($lower, ['..', '.%2e', '%2e.', '%2e%2e'], true)) {
                array_pop($kept);
                if ($ends) {
                    $kept[] = '';
                }
            } elseif (\in_array($lower, ['.', '%2e'], true)) {
                if ($ends) {
                    $kept[] = '';
                }
            } else {
                $kept[] = self::escaped($segment, self::PATH);
            }
        }

        return '/' . implode('/', $kept);
    }

    /** `text` with each byte of `set`, of a control, of a space and of each beyond ASCII escaped. */
    private static function escaped(#[SensitiveParameter] string $text, #[SensitiveParameter] string $set): string
    {
        $escaped = '';
        $length = \strlen($text);
        for ($at = 0; $at < $length; ++$at) {
            $byte = $text[$at];
            $code = \ord($byte);
            $escaped .= $code <= 0x20 || $code >= 0x7F || str_contains($set, $byte) ? \sprintf('%%%02X', $code) : $byte;
        }

        return $escaped;
    }
}
