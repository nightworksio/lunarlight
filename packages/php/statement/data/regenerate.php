<?php

// Writes `lower.txt`, what a character is in small letters, from the case mapping of ext-mbstring:
//
//     php data/regenerate.php > data/lower.txt
//
// The package needs mbstring for nothing else, and the file is what it reads instead. Write it
// with an mbstring of the Unicode version the Rust engine has, which the first line names.

declare(strict_types=1);

const UNICODE = '17.0.0';

$single = [];
$lines = ['unicode;' . UNICODE];
for ($point = 0x80; $point <= 0x10FFFF; ++$point) {
    if ($point >= 0xD800 && $point < 0xE000) {
        continue;
    }
    $character = mb_chr($point, 'UTF-8');
    $lower = mb_strtolower($character, 'UTF-8');
    if ($lower === $character) {
        continue;
    }
    $characters = mb_str_split($lower, 1, 'UTF-8');
    if (count($characters) === 1) {
        $single[$point] = mb_ord($lower, 'UTF-8') - $point;
    } else {
        $lines[] = sprintf(
            'm;%x;%s',
            $point,
            implode(' ', array_map(static fn(string $one): string => dechex(mb_ord($one, 'UTF-8')), $characters)),
        );
    }
}

// Characters that are one or two apart and move by the same offset are one run.
$runs = [];
foreach ($single as $point => $offset) {
    $last = array_key_last($runs);
    if ($last !== null) {
        [$first, $end, $step, $moved] = $runs[$last];
        $apart = $point - $end;
        if ($moved === $offset && ($step === 0 ? $apart === 1 || $apart === 2 : $apart === $step)) {
            $runs[$last] = [$first, $point, $apart, $offset];

            continue;
        }
    }
    $runs[] = [$point, $point, 0, $offset];
}
foreach ($runs as [$first, $end, $step, $offset]) {
    $lines[] = sprintf('r;%x;%x;%d;%d', $first, $end, max($step, 1), $offset);
}

echo implode("\n", $lines), "\n";
