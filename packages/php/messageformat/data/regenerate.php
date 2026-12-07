<?php

declare(strict_types=1);

// Writes nfc.txt from the Unicode data of ext-intl's ICU, whose version is on its first line.
//
//   php data/regenerate.php > data/nfc.txt
//
// It needs ext-intl, which only this script does: the package reads the file it writes.

if (!class_exists(Normalizer::class)) {
    fwrite(STDERR, "regenerate.php needs ext-intl\n");
    exit(1);
}

echo 'unicode;' . IntlChar::UNICODE_VERSION . "\n";

$classes = [];
for ($point = 0; $point <= 0x10FFFF; ++$point) {
    if ($point >= 0xD800 && $point <= 0xDFFF) {
        continue;
    }
    $character = IntlChar::chr($point);
    $class = IntlChar::getCombiningClass($point);
    if ($class !== 0) {
        $classes[$point] = $class;
    }
    // Hangul syllables are put together and taken apart by arithmetic.
    if ($point >= 0xAC00 && $point <= 0xD7A3) {
        continue;
    }
    $raw = Normalizer::getRawDecomposition($character, Normalizer::FORM_C);
    if ($raw === null || $raw === false) {
        continue;
    }
    $parts = array_map(
        static fn(string $part): string => sprintf('%X', IntlChar::ord($part)),
        preg_split('//u', $raw, -1, PREG_SPLIT_NO_EMPTY) ?: [],
    );
    // A character that its own decomposition does not compose back to is excluded from
    // composition: a singleton, one that starts with a non-starter, or one Unicode excludes.
    $kept = Normalizer::normalize($character, Normalizer::FORM_C) === $character;
    printf("%s;%X;%s\n", $kept ? 'd' : 'x', $point, implode(' ', $parts));
}

// The combining classes, as runs of code points that follow each other and share one.
$runs = [];
foreach ($classes as $point => $class) {
    $last = array_key_last($runs);
    if ($last !== null && $runs[$last][1] === $point - 1 && $runs[$last][2] === $class) {
        $runs[$last][1] = $point;
    } else {
        $runs[] = [$point, $point, $class];
    }
}
foreach ($runs as [$first, $end, $class]) {
    printf("c;%X;%X;%d\n", $first, $end, $class);
}
