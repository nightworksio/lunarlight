<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use RuntimeException;

/**
 * The other end of a test's WebSocket, `websocket-server.php` run by a PHP of its own on a port of
 * loopback, which it is stopped on when the test lets it go. Loopback is internal, so a socket opens
 * to it only under a policy that allows internal addresses.
 */
final class WebSocketServer
{
    /** @param resource $process */
    private function __construct(private readonly mixed $process, public readonly int $port)
    {
    }

    /** A server that does as `mode` says: `echo` or `silent`. */
    public static function started(string $mode): self
    {
        $process = proc_open(
            [PHP_BINARY, '-n', __DIR__ . '/websocket-server.php', $mode],
            [1 => ['pipe', 'w'], 2 => ['file', '/dev/null', 'w']],
            $pipes,
        );
        if ($process === false) {
            throw new RuntimeException('the server did not start');
        }
        $line = fgets($pipes[1]);
        if ($line === false || preg_match('/^\d+$/', trim($line)) !== 1) {
            proc_terminate($process);

            throw new RuntimeException('the server wrote no port');
        }

        return new self($process, (int) trim($line));
    }

    /** The URL of its socket, at `path`. */
    public function url(string $path = '/'): string
    {
        return "ws://127.0.0.1:{$this->port}{$path}";
    }

    public function __destruct()
    {
        proc_terminate($this->process);
        proc_close($this->process);
    }
}
