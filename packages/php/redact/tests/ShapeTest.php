<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Bytes\Extension;
use Lunarlight\Redact\Checksum;
use Lunarlight\Redact\Internal\Pattern;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Report;
use Lunarlight\Redact\Shape;
use PHPUnit\Framework\TestCase;

final class ShapeTest extends TestCase
{
    public function testTheFirstGroupIsWhatIsRemoved(): void
    {
        self::assertSame('pin', new Shape('pin', 'pin=([0-9]+)')->name);
        self::assertSame(['12', '345'], self::found(Own::shape('pin', 'pin=([0-9]+)'), 'pin=12 pin= pin=345'));
        self::assertSame(['pin=12'], self::found(Own::shape('pin', 'pin=[0-9]+'), 'a pin=12'));
        self::assertSame(['secret', '1'], self::found(Own::shape('pin', 'pin=([0-9]+)|secret'), 'a secret pin=1'));
    }

    public function testNothingIsNotSomethingToRemove(): void
    {
        self::assertSame(['xx'], self::found(Own::shape('none', 'x*'), 'abxxc'));
        self::assertSame([], self::found(Own::shape('none', '|x'), 'abxxc'));
        self::assertSame(['a', 'a', 'c'], self::found(Own::shape('none', 'a|c|'), 'aabc'));
    }

    public function testAPatternIsReadOverBytesAndItsEndIsTheEnd(): void
    {
        self::assertSame(["\xC3"], self::found(Own::shape('byte', '[^a-z]'), "a\xC3"));
        self::assertSame([], self::found(Own::shape('end', 'a$'), "a\n"));
    }

    public function testAProofDecidesByWhatWouldBeRemoved(): void
    {
        self::assertSame(['id a1'], self::found(Own::shape('id', 'id [0-9a-z]+', '[0-9]'), 'id card id a1 id'));
    }

    public function testAPatternThatCannotBeReadIsRefusedByName(): void
    {
        foreach ([['(', null], ['a', '['], ['a', '(?i)a']] as [$pattern, $proof]) {
            try {
                new Shape('ours', $pattern, $proof);
                self::fail("{$pattern} can be read");
            } catch (InvalidRule $refused) {
                self::assertSame('pattern', $refused->kind);
                self::assertStringStartsWith('the pattern of the shape ours cannot be read: ', $refused->getMessage());
            }
        }
    }

    /** What the reader takes, PCRE compiles; where it would not, PCRE's reason is the answer. */
    public function testAPatternPcreCannotCompileIsRefusedWithItsReason(): void
    {
        try {
            new Pattern('ours', '(');
            self::fail('( can be compiled');
        } catch (InvalidRule $refused) {
            self::assertSame('pattern', $refused->kind);
            self::assertStringStartsWith(
                'the pattern of the shape ours cannot be read: preg_match(): ',
                $refused->getMessage(),
            );
        }
    }

    /** PCRE answers the same for "nothing found" and "given up" to whoever does not look. */
    public function testALineThatPcreGivesUpOnIsRemoved(): void
    {
        $line = str_repeat('a', 5_000) . ' hunter2';
        $redactors = Extension::without(static fn(): array => [
            new Redactor(shapes: [new Shape('slow', '(?:(?:a+)+)+b(hunter)')]),
            new Redactor(shapes: [new Shape('slow', 'a+', '(?:(?:a+)+)+[bc]')]),
        ]);
        $answers = [];
        $jit = ini_set('pcre.jit', '0');
        $limit = ini_set('pcre.backtrack_limit', '1000');
        try {
            $report = new Report();
            foreach ($redactors as $redactor) {
                $answers[] = $redactor->text("before\n{$line}\nafter", $report);
            }
        } finally {
            ini_set('pcre.jit', (string) $jit);
            ini_set('pcre.backtrack_limit', (string) $limit);
        }
        self::assertSame(["before\n[REDACTED]\nafter", "before\n[REDACTED] hunter2\nafter"], $answers);
        self::assertSame(['shape:slow' => 2], $report->toArray());
    }

    public function testAVendorsKeyIsTakenByItsPrefixAndItsLength(): void
    {
        $hex = str_repeat('0123456789abcdef', 2);
        $keys = [
            ['anthropic', 'sk-' . 'ant-api03-' . self::body(93) . 'AA'],
            ['anthropic', 'sk-' . 'ant-admin01-' . self::body(93) . 'AA'],
            ['anthropic', 'sk-' . 'ant-oat01-' . self::body(93) . 'AA'],
            ['openai', 'sk-' . 'proj-' . self::body(156)],
            ['openai', 'sk-' . 'admin-' . self::body(60)],
            ['openai', 'sk-' . 'svcacct-' . self::body(156)],
            ['openai', 'sk-' . self::body(20) . 'T3BlbkFJ' . self::body(20)],
            ['linear', 'lin_' . 'api_' . self::body(40)],
            ['linear', 'lin_' . 'oauth_' . self::body(64)],
            ['npm', 'npm_' . self::body(36)],
            ['shopify', 'shp' . 'at_' . $hex],
            ['shopify', 'shp' . 'rt_' . $hex],
            ['shopify', 'shp' . 'ss_' . $hex],
            ['sendgrid', 'S' . 'G.' . self::body(22) . '.' . self::body(43)],
            ['cloudflare', 'cf' . 'ut_' . self::body(46)],
            ['cloudflare', 'cf' . 'at_' . self::body(46)],
            ['cloudflare', 'cf' . 'k_' . self::body(46)],
            ['cloudflare', 'cf' . 'oat_' . self::body(40)],
        ];
        foreach ($keys as [$name, $key]) {
            $shape = self::standard($name);
            $lines = [$key, "KEY={$key}", "\"key\": \"{$key}\",", "Authorization: {$key}", 'said:\n' . $key,
                "key%3D{$key}&a=b"];
            foreach ($lines as $line) {
                self::assertSame([$key], self::found($shape, $line), "{$name} in {$line}");
            }
        }
    }

    public function testWhatOnlyStartsLikeAVendorsKeyIsLeft(): void
    {
        $near = [
            ['anthropic', 'export ANTHROPIC_API_KEY=sk-ant-...'],
            ['anthropic', 'sk-' . 'ant-api03-' . self::body(19)],
            ['anthropic', 'sk-' . 'ant-' . self::body(40)],
            ['openai', 'a task-specific tool, a desk-admin-panel-component'],
            ['openai', 'task-' . self::body(48)],
            ['openai', 'sk-admin-panel-component-wrapper-for-review'],
            ['openai', 'use sk-learn-and-its-examples-for-classification'],
            ['openai', 'sk-' . 'proj-' . self::body(19)],
            ['openai', 'sk-' . self::body(31)],
            ['linear', 'lin_' . 'api_' . self::body(39)],
            ['linear', 'lin_' . 'wh_' . self::body(40)],
            ['npm', 'npm_config_cache npm_package_name npm_lifecycle_event'],
            ['npm', 'npm_' . self::body(35)],
            ['shopify', 'shp' . 'at_' . self::body(31)],
            ['sendgrid', 'SG.example.com and SG.mail.send'],
            ['sendgrid', 'S' . 'G.' . self::body(22) . '.' . self::body(39)],
            ['cloudflare', 'cf' . 'ut_' . self::body(39)],
            ['cloudflare', 'cfoat_ is what wrangler login hands out'],
        ];
        foreach ($near as [$name, $line]) {
            self::assertSame([], self::found(self::standard($name), $line), "{$name} in {$line}");
        }
    }

    public function testAnIbanIsTakenWhereItsChecksumHolds(): void
    {
        $iban = self::standard('iban');
        $taken = [
            ['IBAN NL91ABNA0417164300 voor', 'NL91ABNA0417164300'],
            ['IBAN: NL91 ABNA 0417 1643 00.', 'NL91 ABNA 0417 1643 00'],
            ['rekening BE68 5390 0754 7034 2026', 'BE68 5390 0754 7034'],
            ['/IBAN/DE89370400440532013000/BIC/', 'DE89370400440532013000'],
            ['to:\nGB29NWBK60161331926819', 'GB29NWBK60161331926819'],
            ['iban%3DNO9386011117947', 'NO9386011117947'],
            ['NL91ABNA0417164300', 'NL91ABNA0417164300'],
        ];
        foreach ($taken as [$line, $value]) {
            self::assertSame([$value], self::found($iban, $line), $line);
        }
        $left = ['IBAN NL91ABNA0417164301', 'IBAN NL00BANK0123456789', 'XNL91ABNA0417164300', 'NL91ABNA0417164300X',
            ':25:NL91ABNA0417164300EUR', 'nl91abna0417164300', 'RF18539007547034', 'order AB12CDEF3456789012 shipped',
            'NL91 ABNA 0417 1643 0012'];
        foreach ($left as $line) {
            self::assertSame([], self::found($iban, $line), $line);
        }
    }

    public function testABsnIsTakenWhereItsElevenTestHolds(): void
    {
        $bsn = self::standard('bsn');
        $taken = [
            ['BSN 123456782.', '123456782'],
            ['bsn=111222333&a=b', '111222333'],
            ['"bsn": "123456782"', '123456782'],
            ['%20123456782', '123456782'],
            ['\n123456782', '123456782'],
            ['burgerservicenummer: 123456782, geboren', '123456782'],
            ['(123456782)', '123456782'],
        ];
        foreach ($taken as [$line, $value]) {
            self::assertSame([$value], self::found($bsn, $line), $line);
        }
        $left = ['order 123456789 shipped', '123456782,50 euro', '1.123456782', '3.141592653', 'order-123456782',
            'user_123456782', '1234567820', '12345678', 'a123456782', '123456782ms', '1234.56.782', '000000000'];
        foreach ($left as $line) {
            self::assertSame([], self::found($bsn, $line), $line);
        }
    }

    public function testAChecksumKeepsItsValueAndAProofIsAskedOfIt(): void
    {
        $checked = Own::shape('account', 'account ([A-Z0-9 ]+)', null, Checksum::Iban);
        self::assertSame(['BE68 5390 0754 7034'], self::found($checked, 'account BE68 5390 0754 7034 2026'));
        $proven = Own::shape('account', 'account ([A-Z0-9 ]+)', '^NL', Checksum::Iban);
        self::assertSame([], self::found($proven, 'account BE68 5390 0754 7034'));
        self::assertSame(['NL91 ABNA 0417 1643 00'], self::found($proven, 'account NL91 ABNA 0417 1643 00'));
        self::assertSame(['BE68 5390 0754 7034'], self::found($checked->own(), 'account BE68 5390 0754 7034 2026'));
    }

    /** The shape that ships as `name`, as the package's own code reads it. */
    private static function standard(string $name): Shape
    {
        $shapes = Extension::without(static fn(): array => Shape::standard());
        $found = array_values(array_filter($shapes, static fn(Shape $shape): bool => $shape->name === $name));
        self::assertCount(1, $found, $name);

        return $found[0];
    }

    /** A body of `length` characters for a made-up token, of the letters and digits a random one has. */
    private static function body(int $length): string
    {
        return substr(str_repeat('n0tAr3alK3yF0rAny', intdiv($length, 17) + 1), 0, $length);
    }

    /** @return list<string> */
    private static function found(Shape $shape, string $line): array
    {
        return array_map(
            static fn(array $range): string => substr($line, $range[0], $range[1] - $range[0]),
            $shape->found($line),
        );
    }
}
