<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use PHPUnit\Framework\Assert;

/**
 * One process that answers every request, `worker-server.php` run by PHP's own web server on a port
 * of loopback, as a worker of FPM's lives on from one request to the next. It is stopped when the
 * test lets it go.
 */
final class Worker
{
    /** @param resource $process */
    private function __construct(private readonly mixed $process, private readonly string $url)
    {
    }

    public static function started(): self
    {
        $process = proc_open(
            [PHP_BINARY, ...Alone::settings(), '-S', '127.0.0.1:0', __DIR__ . '/worker-server.php'],
            [1 => ['file', '/dev/null', 'w'], 2 => ['pipe', 'w']],
            $pipes,
        );
        Assert::assertIsResource($process);
        $line = fgets($pipes[2]);
        if ($line === false || preg_match('/\((http:\/\/[\d.:]+)\) started/', $line, $started) !== 1) {
            proc_terminate($process);
            Assert::fail('the server said no address');
        }

        return new self($process, $started[1]);
    }

    /** What the worker answers a request for `$path`. */
    public function asked(string $path): string
    {
        $context = stream_context_create(['http' => ['ignore_errors' => true, 'timeout' => 30]]);
        $answer = file_get_contents("{$this->url}{$path}", false, $context);
        Assert::assertIsString($answer, 'the worker answered nothing');

        return $answer;
    }

    public function __destruct()
    {
        proc_terminate($this->process);
        proc_close($this->process);
    }
}
