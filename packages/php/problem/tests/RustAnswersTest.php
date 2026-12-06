<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Problem\Withholder;
use Lunarlight\Tools\Files;
use PHPUnit\Framework\TestCase;

/**
 * What the Rust crate withholds, this package withholds: every line in the digest file the
 * TypeScript package is held to, made the same way and digested the same way.
 *
 * The lines are every text the Rust crate's tests of withholding are written with, and lines put
 * together from the pieces each rule starts at, stops at or looks past. The file holds only a
 * digest of each answer of the Rust crate, and `packages/ts/problem/test/rust/expect.ts` makes it
 * again where the crate changes.
 */
final class RustAnswersTest extends TestCase
{
    private const string EXPECTED = 'packages/ts/problem/test/rust/expected.json';

    private const string TESTS = 'crates/lunarlight-secret/src/withheld/tests.rs';

    /** A string literal of Rust: raw with a hash, raw, or with escapes. */
    private const string LITERAL = '/r#"(.*?)"#|r"(.*?)"|"((?:[^"\\\\]|\\\\.)*)"/s';

    /** An escape of a Rust string literal, a continued line among them. */
    private const string ESCAPE = '/\\\\\\n\\s*|\\\\u\\{([0-9a-fA-F]+)\\}|\\\\x([0-9a-fA-F]{2})|\\\\(.)/s';

    private const array ESCAPES = ['n' => "\n", 'r' => "\r", 't' => "\t", '0' => "\0"];

    private const array NAMES = [
        'api_key', 'PASSWORD', 'X-Api-Key', 'Authorization', 'set-cookie', 'user', 'sid', 'INSIDE',
        'DATA_ROOT', 'Unauthorized', 'apiKey', 'émile_token', 'Été', '',
    ];

    private const array SEPARATORS = [':', '=', ': ', ' = ', ":\u{a0}", ":\u{85}", ":\u{feff}", '=='];

    private const array AROUND = [
        ['', ''],
        ['  ', "\r"],
        ['the call said: ', ' was rejected'],
        ['Bearer ', "\nnext=line\r\n"],
    ];

    public function testEveryLineIsAnsweredAsTheRustCrateAnswersIt(): void
    {
        $expected = json_decode(Files::read(Files::repository(self::EXPECTED)), true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($expected);
        $lines = self::inputs();
        self::assertGreaterThan(3000, \count($lines));
        self::assertCount(\count($lines), $expected, 'the digest file was made from other lines');
        $failed = [];
        foreach ($lines as $at => $line) {
            if (self::digest(self::canonical(self::answered($line))) !== $expected[$at]) {
                $failed[] = "#{$at} " . json_encode($line, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
            }
        }
        self::assertSame([], $failed);
    }

    public function testTheDigestIsTheOneTheTypeScriptPackageWrites(): void
    {
        // FNV-1a of the UTF-16 units, so a character outside the first plane is two of them.
        self::assertSame('811c9dc5', self::digest(''));
        self::assertSame('e40c292c', self::digest('a'));
        self::assertSame('6c0b6c44', self::digest('é'));
        self::assertSame('cb31c4b8', self::digest("\u{1F600}"));
        self::assertNotSame(self::digest('ab'), self::digest('ba'));
    }

    /**
     * What this package makes of `line`, in the shape the Rust probe writes.
     *
     * @return array<string, mixed>
     */
    private static function answered(string $line): array
    {
        $standard = Withholder::standard();
        $worded = Withholder::marking('(set, not shown)') ?? $standard;

        return [
            'withheld' => $standard->withheld($line),
            'text' => $standard->withheldText($line),
            'query' => $standard->withoutQuery($line),
            'credentials' => $standard->withoutCredentials($line),
            'none' => $standard->withheldBy($line, static fn(): bool => false),
            'all' => $standard->withheldBy($line, static fn(): bool => true),
            'secret' => Withholder::isSecret($line),
            'login' => Withholder::login($line),
            'worded' => $worded->withheldText($line),
            'marker' => Withholder::marking($line) !== null,
        ];
    }

    /** @param array<string, mixed> $answer `answer` as JSON whose fields are in one order */
    private static function canonical(array $answer): string
    {
        ksort($answer, SORT_STRING);

        return json_encode(
            $answer,
            JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS | JSON_THROW_ON_ERROR,
        );
    }

    /** FNV-1a of the UTF-16 units of `text`, as eight hexadecimal digits. */
    private static function digest(string $text): string
    {
        $hash = 0x811C_9DC5;
        $units = unpack('v*', mb_convert_encoding($text, 'UTF-16LE', 'UTF-8'));
        foreach (array_filter(\is_array($units) ? $units : [], is_int(...)) as $unit) {
            $hash = (($hash ^ $unit) * 0x0100_0193) & 0xFFFF_FFFF;
        }

        return str_pad(dechex($hash), 8, '0', STR_PAD_LEFT);
    }

    /** @return list<string> every line that is asked, in the order the digest file holds them */
    private static function inputs(): array
    {
        $credential = implode('', ['abcdef', '1234', '567890']);
        $made = [];
        foreach (self::NAMES as $name) {
            foreach (self::SEPARATORS as $separator) {
                foreach (self::values($credential) as $value) {
                    foreach (self::AROUND as [$before, $after]) {
                        $made[] = "{$before}{$name}{$separator}{$value}{$after}";
                    }
                }
            }
        }

        return [...self::written($credential), ...$made];
    }

    /** @return list<string> */
    private static function values(string $credential): array
    {
        return [
            $credential, 'two words', '', ' ', '[REDACTED]', '[RED', 'http://ana:pw@host.example/x?k=v',
            'https://host.example/api/0123456789abcdef0123/x', 'https://host.example/token/abc/def#f',
            'https://host.example:8443/a?', 'v=1:2',
        ];
    }

    /** @return list<string> every text the Rust tests of withholding are written with */
    private static function written(string $credential): array
    {
        preg_match_all(
            self::LITERAL,
            Files::read(Files::repository(self::TESTS)),
            $literals,
            PREG_SET_ORDER | PREG_UNMATCHED_AS_NULL,
        );

        return array_map(
            static fn(array $literal): string => str_replace(
                ['{secret}', '{REDACTED}'],
                [$credential, '[REDACTED]'],
                $literal[1] ?? $literal[2] ?? self::unescaped($literal[3] ?? ''),
            ),
            $literals,
        );
    }

    /** The text a Rust string literal writes, with its escapes and its continued lines. */
    private static function unescaped(string $literal): string
    {
        return (string) preg_replace_callback(
            self::ESCAPE,
            static function (array $escape): string {
                $code = $escape[1] ?? $escape[2] ?? null;
                if ($code !== null) {
                    return mb_chr((int) hexdec($code), 'UTF-8');
                }
                $one = $escape[3] ?? null;

                return $one === null ? '' : self::ESCAPES[$one] ?? $one;
            },
            $literal,
            flags: PREG_UNMATCHED_AS_NULL,
        );
    }
}
