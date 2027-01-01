<?php

declare(strict_types=1);

// What a `Worker` answers each request with: a value sealed and opened again, and the process that
// did it. A request for `/fatal` seals with a randomizer whose engine meets a fatal error.

use Lunarlight\Crypto\SealingKey;
use Random\Engine;
use Random\Randomizer;

$key = new SealingKey(str_repeat('k', 32));
if (($_SERVER['REQUEST_URI'] ?? '') === '/fatal') {
    $key->seal('bound', 'v', new Randomizer(new class () implements Engine {
        public function generate(): string
        {
            eval('interface Unmade { private function unmade(); }');

            return '12345678';
        }
    }));
}
echo $key->open('bound', $key->seal('bound', 'v'))->expose(), ' ', getmypid();
