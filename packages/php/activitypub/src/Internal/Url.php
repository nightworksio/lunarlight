<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

/**
 * URLs and host names, read as the WHATWG URL parser reads them, without its tables of Unicode.
 *
 * An id is taken only where it is written exactly as the parser writes it back, so it is held
 * here to that writing: each part holds only the characters the parser leaves as they are. A
 * host is ASCII. Its labels in IDNA's ASCII form are read as Punycode, and their Unicode is not
 * held to the tables of UTS 46, which the Rust crate's parser reads them with.
 *
 * @internal
 */
final class Url
{
    // What the parser leaves as it is in each part: printable ASCII but for these.
    private const string PATH = '/^[^\x00-\x20\x7F-\xFF"#<>?^`{}\\\\]*$/D';
    private const string QUERY = '/^[^\x00-\x20\x7F-\xFF"#<>\']*$/D';
    private const string FRAGMENT = '/^[^\x00-\x20\x7F-\xFF"<>`]*$/D';
    // What a label of a host holds as the parser writes it: no capital, and nothing the parser
    // refuses in a host.
    private const string LABEL = '/^[^\x00-\x20\x7F-\xFF%#\/:<>?@[\\\\\]^|A-Z]+$/D';
    private const array DOTS = ['.', '%2e', '..', '.%2e', '%2e.', '%2e%2e'];
    private const string PORT = '/^(?:0|[1-9][0-9]{0,4})$/D';
    private const array DEFAULT_PORTS = ['http' => '80', 'https' => '443'];

    private const int BASE = 36;
    private const int T_MIN = 1;
    private const int T_MAX = 26;
    private const int SKEW = 38;
    private const int DAMP = 700;

    /**
     * `id` split into its scheme, its host and its port where it names one, where it is an
     * `https:` URL, or an `http:` one where `http` is taken, naming a host name and, where `ports`
     * are taken, a port, with no user and no password, written exactly as the URL parser writes
     * it.
     *
     * @return ?array{string, string, ?string}
     */
    public static function canonical(string $id, bool $http, bool $ports): ?array
    {
        $scheme = match (true) {
            str_starts_with($id, 'https://') => 'https',
            str_starts_with($id, 'http://') => 'http',
            default => '',
        };
        if ($scheme === '' || ($scheme === 'http' && !$http)) {
            return null;
        }
        $rest = substr($id, \strlen($scheme) + 3);
        $end = strcspn($rest, '/?#\\');
        if ($end === \strlen($rest) || $rest[$end] !== '/') {
            return null;
        }
        $authority = explode(':', substr($rest, 0, $end));
        $host = $authority[0];
        $port = $authority[1] ?? null;
        $tail = substr($rest, $end);
        $hash = strpos($tail, '#');
        $beforeHash = $hash === false ? $tail : substr($tail, 0, $hash);
        $ask = strpos($beforeHash, '?');
        $path = $ask === false ? $beforeHash : substr($beforeHash, 0, $ask);
        $dotted = array_filter(
            explode('/', $path),
            static fn(string $segment): bool => \in_array(strtolower($segment), self::DOTS, true),
        );
        $sound = \count($authority) <= 2
            && ($port === null
                || ($ports && preg_match(self::PORT, $port) === 1 && (int) $port <= 65_535
                    && $port !== self::DEFAULT_PORTS[$scheme]))
            && self::name($host)
            && preg_match(self::PATH, $path) === 1
            && $dotted === []
            && preg_match(self::QUERY, $ask === false ? '' : substr($beforeHash, $ask + 1)) === 1
            && preg_match(self::FRAGMENT, $hash === false ? '' : substr($tail, $hash + 1)) === 1;

        return $sound ? [$scheme, $host, $port] : null;
    }

    /** Whether `host` is a host name the parser writes as it is: no label empty, and no number. */
    private static function name(string $host): bool
    {
        $labels = explode('.', $host);

        return array_all($labels, self::label(...)) && !self::numeric($labels[\count($labels) - 1]);
    }

    private static function label(string $written): bool
    {
        return preg_match(self::LABEL, $written) === 1
            && (!str_starts_with($written, 'xn--') || self::punycode($written));
    }

    /** Whether the last label of a host is a number, which the parser reads as an IPv4 address. */
    private static function numeric(string $last): bool
    {
        return preg_match('/^(?:[0-9]+|0[xX][0-9a-fA-F]*)$/D', $last) === 1;
    }

    /** Whether the label `written` in IDNA's ASCII form is Punycode that names a label beyond ASCII. */
    private static function punycode(string $written): bool
    {
        $decoded = str_ends_with($written, '-') ? null : self::decode(substr($written, 4));

        return $decoded !== null && array_any($decoded, static fn(int $code): bool => $code > 0x7F);
    }

    /**
     * The code points the Punycode `text` (RFC 3492) decodes to, or nothing where it decodes to
     * none.
     *
     * @return ?list<int>
     */
    public static function decode(string $text): ?array
    {
        $at = strrpos($text, '-');
        $basic = $at === false ? '' : substr($text, 0, $at);
        $output = $basic === '' ? [] : array_map(\ord(...), str_split($basic));
        if (array_any($output, static fn(int $code): bool => $code > 0x7F)) {
            return null;
        }
        $n = 0x80;
        $i = 0;
        $bias = 72;
        $index = $at === false ? 0 : $at + 1;
        $length = \strlen($text);
        while ($index < $length) {
            $old = $i;
            $weight = 1;
            for ($k = self::BASE; ; $k += self::BASE) {
                $digit = self::digitOf(\ord($text[$index] ?? "\0"));
                ++$index;
                if ($digit === null) {
                    return null;
                }
                $i += $digit * $weight;
                $t = $k <= $bias ? self::T_MIN : ($k >= $bias + self::T_MAX ? self::T_MAX : $k - $bias);
                if ($digit < $t) {
                    break;
                }
                $weight *= self::BASE - $t;
                if ($i > 0x7FFF_FFFF || $weight > 0x7FFF_FFFF) {
                    return null;
                }
            }
            $count = \count($output) + 1;
            $bias = self::adapt($i - $old, $count, $old === 0);
            $n += intdiv($i, $count);
            $i %= $count;
            if ($n > 0x10_FFFF || ($n >= 0xD800 && $n < 0xE000)) {
                return null;
            }
            array_splice($output, $i, 0, [$n]);
            ++$i;
        }

        return $output;
    }

    /** The value of a Punycode digit, or nothing where it is none. */
    private static function digitOf(int $code): ?int
    {
        return match (true) {
            $code >= 0x61 && $code <= 0x7A => $code - 0x61,
            $code >= 0x30 && $code <= 0x39 => $code - 0x30 + 26,
            default => null,
        };
    }

    private static function adapt(int $delta, int $length, bool $first): int
    {
        $scaled = $first ? intdiv($delta, self::DAMP) : $delta >> 1;
        $scaled += intdiv($scaled, $length);
        $k = 0;
        while ($scaled > ((self::BASE - self::T_MIN) * self::T_MAX) >> 1) {
            $scaled = intdiv($scaled, self::BASE - self::T_MIN);
            $k += self::BASE;
        }

        return $k + intdiv((self::BASE - self::T_MIN + 1) * $scaled, $scaled + self::SKEW);
    }

    /**
     * The host, in lower case, and any port that is not the scheme's own, of the `https:` or
     * `http:` URL `text`, as the parser reads it, where it names a host name and no user or
     * password.
     */
    public static function hostOf(string $text): ?string
    {
        $trimmed = str_replace(["\t", "\n", "\r"], '', trim($text, "\x00..\x20"));
        if (preg_match('/^(https?):[\/\\\\]*/i', $trimmed, $scheme) !== 1) {
            return null;
        }
        $rest = substr($trimmed, \strlen($scheme[0]));
        $authority = substr($rest, 0, strcspn($rest, '/?#\\'));
        $at = strrpos($authority, '@');
        if ($at !== false && !\in_array(substr($authority, 0, $at), ['', ':'], true)) {
            return null;
        }
        $hosted = $at === false ? $authority : substr($authority, $at + 1);
        $colon = strrpos($hosted, ':');
        $port = $colon === false ? '' : substr($hosted, $colon + 1);
        // Each escape is the byte it names, and a byte beyond ASCII is no host name here.
        $host = strtolower(rawurldecode($colon === false ? $hosted : substr($hosted, 0, $colon)));
        $labels = explode('.', $host);
        $count = \count($labels);
        $last = $labels[$count - 1] === '' && $count > 1 ? $labels[$count - 2] : $labels[$count - 1];
        $sound = preg_match('/^[0-9]*$/D', $port) === 1
            && (int) $port <= 65_535
            && $host !== ''
            && array_all($labels, static fn(string $one): bool => $one === '' || self::label($one))
            && !self::numeric($last);
        if (!$sound) {
            return null;
        }
        $own = self::DEFAULT_PORTS[strtolower($scheme[1])] ?? '';
        $kept = $port === '' || (int) $port === (int) $own ? '' : ':' . (int) $port;

        return "{$host}{$kept}";
    }

    /**
     * Whether `text` is a host name as DNS writes one: labels of 1 to 63 ASCII letters, digits
     * and hyphens, none beginning or ending with a hyphen, at most 253 bytes with one dot of the
     * root after them, and a last label that is no number.
     */
    public static function hostName(string $text): bool
    {
        $name = str_ends_with($text, '.') ? substr($text, 0, -1) : $text;
        $labels = explode('.', $name);

        return \strlen($name) <= 253
            && array_all(
                $labels,
                static fn(string $one): bool => preg_match('/^[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$/D', $one) === 1,
            )
            && !self::numeric($labels[\count($labels) - 1]);
    }

    /**
     * `text` split as RFC 3986's Appendix B splits a URI: its scheme, its authority, its path and
     * its query, each but the path nothing where it is not there.
     *
     * @return array{?string, ?string, string, ?string}
     */
    public static function split(string $text): array
    {
        $first = strcspn($text, ':/?#');
        $schemed = $first > 0 && ($text[$first] ?? '') === ':';
        $rest = $schemed ? substr($text, $first + 1) : $text;
        $authority = null;
        if (str_starts_with($rest, '//')) {
            $after = substr($rest, 2);
            $end = strcspn($after, '/?#');
            $authority = substr($after, 0, $end);
            $rest = substr($after, $end);
        }
        $hash = strpos($rest, '#');
        $before = $hash === false ? $rest : substr($rest, 0, $hash);
        $ask = strpos($before, '?');

        return [
            $schemed ? substr($text, 0, $first) : null,
            $authority,
            $ask === false ? $before : substr($before, 0, $ask),
            $ask === false ? null : substr($before, $ask + 1),
        ];
    }
}
