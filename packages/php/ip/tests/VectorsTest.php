<?php

declare(strict_types=1);

namespace Lunarlight\Ip\Tests;

use Lunarlight\Ip\Address;
use Lunarlight\Ip\IpError;
use Lunarlight\Ip\Range;
use Lunarlight\Ip\Special;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/ip/`, whose shapes are written at the head of
 * `crates/lunarlight-ip/tests/vectors.rs`. A case's kind is told by its directory.
 *
 * Whether an address is public is passed over: PHP reaches it through the extension alone, and
 * this package, which the extension replaces, does not answer it. Each kind is named, so the list
 * empties as the package goes.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'ip';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = ['public/'];

    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind()) {
                'address' => self::address(Address::read($input->text('text'))),
                'carried' => self::carried(Address::read($input->text('address'))),
                'range' => $this->range($input),
                'key' => (string) Range::key(Address::read($input->text('address'))),
                'special' => array_map(self::block(...), Address::read($input->text('address'))->special()),
                default => throw new RuntimeException("no kind of case {$this->kind()}"),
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
    private function range(Input $input): mixed
    {
        $path = $this->providedData()[0] ?? null;
        self::assertIsString($path);
        if (str_contains($path, '/range/around/')) {
            return (string) Range::around(Address::read($input->text('address')), $input->number('prefix'));
        }
        if (str_contains($path, '/range/contains/')) {
            return Range::read($input->text('range'))->contains(Address::read($input->text('address')));
        }
        self::assertStringContainsString('/range/read/', $path);
        $range = Range::read($input->text('text'));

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
