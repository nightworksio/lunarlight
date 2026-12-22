<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Http\Boundary;
use Lunarlight\Http\FormPart;
use Lunarlight\Http\Multipart;
use Lunarlight\Http\MultipartError;
use Lunarlight\Http\MultipartKind;
use Lunarlight\Http\MultipartLimits;
use Lunarlight\Problem\Code;
use PHPUnit\Framework\TestCase;
use ValueError;

/**
 * What the extension's reader of a form posted in parts answers, held to the value: each part with
 * what it says of itself, the limits a body is read within, each given its own bound, the boundary
 * a `Content-Type` names, and a refusal's kind, its byte and its part.
 */
final class HttpMultipartTest extends TestCase
{
    /** The headers of a field named `a`, and the empty line after them. */
    private const string A = "Content-Disposition: form-data; name=\"a\"\r\n\r\n";

    /** A field, a file whose name is no segment of a path, and a second field of the first's name. */
    private const string BODY = "--b\r\n" . self::A . "one\r\n"
        . "--b\r\nContent-Disposition: form-data; name=\"f\"; filename=\"../x.bin\"\r\n"
        . "Content-Type: Application/Octet-Stream\r\nX-Note:  kept \r\n\r\n\xff\x00\r\n"
        . "--b\r\n" . self::A . "three\r\n--b--\r\n";

    public function testEachPartSaysItsNameItsFileItsHeadersAndItsContent(): void
    {
        $form = self::read(self::BODY);
        $parts = $form->parts();

        self::assertCount(3, $parts);
        [$field, $file, $again] = $parts;
        self::assertSame(
            ['a', null, null, null, 5, 'one'],
            [...self::said($field), $field->content()->expose()],
        );
        self::assertSame(
            ['f', '../x.bin', null, 'Application/Octet-Stream', 59, "\xff\x00"],
            [...self::said($file), $file->content()->expose()],
        );
        self::assertSame([['content-disposition', 'form-data; name="a"']], $field->headers());
        self::assertSame(
            [
                ['content-disposition', 'form-data; name="f"; filename="../x.bin"'],
                ['content-type', 'Application/Octet-Stream'],
                ['x-note', 'kept'],
            ],
            $file->headers(),
        );
        self::assertSame(['a', 'three'], [$again->name, $again->content()->expose()]);
        self::assertSame(['name' => 'f', 'fileName' => '../x.bin', 'bytes' => 2], $file->__debugInfo());
        self::assertSame(['name' => 'a', 'fileName' => null, 'bytes' => 3], $field->__debugInfo());
        self::assertSame(['names' => ['a', 'f', 'a']], $form->__debugInfo());
    }

    public function testAFileNameIsSafeWhereItIsOneSegmentOfAPath(): void
    {
        $named = static fn(string $file): ?FormPart => self::read(
            "--b\r\nContent-Disposition: form-data; name=\"f\"; filename=\"{$file}\"\r\n\r\nv\r\n--b--",
        )->get('f');

        self::assertSame(['ok.png', 'ok.png'], [$named('ok.png')?->fileName, $named('ok.png')?->safeName]);
        self::assertSame(["a\nb", null], [$named('a%0Ab')?->fileName, $named('a%0Ab')?->safeName]);
        self::assertSame(['', null], [$named('')?->fileName, $named('')?->safeName]);
        self::assertTrue(Multipart::isSafeName('.profile'));
        foreach (['', '..', 'a/b', 'a\\b', "a\0b"] as $unsafe) {
            self::assertFalse(Multipart::isSafeName($unsafe), json_encode($unsafe, JSON_THROW_ON_ERROR));
        }
    }

    public function testAPartIsAskedForByItsNameAndANameGivenTwiceIsNoOnePart(): void
    {
        $form = self::read(self::BODY);

        self::assertSame('f', $form->get('f')?->name);
        self::assertNull($form->get('F'));
        self::assertSame('a', $form->repeated);
        self::assertSame(
            ['one', 'three'],
            array_map(static fn(FormPart $part): string => $part->content()->expose(), $form->all('a')),
        );
        self::assertSame([], $form->all('none'));
        $refused = self::refused(static fn(): mixed => $form->get('a'));
        $third = \strlen(self::BODY) - \strlen(self::A . "three\r\n--b--\r\n");
        self::assertSame(
            [MultipartKind::Repeated, MultipartKind::Repeated, 'repeated', $third, 2],
            [$refused->reason, $refused->reason(), $refused->kind(), $refused->at, $refused->part],
        );

        $once = self::read("--b\r\n" . self::A . "one\r\n--b--");
        self::assertNull($once->repeated);
        self::assertSame('one', $once->get('a')?->content()->expose());
        self::assertSame([], self::read('--b--')->parts());
    }

    public function testTheLimitsAreThoseGivenOrTheReadersOwnEachItsOwnBound(): void
    {
        $bounds = static fn(MultipartLimits $limits): array => [
            $limits->mostBytes,
            $limits->mostParts,
            $limits->mostHeaderBytes,
            $limits->mostPartBytes,
            $limits->mostNameBytes,
        ];

        self::assertSame([2, 3, 4, 5, 6], $bounds(new MultipartLimits(2, 3, 4, 5, 6)));
        self::assertSame([0, 0, 0, 0, 0], $bounds(new MultipartLimits(0, 0, 0, 0, 0)));
        self::assertSame(
            [
                MultipartLimits::MOST_BYTES,
                MultipartLimits::MOST_PARTS,
                MultipartLimits::MOST_HEADER_BYTES,
                MultipartLimits::MOST_PART_BYTES,
                MultipartLimits::MOST_NAME_BYTES,
            ],
            $bounds(new MultipartLimits()),
        );
        foreach ([0, 1, 2, 3, 4] as $place) {
            $given = [null, null, null, null, null];
            $given[$place] = -1;
            try {
                new MultipartLimits(...$given);
                self::fail("a bound below zero is taken at {$place}");
            } catch (ValueError $refused) {
                self::assertStringContainsString('-1', $refused->getMessage());
            }
        }
    }

    public function testABodyPastABoundIsRefusedByItsKindItsByteAndItsPart(): void
    {
        $body = "--b\r\n" . self::A . "one\r\n--b\r\n" . self::A . "three\r\n--b--";
        $second = 5 + \strlen(self::A) + 5 + 5;
        $exact = [\strlen($body), 2, \strlen(self::A) - 4, 5, 1];
        self::assertCount(2, self::read($body, new MultipartLimits(...$exact))->parts());

        $cases = [
            [0, \strlen($body) - 1, MultipartKind::TooLong, 'too_long', \strlen($body) - 1, null],
            [1, 1, MultipartKind::TooMany, 'too_many', $second, 1],
            [2, \strlen(self::A) - 5, MultipartKind::HeaderTooLong, 'header_too_long', 5, 0],
            [3, 4, MultipartKind::PartTooLong, 'part_too_long', $second + \strlen(self::A), 1],
            [4, 0, MultipartKind::NameTooLong, 'name_too_long', 5, 0],
        ];
        foreach ($cases as [$place, $bound, $reason, $kind, $at, $part]) {
            $limits = $exact;
            $limits[$place] = $bound;
            $refused = self::refused(static fn(): mixed => self::read($body, new MultipartLimits(...$limits)));
            self::assertSame(
                [$reason, $kind, $at, $part],
                [$refused->reason, $refused->kind(), $refused->at, $refused->part],
                $kind,
            );
        }
    }

    public function testABodyNotWrittenAsAFormIsRefusedWhereItsFaultIs(): void
    {
        $cases = [
            ['nothing', MultipartKind::Unopened, 7, null],
            ['--b', MultipartKind::Delimiter, 0, null],
            ["--b--\r\n--b\r\n", MultipartKind::AfterClose, 7, null],
            ["--b\r\nno header\r\n\r\nv\r\n--b--", MultipartKind::Header, 5, 0],
            ["--b\r\nContent-Type: text/plain\r\n\r\nv\r\n--b--", MultipartKind::Disposition, 5, 0],
            ["--b\r\n" . self::A . 'one', MultipartKind::Unclosed, 5 + \strlen(self::A) + 3, 0],
        ];
        foreach ($cases as [$body, $reason, $at, $part]) {
            $refused = self::refused(static fn(): mixed => self::read($body));
            self::assertSame([$reason, $at, $part], [$refused->reason, $refused->at, $refused->part], $reason->value);
            self::assertSame($reason->value, $refused->kind());
        }
        $refused = self::refused(static fn(): mixed => self::read("--b\r\n" . self::A . 'one'));
        self::assertSame(
            'the body ends before the boundary that ends its last part, at byte 52 of the body, in part 0',
            $refused->getMessage(),
        );
    }

    public function testABoundaryIsTheOneAContentTypeNames(): void
    {
        self::assertSame('b', Boundary::read('b')?->text);
        self::assertSame('a b', Boundary::read('a b')?->text);
        self::assertSame(Boundary::MOST_BYTES, \strlen((string) Boundary::read(str_repeat('x', 70))?->text));
        foreach (['', 'a ', 'a"b', str_repeat('x', 71)] as $none) {
            self::assertNull(Boundary::read($none), $none);
        }
        self::assertSame('a b', Boundary::of('Multipart/Form-Data; charset=utf-8; BOUNDARY="a b"')?->text);
        $unnamed = [
            'multipart/form-data',
            'multipart/mixed; boundary=b',
            'multipart/form-data; boundary=b; boundary=b',
        ];
        foreach ($unnamed as $none) {
            self::assertNull(Boundary::of($none), $none);
        }
        self::assertSame('multipart/form-data', \constant(Multipart::class . '::MEDIA'));
    }

    public function testARefusalExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0072', 400, 'Unread', 'See the detail.', 'https://acme.example/errors');
        $problem = self::refused(static fn(): mixed => self::read('nothing'))->explain($code);

        self::assertSame(
            [
                'ACME_E0072',
                'A form in parts is not written as one.',
                'Nothing of it is used.',
                'Send it as RFC 7578 writes multipart/form-data, as the detail says.',
                'no line of the body is its boundary, at byte 7 of the body',
            ],
            [$problem->code->code, $problem->what, $problem->means, $problem->todo, $problem->detail()],
        );
    }

    /** `body` read between the lines of the boundary `b`. */
    private static function read(string $body, ?MultipartLimits $limits = null): Multipart
    {
        $boundary = Boundary::read('b');
        self::assertNotNull($boundary);

        return $limits === null ? Multipart::read($body, $boundary) : Multipart::read($body, $boundary, $limits);
    }

    /**
     * What `part` says of itself beside its headers and its content.
     *
     * @return list<int|string|null>
     */
    private static function said(FormPart $part): array
    {
        return [$part->name, $part->fileName, $part->safeName, $part->contentType, $part->at];
    }

    /** @param Closure(): mixed $read */
    private static function refused(Closure $read): MultipartError
    {
        try {
            $read();
        } catch (MultipartError $refused) {
            return $refused;
        }
        self::fail('the form is read');
    }
}
