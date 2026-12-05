<?php

declare(strict_types=1);

// Fails unless the suite ran every line, and names each line it did not.

$report = simplexml_load_file($argv[1] ?? '');
$missed = [];
foreach ($report === false ? [] : $report->xpath('//file') ?? [] as $file) {
    foreach ($file->line as $line) {
        if ((string) $line['count'] === '0') {
            $missed[] = "{$file['name']}:{$line['num']}";
        }
    }
}
if ($report === false || $report->xpath('//line') === []) {
    $missed[] = 'the coverage of nothing: is pcov or Xdebug loaded?';
}
if ($missed !== []) {
    fwrite(STDERR, "not run by the suite:\n  " . implode("\n  ", $missed) . "\n");
    exit(1);
}
