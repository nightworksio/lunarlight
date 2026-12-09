<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\MediaReading;
use Lunarlight\Http\MediaType;
use Lunarlight\Http\Response;
use PHPUnit\Framework\TestCase;

final class MediaTypeTest extends TestCase
{
    public function testAMediaTypeIsItsEssenceInLowerCaseAndItsParametersAsWritten(): void
    {
        $media = MediaType::parse('  Application/VND.Api+JSON ; Charset="UTF-8";version=2  ')
            ?? self::fail('the media type was refused');
        self::assertSame(
            ['application/vnd.api+json', 'application', 'vnd.api+json', 'json', 'UTF-8', '2', null],
            [
                $media->essence(),
                $media->type(),
                $media->subtype(),
                $media->suffix(),
                $media->parameter('CHARSET'),
                $media->parameter('version'),
                $media->parameter('boundary'),
            ],
        );
        self::assertSame([['charset', 'UTF-8'], ['version', '2']], $media->parameters());
        self::assertSame('application/vnd.api+json; charset=UTF-8; version=2', $media->written());
    }

    public function testJsonAndXmlAreToldByTheirNamesAndTheirSuffixes(): void
    {
        foreach ([MediaType::JSON, MediaType::PROBLEM, 'application/ld+json'] as $json) {
            self::assertTrue(MediaType::parse($json)?->isJson(), $json);
            self::assertFalse(MediaType::parse($json)->isXml(), $json);
        }
        foreach ([MediaType::XML, 'text/xml', 'image/svg+xml'] as $xml) {
            self::assertTrue(MediaType::parse($xml)?->isXml(), $xml);
            self::assertFalse(MediaType::parse($xml)->isJson(), $xml);
        }
        foreach ([MediaType::TEXT, MediaType::HTML, MediaType::FORM, MediaType::OCTET_STREAM, 'a/b+'] as $neither) {
            $media = MediaType::parse($neither) ?? self::fail("{$neither} was refused");
            self::assertFalse($media->isJson() || $media->isXml(), $neither);
        }
        self::assertNull(MediaType::parse('a/b+')?->suffix());
    }

    public function testAValueThatIsNoTokenIsWrittenQuotedWithItsEscapes(): void
    {
        $media = MediaType::parse('multipart/form-data; boundary="a b\"c\\\\d"; empty=""');
        self::assertSame('a b"c\d', $media?->parameter('boundary'));
        self::assertSame('multipart/form-data; boundary="a b\"c\\\\d"; empty=""', $media->written());
    }

    public function testATextNotWhollyInTheGrammarOrPastABoundIsNoMediaType(): void
    {
        foreach (['', 'text', 'text/', 'text /plain', 'text/plain; charset', 'text/plain; charset=',
            'text/plain; charset="utf-8', 'text/plain, text/html', "text/plain; a=\"\x01\""] as $refused) {
            self::assertNull(MediaType::parse($refused), $refused);
        }
        $name = str_repeat('a', MediaType::MOST_NAME_BYTES);
        self::assertNotNull(MediaType::parse("{$name}/{$name}"));
        self::assertNull(MediaType::parse("{$name}a/b"));
        $most = implode('', array_map(
            static fn(int $at): string => "; p{$at}=v",
            range(1, MediaType::MOST_PARAMETERS),
        ));
        self::assertNotNull(MediaType::parse("a/b{$most}"));
        self::assertNull(MediaType::parse("a/b{$most}; one=more"));
        self::assertNull(MediaType::parse('a/b; p="' . str_repeat('v', MediaType::MOST_BYTES) . '"'));
    }

    public function testAResponseSaysWhatItsBodyIsByItsContentType(): void
    {
        $typed = static fn(string $type): Response => new Response(200, [['Content-Type', $type]], '');
        self::assertTrue($typed('application/problem+json')->mediaType()?->isJson());
        self::assertNull($typed('not a type')->mediaType());
        self::assertNull((new Response(200, [], ''))->mediaType());
        self::assertNull($typed('application/json; charset')->mediaType());
        self::assertSame(
            'application/json',
            $typed('application/json; charset')->mediaType(MediaReading::Lenient)?->essence(),
        );
    }

    public function testALenientReadingTakesAParameterNoGrammarReads(): void
    {
        $lenient = static fn(string $text): ?MediaType => MediaType::read($text, MediaReading::Lenient);
        $profiled = 'application/ld+json; Profile=https://www.w3.org/ns/activitystreams';
        self::assertNull(MediaType::parse($profiled));
        self::assertSame('https://www.w3.org/ns/activitystreams', $lenient($profiled)?->parameter('profile'));
        $spoken = static fn(string $text): ?string => $lenient($text)?->written();
        self::assertSame('text/plain', $spoken('text/plain; charset'));
        self::assertSame('text/plain; a=b', $spoken('text/plain; charset ; a=b'));
        self::assertSame('text/plain; charset=utf-8', $spoken('text/plain; charset =  utf-8 '));
        self::assertSame('text/plain; charset=""', $spoken('text/plain; charset='));
        self::assertSame('*/*; q="0.5 junk"', $spoken('*/*;q=0.5 junk'));
        self::assertSame('a/b; c=d', $spoken('a/b; c="d"'));
        $refused = ['', 'text', 'text/', 'text/ plain', "t\xC3\xA9/x", 'a/b; c=d"e', 'a/b; c="d', 'a/b; c="d"e',
            'a/b; =c', "a/b; c=\xC3\xA9", "a/b; c=d\x7F", 'a/b c'];
        foreach ($refused as $text) {
            self::assertNull($lenient($text), $text);
        }
        self::assertNull($lenient('a/b' . str_repeat('; p=v', MediaType::MOST_PARAMETERS + 1)));
    }
}
