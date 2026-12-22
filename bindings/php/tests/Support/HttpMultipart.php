<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\Boundary;
use Lunarlight\Http\FormPart;
use Lunarlight\Http\Multipart;
use Lunarlight\Http\MultipartError;
use Lunarlight\Http\MultipartLimits;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Http\` answer the vectors of a form posted in parts, as the
 * crate's own runner answers them: a body read, one part of a name asked for, the boundary a
 * `Content-Type` names, and whether a name is safe as a file's.
 */
final class HttpMultipart
{
    /** The kind of case answered here, by how a case's name starts. */
    public const string KIND = 'multipart/';

    /** Whether `case` is of {@see self::KIND}. */
    public static function answers(string $case): bool
    {
        return str_starts_with($case, self::KIND);
    }

    /**
     * What the case `case` of {@see self::KIND} answers, as the vector holds it: a refusal by its
     * kind, the byte of the body it is at, and the part it is in where it is in one.
     *
     * @return array<string, mixed>
     */
    public static function answer(string $case, Input $input): array
    {
        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'multipart/boundary/') => Boundary::of($input->text('content_type'))?->text,
                str_starts_with($case, 'multipart/name/') => Multipart::isSafeName($input->text('text')),
                str_starts_with($case, 'multipart/get/') => self::got($input->text('name'), $input),
                str_starts_with($case, 'multipart/read/') => self::parts(self::read($input)),
                default => throw new RuntimeException("{$case} is no case of a form in parts"),
            }];
        } catch (MultipartError $refused) {
            $places = ['error' => $refused->kind(), 'at' => $refused->at];

            return $refused->part === null ? $places : [...$places, 'part' => $refused->part];
        }
    }

    /**
     * The content of the part named `name` of a case's body, or null where it has none. The name is
     * read off the case before its body is, so a body that is refused leaves no member unread.
     */
    private static function got(string $name, Input $input): ?string
    {
        return self::read($input)->get($name)?->content()->expose();
    }

    /** The body of a case, read between the lines of its boundary within the limits it names. */
    private static function read(Input $input): Multipart
    {
        $most = static fn(string $name): ?int => $input->has($name) ? $input->number($name) : null;
        $boundary = Boundary::read($input->text('boundary'))
            ?? throw new RuntimeException('the case has no boundary');

        return Multipart::read($input->text('body'), $boundary, new MultipartLimits(
            $most('most_bytes'),
            $most('most_parts'),
            $most('most_header_bytes'),
            $most('most_part_bytes'),
            $most('most_name_bytes'),
        ));
    }

    /**
     * Each part of `read` with what it says of itself, and the first name given twice.
     *
     * @return array<string, mixed>
     */
    private static function parts(Multipart $read): array
    {
        return [
            'parts' => array_map(static fn(FormPart $part): array => [
                'name' => $part->name,
                'file_name' => $part->fileName,
                'safe_name' => $part->safeName,
                'content_type' => $part->contentType,
                'headers' => $part->headers(),
                'content' => $part->content()->expose(),
                'at' => $part->at,
            ], $read->parts()),
            'repeated' => $read->repeated,
        ];
    }
}
