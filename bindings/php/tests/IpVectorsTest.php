<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Ip\Address;
use Lunarlight\Ip\IpError;
use Lunarlight\Ip\Range;
use Lunarlight\Ip\Special;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/ip/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its first directory, and below `range/` by its second; the
 * shapes are written at the head of `crates/lunarlight-ip/tests/vectors.rs`.
 */
final class IpVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'ip';

    protected function answer(Input $input): array
    {
        $path = (string) $this->dataName();
        $kind = strstr($path, '/', true);

        try {
            return ['ok' => match ($kind) {
                'address' => self::address(Address::read($input->text('text'))),
                'carried' => self::carried(Address::read($input->text('address'))),
                'range' => self::range($path, $input),
                'key' => (string) Range::key(Address::read($input->text('address'))),
                'special' => array_map(self::block(...), Address::read($input->text('address'))->special()),
                'public' => Address::read($input->text('address'))->public(),
                'not-public' => array_map(strval(...), Range::notPublic()),
                default => throw new RuntimeException("no kind of case {$kind}"),
            }];
        } catch (IpError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** @return array<string, mixed> */
    private static function address(Address $address): array
    {
        return ['address' => (string) $address, 'version' => $address->version()];
    }

    /** @return ?array<string, mixed> */
    private static function carried(Address $address): ?array
    {
        $carried = $address->carried();

        return $carried === null ? null : [
            'form' => $carried->form->value,
            'ipv4' => (string) $carried->ipv4,
            'server' => $carried->server === null ? null : (string) $carried->server,
        ];
    }

    /** What a case below `range/` asks: a range read, one around an address, or whether one holds an address. */
    private static function range(string $path, Input $input): mixed
    {
        return match (true) {
            str_starts_with($path, 'range/around/') => (string) Range::around(
                Address::read($input->text('address')),
                $input->number('prefix'),
            ),
            str_starts_with($path, 'range/contains/') => Range::read($input->text('range'))
                ->contains(Address::read($input->text('address'))),
            str_starts_with($path, 'range/read/') => self::read(Range::read($input->text('text'))),
            default => throw new RuntimeException("no kind of case {$path}"),
        };
    }

    /** @return array<string, mixed> */
    private static function read(Range $range): array
    {
        return [
            'range' => (string) $range,
            'first' => (string) $range->first(),
            'last' => (string) $range->last(),
            'prefix' => $range->prefix(),
        ];
    }

    /** @return array<string, mixed> */
    private static function block(Special $block): array
    {
        return [
            'range' => (string) $block->range,
            'name' => $block->name,
            'source' => $block->source,
            'destination' => $block->destination,
            'forwardable' => $block->forwardable,
            'globally_reachable' => $block->globallyReachable,
            'reserved_by_protocol' => $block->reservedByProtocol,
        ];
    }
}
