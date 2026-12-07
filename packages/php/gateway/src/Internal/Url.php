<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use SensitiveParameter;

/**
 * A `wss` URL, read and written back as the WHATWG URL parser, which a WebSocket client and the
 * Rust crate `url` follow, reads and writes one.
 *
 * Only what a `wss` URL can hold is read: a host, a port, a path, a query and a fragment. A host
 * is a name in ASCII, an IPv4 address or an IPv6 one; a name in another script is refused rather
 * than mapped by the tables of UTS 46, and one written in IDNA's ASCII form is taken where its
 * Punycode decodes.
 *
 * @internal
 */
final readonly class Url
{
    /** The port a `wss` URL names by naming none. */
    private const int OWN_PORT = 443;

    /** What a host may not hold: the parser's forbidden domain code points. */
    private const string FORBIDDEN = "/[\\x00-\\x20\\x7F#%\\/:<>?@[\\\\\\]^|]/";

    /** What the parser writes as an escape in a path, a query and a fragment, beyond the bytes outside printable ASCII. */
    private const string PATH = '"#<>?^`{}';
    private const string QUERY = '"#<>\'';
    private const string FRAGMENT = '"<>`';

    private function __construct(
        /** As the parser writes it: a name in lower case, four numbers, or eight groups in brackets. */
        #[SensitiveParameter]
        public string $host,
        /** Whether the host is a name, and not an address. */
        public bool $named,
        public ?int $port,
        #[SensitiveParameter]
        public string $path,
        #[SensitiveParameter]
        public ?string $query,
        #[SensitiveParameter]
        public ?string $fragment,
    ) {}

    /**
     * `text` read as a URL, where it is a `wss` one with a host and no user or password: null
     * where it is not.
     */
    public static function wss(#[SensitiveParameter] string $text): ?self
    {
        $text = str_replace(["\t", "\n", "\r"], '', trim($text, "\x00..\x20"));
        if (preg_match('/^wss:[\/\\\\]*/i', $text, $scheme) !== 1) {
            return null;
        }
        $rest = substr($text, \strlen($scheme[0]));
        $end = strcspn($rest, '/\\?#');
        $authority = substr($rest, 0, $end);
        $rest = substr($rest, $end);
        $at = strrpos($authority, '@');
        if ($at !== false && !\in_array(substr($authority, 0, $at), ['', ':'], true)) {
            return null;
        }
        $hosted = $at === false ? $authority : substr($authority, $at + 1);
        $split = self::port($hosted);
        if ($split === null) {
            return null;
        }
        [$written, $port] = $split;
        $host = self::host($written);
        if ($host === null) {
            return null;
        }
        $hash = strpos($rest, '#');
        $fragment = $hash === false ? null : self::escaped(substr($rest, $hash + 1), self::FRAGMENT);
        $before = $hash === false ? $rest : substr($rest, 0, $hash);
        $ask = strpos($before, '?');
        $query = $ask === false ? null : self::escaped(substr($before, $ask + 1), self::QUERY);
        $path = self::path($ask === false ? $before : substr($before, 0, $ask));

        return new self($host[0], $host[1], $port, $path, $query, $fragment);
    }

    /** The same, with `query` as its query, or none where it is null, as it is written. */
    public function withQuery(#[SensitiveParameter] ?string $query): self
    {
        $query = $query === null ? null : self::escaped($query, self::QUERY);

        return new self($this->host, $this->named, $this->port, $this->path, $query, $this->fragment);
    }

    /** It, as the parser writes it. */
    public function href(): string
    {
        return 'wss://' . $this->host
            . ($this->port === null ? '' : ":{$this->port}")
            . $this->path
            . ($this->query === null ? '' : "?{$this->query}")
            . ($this->fragment === null ? '' : "#{$this->fragment}");
    }

    /**
     * The host `hosted` names and its port, where the port is digits and at most 65,535, and is
     * null where it is the scheme's own.
     *
     * @return ?array{string, ?int}
     */
    private static function port(#[SensitiveParameter] string $hosted): ?array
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
        if (\strlen($digits) > 5 || (int) $digits > 65_535) {
            return null;
        }
        $port = (int) $digits;

        return [$host, $port === self::OWN_PORT ? null : $port];
    }

    /**
     * The host `written` names, as the parser writes it, and whether it is a name.
     *
     * @return ?array{string, bool}
     */
    private static function host(#[SensitiveParameter] string $written): ?array
    {
        if (str_starts_with($written, '[')) {
            if (!str_ends_with($written, ']')) {
                return null;
            }
            $groups = Ip::v6(substr($written, 1, -1));

            return $groups === null ? null : ['[' . Ip::v6Written($groups) . ']', false];
        }
        $name = strtolower(rawurldecode($written));
        if ($name === '' || preg_match('/^[\x00-\x7F]*$/D', $name) !== 1 || preg_match(self::FORBIDDEN, $name) === 1) {
            return null;
        }
        $labels = explode('.', $name);
        foreach ($labels as $label) {
            if (str_starts_with($label, 'xn--') && Punycode::decode(substr($label, 4)) === null) {
                return null;
            }
        }
        $count = \count($labels);
        $last = $labels[$count - 1] === '' && $count > 1 ? $labels[$count - 2] : $labels[$count - 1];
        if ($last !== '' && (ctype_digit($last) || Ip::number($last) !== null)) {
            $address = Ip::v4($name);

            return $address === null ? null : [long2ip($address), false];
        }

        return [$name, true];
    }

    /**
     * The path `written`, from where the authority ends, as the parser writes it: each segment
     * escaped, `.` and `..` taken out with the segment before a `..`, and a `\` read as a `/`.
     */
    private static function path(#[SensitiveParameter] string $written): string
    {
        if ($written === '') {
            return '/';
        }
        $segments = explode('/', str_replace('\\', '/', $written));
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
