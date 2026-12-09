<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Bytes\Lists;
use RuntimeException;
use SensitiveParameter;

/** Where what was asked and what the cassette holds differ. */
final class Strayed extends RuntimeException
{
    /**
     * @param list<string> $unmatched each request the cassette holds no answer to, in a line
     * @param list<array{int, string}> $unused each exchange nothing asked for, by its place in the
     *                                         cassette and in a line
     */
    public function __construct(
        #[SensitiveParameter]
        public readonly array $unmatched,
        #[SensitiveParameter]
        public readonly array $unused,
    ) {
        $lines = [
            ...Lists::map(static fn(
                #[SensitiveParameter]
                string $request,
            ): string => "asked, and not recorded: {$request}", $unmatched),
            ...Lists::map(
                static fn(
                    #[SensitiveParameter]
                    array $unused,
                ): string => "recorded, and not asked: {$unused[1]} (exchange {$unused[0]})",
                $unused,
            ),
        ];
        parent::__construct(implode("\n- ", ['what was asked is not what the cassette holds', ...$lines]));
    }
}
