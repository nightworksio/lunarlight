<?php

declare(strict_types=1);

// The other end of a test's WebSocket: a server of RFC 6455 written here in plain PHP, apart from
// the crate's frames, so the extension's socket is held to another reading of the protocol. It
// listens on a port of loopback the system picks, writes the port on its first line, takes one
// connection, answers its handshake, and then does as its one argument says:
//
// - `echo`: sends each message back as it came, answers a ping with a pong, and a close with the
//   close; told `ping-me` it pings, and says `ponged <payload>` once the pong comes back; told
//   `close-me` it closes with 4000, told `huge` it sends a binary message of 70,000 bytes, and told
//   `later` it sends `later` back after 300 milliseconds;
// - `silent`: reads nothing more, and sends nothing, until it is stopped.
//
// It is started and stopped by {@see \Lunarlight\Tests\Support\WebSocketServer}.

$mode = $argv[1] ?? 'echo';
$server = stream_socket_server('tcp://127.0.0.1:0', $code, $why);
if ($server === false) {
    fwrite(STDERR, "no server: {$why}\n");
    exit(1);
}
$name = (string) stream_socket_get_name($server, false);
echo substr($name, (int) strrpos($name, ':') + 1), "\n";
flush();
$connection = stream_socket_accept($server, 30);
if ($connection === false) {
    exit(1);
}

$head = '';
while (!str_contains($head, "\r\n\r\n")) {
    $read = fread($connection, 1);
    if ($read === false || $read === '') {
        exit(1);
    }
    $head .= $read;
}
preg_match('/^Sec-WebSocket-Key:\s*(\S+)/mi', $head, $key);
$accept = base64_encode(sha1(($key[1] ?? '') . '258EAFA5-E914-47DA-95CA-C5AB0DC85B11', true));
fwrite($connection, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
    . "Sec-WebSocket-Accept: {$accept}\r\n\r\n");

if ($mode === 'silent') {
    sleep(60);
    exit(0);
}

/** Exactly `count` bytes of the connection, or the end of the script where it ends first. */
$exactly = static function (int $count) use ($connection): string {
    $bytes = '';
    while (\strlen($bytes) < $count) {
        $read = fread($connection, max(1, $count - \strlen($bytes)));
        if ($read === false || $read === '') {
            exit(0);
        }
        $bytes .= $read;
    }

    return $bytes;
};

/**
 * The next frame a client sent, its opcode and its payload unmasked.
 *
 * @return array{int, string}
 */
$frame = static function () use ($exactly): array {
    $head = $exactly(2);
    $first = \ord($head[0]);
    $length = \ord($head[1]) & 0x7f;
    if ($length >= 126) {
        $extended = $exactly($length === 126 ? 2 : 8);
        $length = 0;
        foreach (str_split($extended) as $byte) {
            $length = ($length << 8) | \ord($byte);
        }
    }
    $mask = $exactly(4);
    $payload = $length === 0 ? '' : $exactly($length);

    return [$first & 0x0f, $payload ^ str_repeat($mask, intdiv($length, 4) + 1)];
};

/** `payload` as one whole frame a server sends. */
$written = static function (int $opcode, string $payload): string {
    $length = \strlen($payload);
    $head = match (true) {
        $length < 126 => pack('CC', 0x80 | $opcode, $length),
        $length < 65536 => pack('CCn', 0x80 | $opcode, 126, $length),
        default => pack('CCJ', 0x80 | $opcode, 127, $length),
    };

    return $head . $payload;
};

/** Sends `later` back once 300 milliseconds have passed. */
$later = static function () use ($connection, $written): void {
    usleep(300_000);
    fwrite($connection, $written(0x1, 'later'));
};

while (true) {
    [$opcode, $payload] = $frame();
    match (true) {
        $opcode === 0x1 && $payload === 'ping-me' => fwrite($connection, $written(0x9, 'p')),
        $opcode === 0x1 && $payload === 'close-me' => fwrite($connection, $written(0x8, pack('n', 4000))),
        $opcode === 0x1 && $payload === 'huge' => fwrite($connection, $written(0x2, str_repeat('h', 70_000))),
        $opcode === 0x1 && $payload === 'later' => $later(),
        $opcode === 0x1, $opcode === 0x2 => fwrite($connection, $written($opcode, $payload)),
        $opcode === 0x9 => fwrite($connection, $written(0xa, $payload)),
        $opcode === 0xa => fwrite($connection, $written(0x1, "ponged {$payload}")),
        default => null,
    };
    if ($opcode === 0x8) {
        fwrite($connection, $written(0x8, $payload));
        fclose($connection);
        exit(0);
    }
}
