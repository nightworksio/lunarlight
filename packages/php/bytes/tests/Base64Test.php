<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\Base64;
use PHPUnit\Framework\TestCase;

/** The texts are the TypeScript bytes package's test of `fromBase64`, which reads them the same. */
final class Base64Test extends TestCase
{
    public function testBase64IsReadAsAnEncoderWritesIt(): void
    {
        $encodings = [
            '' => '',
            'f' => 'Zg==',
            'fo' => 'Zm8=',
            'foo' => 'Zm9v',
            'foob' => 'Zm9vYg==',
            'fooba' => 'Zm9vYmE=',
            "\u{FF}\u{FE}?>" => 'w7/Dvj8+',
            "\xFB\xFF\xBF" => '+/+/',
            "\0\0\0\xFF\xFF" => 'AAAA//8=',
        ];
        foreach ($encodings as $bytes => $encoded) {
            self::assertSame($bytes, Base64::decoded($encoded), $encoded);
        }
    }

    public function testEveryOtherSpellingIsRefused(): void
    {
        $wrong = ['Zg', 'Zh==', 'Zg=', 'Z===', 'Zm9v Zg==', ' Zg=', 'Zg==Zg==', '====', 'Zm-v', 'Zm_v', 'Zm9='];
        foreach ([...$wrong, "Zg==\n", "Zm9v\r\nZg=="] as $text) {
            self::assertNull(Base64::decoded($text), $text);
        }
    }
}
