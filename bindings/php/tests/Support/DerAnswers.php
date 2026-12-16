<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\DerReader;
use Lunarlight\Crypto\Pem;
use Lunarlight\Crypto\Tag;
use Lunarlight\Crypto\TagClass;
use Lunarlight\Secret\Secret;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `der/`, `der-tag/`, `der-write/`
 * and `pem/`, as the crate's own runner answers them: a tag made of its byte is the tag the reader
 * finds there, an element written is read back as it was written, and a block armoured is read
 * back to the DER it was made of.
 */
final class DerAnswers
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['der/', 'der-tag/', 'der-write/', 'pem/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'der/') => self::read($input),
            str_starts_with($case, 'der-tag/') => self::tagged($input),
            str_starts_with($case, 'der-write/') => bin2hex(self::written($input)),
            str_starts_with($case, 'pem/armour/') => self::armoured($input),
            str_starts_with($case, 'pem/unarmour/') => self::unarmoured($input),
            str_starts_with($case, 'pem/private/') => self::armouredPrivate($input),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /**
     * The elements of `der/` the reader hands out, and what it left.
     *
     * @return array{
     *     elements: list<array{class: string, constructed: bool, number: int, content: string}>,
     *     rest: string,
     * }
     */
    private static function read(Input $input): array
    {
        $reader = new DerReader(Decoded::hex($input->text('hex')));
        $elements = [];
        while (($element = $reader->any()) !== null) {
            $elements[] = [...self::tag($element->tag), 'content' => bin2hex($element->content())];
        }

        return ['elements' => $elements, 'rest' => bin2hex($reader->rest())];
    }

    /**
     * The tag of `der-tag/`'s byte, which the reader reads alike with an empty content after it.
     *
     * @return array{class: string, constructed: bool, number: int}|null
     */
    private static function tagged(Input $input): ?array
    {
        $byte = $input->number('byte');
        $made = Tag::fromByte($byte);
        $peeked = new DerReader(\chr($byte) . "\0")->peek();
        $same = $made === null || $peeked === null ? $made === $peeked : $made->equals($peeked);
        if (!$same) {
            throw new RuntimeException("the tag of {$byte} is not the one the reader reads");
        }

        return $made === null ? null : self::tag($made);
    }

    /** The element of `der-write/`, which the reader reads back as it was written. */
    private static function written(Input $input): string
    {
        if ($input->has('integer')) {
            $written = Der::integer(Decoded::hex($input->text('integer')));
            $reader = new DerReader($written);

            return $reader->unsigned() !== null && $reader->isEmpty()
                ? $written
                : throw new RuntimeException('the integer is not read back');
        }
        $given = $input->object('tag');
        $tag = new Tag(
            TagClass::from($given->text('class')),
            $given->any('constructed') === true,
            $given->number('number'),
        );
        $parts = array_map(Decoded::hex(...), $input->texts('parts'));
        $written = Der::write($tag, ...$parts);
        $reader = new DerReader($written);
        $read = $reader->any();

        $back = $read !== null && $read->tag->equals($tag) && $read->content() === implode('', $parts);

        return $back && $reader->isEmpty()
            ? $written
            : throw new RuntimeException('the element is not read back as it was written');
    }

    /** The block of `pem/armour/`, which is read back to the DER it was made of. */
    private static function armoured(Input $input): string
    {
        $der = Decoded::base64($input->text('der'));
        $block = Pem::armour($input->text('label'), $der);

        return Pem::unarmour($block)->der === $der
            ? $block
            : throw new RuntimeException('the block is not read back to its DER');
    }

    /**
     * The label of `pem/unarmour/`'s block and the DER it holds, in base64.
     *
     * @return array{label: string, der: string}
     */
    private static function unarmoured(Input $input): array
    {
        $read = Pem::unarmour($input->text('text'));

        return ['label' => $read->label, 'der' => base64_encode($read->der)];
    }

    /**
     * The label and the lines of `pem/private/`'s block between its `BEGIN` and its `END`, and how
     * the secret it is in is shown.
     *
     * @return array{label: string, lines: list<string>, shown: string}
     */
    private static function armouredPrivate(Input $input): array
    {
        $der = Decoded::base64($input->text('der'));
        $block = Pem::armourPrivate(new Secret($der, $input->maybe('name')));
        $written = $block->expose();
        $lines = explode("\n", $written);
        $last = array_pop($lines);
        $end = array_pop($lines);
        $begin = array_shift($lines);
        $label = preg_match('/^-----BEGIN (.+)-----$/', (string) $begin, $found) === 1
            ? $found[1]
            : throw new RuntimeException('the block does not begin');
        if ($last !== '' || $end !== "-----END {$label}-----" || implode('', $lines) !== base64_encode($der)) {
            throw new RuntimeException('the block is not the armour of its DER');
        }

        return ['label' => $label, 'lines' => $lines, 'shown' => $block->redacted()];
    }

    /**
     * A tag as a vector writes it: its class by name, its form and its number.
     *
     * @return array{class: string, constructed: bool, number: int}
     */
    private static function tag(Tag $tag): array
    {
        return ['class' => $tag->class->value, 'constructed' => $tag->constructed, 'number' => $tag->number];
    }
}
