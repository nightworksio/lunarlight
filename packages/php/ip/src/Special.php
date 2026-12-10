<?php

declare(strict_types=1);

namespace Lunarlight\Ip;

use RuntimeException;

/**
 * A block of IANA's registries of special-purpose addresses, and what the registry says of the
 * addresses in it, read from `data/special.txt`, the crate's file.
 *
 * A flag is null where the registry says `N/A`, or nothing, as it does for a block it deprecated.
 */
final readonly class Special
{
    private function __construct(
        /** The block. */
        public Range $range,
        /** Its name in the registry, as IANA writes it. */
        public string $name,
        /** Whether an address of the block may be the source of a packet. */
        public ?bool $source,
        /** Whether an address of the block may be the destination of a packet. */
        public ?bool $destination,
        /** Whether a router may forward a packet with an address of the block. */
        public ?bool $forwardable,
        /** Whether a packet with an address of the block may be forwarded across the internet. */
        public ?bool $globallyReachable,
        /** Whether the block is set aside by a protocol itself. */
        public ?bool $reservedByProtocol,
    ) {}

    /**
     * Every block that holds `address`, the widest first, of its own family alone: an IPv4-mapped
     * address is in the IPv4-mapped block.
     *
     * @return list<self>
     */
    public static function holding(Address $address): array
    {
        return array_values(array_filter(
            self::blocks(),
            static fn(self $block): bool => $block->range->first()->version() === $address->version()
                && $block->range->contains($address),
        ));
    }

    /**
     * The blocks of the registries in `data/{file}`, whose lines the data README describes.
     *
     * A file that cannot be read is an error, never an empty registry: read as empty, no address
     * would be special. A name with a `/` in it is refused, so that nothing outside `data/` is read.
     *
     * @internal
     *
     * @return list<self>
     */
    public static function blocks(string $file = 'special.txt'): array
    {
        /** @var array<string, list<self>> $read */
        static $read = [];
        if (str_contains($file, '/')) {
            throw new RuntimeException("{$file} names no file of data/");
        }
        if (!isset($read[$file])) {
            $text = @file_get_contents(\dirname(__DIR__) . "/data/{$file}");
            if (!\is_string($text)) {
                throw new RuntimeException("data/{$file} cannot be read");
            }
            $blocks = [];
            // The lines that name the registries, and the empty one after the last break, are
            // not of three parts.
            foreach (explode("\n", $text) as $line) {
                $parts = explode(' ', $line, 3);
                if (\count($parts) !== 3) {
                    continue;
                }
                [$range, $flags, $name] = $parts;
                $flag = static fn(int $at): ?bool => ['t' => true, 'f' => false][$flags[$at]] ?? null;
                $blocks[] = new self(Range::read($range), $name, $flag(0), $flag(1), $flag(2), $flag(3), $flag(4));
            }
            $read[$file] = $blocks;
        }

        return $read[$file];
    }
}
