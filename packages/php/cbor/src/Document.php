<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Cbor\Internal\Node;
use Lunarlight\Cbor\Internal\Open;
use SensitiveParameter;

/**
 * One CBOR item, read in CTAP2's canonical form within {@see Limits}, in one walk over its bytes
 * with a stack of its own, as the Rust crate reads it.
 */
final readonly class Document
{
    /** @param list<Node> $nodes */
    private function __construct(
        #[SensitiveParameter]
        private string $bytes,
        #[SensitiveParameter]
        private array $nodes,
        private int $length,
    ) {}

    /**
     * The one item `bytes` hold, with nothing after it.
     *
     * @throws CborError why the bytes are not one item in canonical form within `limits`
     */
    public static function read(#[SensitiveParameter] string $bytes, ?Limits $limits = null): self
    {
        $document = self::readPrefix($bytes, $limits);
        if ($document->length !== \strlen($bytes)) {
            throw new CborError(Reason::Trailing, $document->length);
        }

        return $document;
    }

    /**
     * The item `bytes` begin with, whatever follows it, which {@see Document::length()} says where
     * it begins. `limits` bounds all of `bytes`, what follows the item among them.
     *
     * @throws CborError why the bytes do not begin with an item in canonical form within `limits`
     */
    public static function readPrefix(#[SensitiveParameter] string $bytes, ?Limits $limits = null): self
    {
        $limits ??= new Limits();
        $total = \strlen($bytes);
        if ($total > $limits->mostBytes()) {
            throw new CborError(Reason::TooLong);
        }
        /** @var list<Node> $nodes */
        $nodes = [];
        /** @var list<Open> $open */
        $open = [];
        $at = 0;
        while (true) {
            [$major, $info, $argument, $end] = self::head($bytes, $at);
            self::check($major, $info, $argument, $at);
            if (\count($nodes) >= $limits->mostItems()) {
                throw new CborError(Reason::Items, $at);
            }
            [$shape, $value, $count, $end] = self::shape(
                $bytes,
                $major,
                $info,
                $argument,
                $end,
                $at,
                \count($open),
                $limits,
            );
            $index = \count($nodes);
            $nodes[] = new Node($shape, $value, $count, $at, $end, $index + 1);
            $start = $at;
            $at = $end;
            if ($count > 0) {
                $open[] = new Open($index, $count, $shape === Shape::Map);
                continue;
            }
            // The item from `start` to `at` is whole: so is each map and array it was the last item of.
            while (true) {
                $last = array_key_last($open);
                if ($last === null) {
                    return new self($bytes, $nodes, $at);
                }
                $container = $open[$last];
                if ($container->map) {
                    if ($container->keyNext) {
                        $key = substr($bytes, $start, $at - $start);
                        self::keyed($container->lastKey, $key, $start);
                        $container->lastKey = $key;
                    }
                    $container->keyNext = !$container->keyNext;
                }
                $container->left--;
                if ($container->left > 0) {
                    break;
                }
                array_pop($open);
                $finished = $nodes[$container->node];
                $finished->end = $at;
                $finished->next = \count($nodes);
                $start = $finished->start;
            }
        }
    }

    /** The outermost item. */
    public function root(): Item
    {
        return new Item($this->bytes, $this->nodes, 0);
    }

    /** How many bytes the item is written in, from the first. */
    public function length(): int
    {
        return $this->length;
    }

    /**
     * The head that begins at the byte `at`: its major type, its additional information, the
     * number it carries (one past PHP_INT_MAX read below zero, as its eight bytes are), and the
     * byte after it.
     *
     * @return array{int, int, int, int}
     *
     * @throws CborError where the bytes end inside it, or its additional information is 28 to 31
     */
    private static function head(#[SensitiveParameter] string $bytes, int $at): array
    {
        if ($at >= \strlen($bytes)) {
            throw new CborError(Reason::Truncated, $at);
        }
        $first = \ord($bytes[$at]);
        $info = $first & 0x1f;
        [$size, $format] = match (true) {
            $info < 24 => [0, ''],
            $info === 24 => [1, 'C'],
            $info === 25 => [2, 'n'],
            $info === 26 => [4, 'N'],
            $info === 27 => [8, 'J'],
            $info < 31 => throw new CborError(Reason::Reserved, $at),
            default => throw new CborError(Reason::Indefinite, $at),
        };
        $end = $at + 1 + $size;
        if ($end > \strlen($bytes)) {
            throw new CborError(Reason::Truncated, $at);
        }
        if ($size === 0) {
            return [$first >> 5, $info, $info, $end];
        }
        /** @var array{1: int} $number */
        $number = unpack($format, $bytes, $at + 1);

        return [$first >> 5, $info, $number[1], $end];
    }

    /**
     * Whether the head at the byte `at` is one this reader reads.
     *
     * @throws CborError a float or a simple value but false, true and null of major type 7; and of
     *                   the others, a number in more bytes than it needs, then a tag
     */
    private static function check(int $major, int $info, int $argument, int $at): void
    {
        if ($major === 7) {
            match (true) {
                $info >= 20 && $info <= 22 => null,
                $info >= 25 => throw new CborError(Reason::Float, $at),
                default => throw new CborError(Reason::Simple, $at),
            };

            return;
        }
        // Each width of number holds the ones the narrower cannot; eight bytes past PHP_INT_MAX
        // read below zero, and are past any narrower.
        $minimal = match ($info) {
            24 => $argument >= 24,
            25 => $argument > 0xff,
            26 => $argument > 0xffff,
            27 => $argument < 0 || $argument > 0xffff_ffff,
            default => true,
        };
        if (!$minimal) {
            throw new CborError(Reason::NotMinimal, $at);
        }
        if ($major === 6) {
            throw new CborError(Reason::Tag, $at);
        }
    }

    /**
     * What the item whose head ends at `end` holds, and the byte after it, or after its head for a
     * map or an array, inside `depth` maps and arrays.
     *
     * @return array{Shape, Integer|string|bool|null, int, int}
     *
     * @throws CborError
     */
    private static function shape(
        #[SensitiveParameter]
        string $bytes,
        int $major,
        int $info,
        int $argument,
        int $end,
        int $at,
        int $depth,
        Limits $limits,
    ): array {
        // Every item takes a byte at least, so no item holds more than the bytes after its head;
        // a length past PHP_INT_MAX reads below zero, and is past them too.
        $left = \strlen($bytes) - $end;
        switch ($major) {
            case 0:
            case 1:
                return [Shape::Integer, new Integer($major === 1, pack('J', $argument)), 0, $end];
            case 2:
            case 3:
                if ($argument < 0 || $argument > $left) {
                    throw new CborError(Reason::Truncated, $at);
                }
                $content = substr($bytes, $end, $argument);
                if ($major === 3 && !Utf8::is($content)) {
                    throw new CborError(Reason::Utf8, $at);
                }

                return [$major === 2 ? Shape::Bytes : Shape::Text, $content, 0, $end + $argument];
            case 4:
            case 5:
                if ($depth >= $limits->mostDepth()) {
                    throw new CborError(Reason::Depth, $at);
                }
                if ($argument < 0 || $argument > $left || ($major === 5 && 2 * $argument > $left)) {
                    throw new CborError(Reason::Truncated, $at);
                }

                return $major === 5 ? [Shape::Map, null, 2 * $argument, $end] : [Shape::Array, null, $argument, $end];
            default:
                // `check` lets through only false, true and null of major type 7, and refuses
                // every tag.
                return match ($info) {
                    20 => [Shape::Bool, false, 0, $end],
                    21 => [Shape::Bool, true, 0, $end],
                    default => [Shape::Null, null, 0, $end],
                };
        }
    }

    /**
     * Whether `key`, written at the byte `at`, may follow `last`: only where its bytes come after.
     *
     * @throws CborError where it is the same key again, or comes before
     */
    private static function keyed(
        #[SensitiveParameter]
        ?string $last,
        #[SensitiveParameter]
        string $key,
        int $at,
    ): void {
        if ($last === null) {
            return;
        }
        $order = strcmp($last, $key);
        if ($order === 0) {
            throw new CborError(Reason::DuplicateKey, $at);
        }
        if ($order > 0) {
            throw new CborError(Reason::Unsorted, $at);
        }
    }
}
