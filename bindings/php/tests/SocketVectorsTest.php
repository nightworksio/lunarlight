<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Socket\Arrived;
use Lunarlight\Socket\Close;
use Lunarlight\Socket\Dial;
use Lunarlight\Socket\Frame;
use Lunarlight\Socket\FrameError;
use Lunarlight\Socket\Frames;
use Lunarlight\Socket\Handshake;
use Lunarlight\Socket\NotADial;
use Lunarlight\Socket\NotASocket;
use Lunarlight\Socket\Opcode;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/socket/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is told by its directory; the shapes are written at the head
 * of `crates/lunarlight-socket/tests/vectors.rs`.
 *
 * Each case of frames is fed whole, a byte at a time, and cut in two at each of its first
 * {@see self::CUT} bytes, and every way gives the one answer. Each frame of a text, a binary
 * message or a ping written is read back as the other side reads it.
 */
final class SocketVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'socket';

    /** The places a case of frames is cut in two at: each of its first bytes, as many as this. */
    private const int CUT = 256;

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();
        $kind = strtok($case, '/');

        return match ($kind) {
            'frames' => ['ok' => self::read($input, $case)],
            'write' => self::written($input, $case),
            'close' => ['ok' => self::closed($input)],
            'place' => self::placed($input),
            'at-web' => self::atWeb($input),
            'dial' => self::dialed($input),
            'handshake' => ['ok' => self::handshake($input)],
            'unchosen' => ['ok' => self::unchosen($input)],
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /**
     * What the frames read as, the same fed every way.
     *
     * @return array<string, mixed>
     */
    private static function read(Input $input, string $case): array
    {
        $side = $input->text('side');
        $bytes = self::bytes($input->text('hex'));
        $most = $input->has('most') ? $input->number('most') : null;
        $whole = self::fed($side, $most, [$bytes]);
        $splits = [str_split($bytes, 1)];
        for ($place = 0; $place <= min(\strlen($bytes), self::CUT); $place++) {
            $splits[] = [substr($bytes, 0, $place), substr($bytes, $place)];
        }
        foreach ($splits as $split) {
            if (self::fed($side, $most, $split) !== $whole) {
                throw new RuntimeException("{$case}: fed as " . \count($split) . ' chunks, it answers otherwise');
            }
        }

        return $whole;
    }

    /**
     * What `chunks` read as, fed one after another to the reader of `side`'s frames.
     *
     * @param list<string> $chunks
     * @return array<string, mixed>
     */
    private static function fed(string $side, ?int $most, array $chunks): array
    {
        $frames = match ($side) {
            'server' => new Frames($most),
            'client' => Frames::fromClient($most),
            default => throw new RuntimeException("no side {$side}"),
        };
        $arrived = [];
        $fault = null;
        try {
            foreach ($chunks as $chunk) {
                $arrived = [...$arrived, ...$frames->feed($chunk)];
            }
        } catch (FrameError $refused) {
            $arrived = [...$arrived, ...$frames->beforeFault()];
            $fault = ['kind' => $refused->kind(), 'code' => $refused->closeCode, 'why' => $refused->why];
        }

        return ['arrived' => array_map(self::arrival(...), $arrived), 'fault' => $fault];
    }

    /**
     * What arrived, in the vectors' shape.
     *
     * @return array<string, mixed>
     */
    private static function arrival(Arrived $arrived): array
    {
        return match ($arrived->kind) {
            Opcode::Text => ['text' => $arrived->data()],
            Opcode::Binary => ['binary' => bin2hex($arrived->data())],
            Opcode::Ping => ['ping' => bin2hex($arrived->data())],
            Opcode::Pong => ['pong' => null],
            Opcode::Close => ['close' => $arrived->code],
        };
    }

    /**
     * The frame written, and read back as what it carried.
     *
     * @return array<string, mixed>
     */
    private static function written(Input $input, string $case): array
    {
        $opcode = Opcode::from($input->text('opcode'));
        $payload = self::bytes($input->text('payload'));
        $key = $input->maybe('key');
        $frame = $key === null
            ? Frame::unmasked($opcode, $payload)
            : Frame::masked($opcode, $payload, self::bytes($key));
        if ($frame === null) {
            return ['error' => 'control_too_long'];
        }
        $meant = match ($opcode) {
            Opcode::Text => ['text' => $payload],
            Opcode::Binary => ['binary' => bin2hex($payload)],
            Opcode::Ping => ['ping' => bin2hex($payload)],
            default => null,
        };
        $back = self::fed($key === null ? 'server' : 'client', null, [$frame]);
        if ($meant !== null && $back !== ['arrived' => [$meant], 'fault' => null]) {
            throw new RuntimeException("{$case}: the frame is not read back as what it carried");
        }

        return ['ok' => bin2hex($frame)];
    }

    /** @return array<string, mixed> */
    private static function closed(Input $input): array
    {
        $code = $input->number('code');

        return ['sendable' => Close::sendable($code), 'payload' => bin2hex(Close::payload($code))];
    }

    /** @return array<string, mixed> */
    private static function placed(Input $input): array
    {
        $handshake = new Handshake($input->text('url'));
        try {
            $place = $handshake->place();
            $web = $handshake->web();
        } catch (NotASocket $refused) {
            return ['error' => $refused->kind()];
        }

        return ['ok' => [
            'secured' => $place->secured,
            'host' => $place->host,
            'port' => $place->port,
            'authority' => $place->authority,
            'target' => $place->target(),
            'web' => $web->expose(),
        ]];
    }

    /** @return array<string, mixed> */
    private static function atWeb(Input $input): array
    {
        $handshake = new Handshake($input->text('url'));
        try {
            return ['ok' => $handshake->atWeb($input->text('web'))->url()->expose()];
        } catch (NotASocket $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** @return array<string, mixed> */
    private static function dialed(Input $input): array
    {
        $host = $input->text('host');
        $port = $input->number('port');
        try {
            $dial = $input->any('tls') === true ? Dial::tls($host, $port) : Dial::plain($host, $port);
        } catch (NotADial $refused) {
            return ['error' => $refused->kind()];
        }

        $answer = [
            'host' => $dial->host,
            'port' => $dial->port,
            'address' => $dial->address?->__toString(),
            'secured' => $dial->opensSecured,
            'place' => $dial->place(),
        ];
        if ($input->has('cleartext') && $input->any('cleartext') === true) {
            $dial = $dial->cleartextAllowed();
        }
        if (!$input->has('writes')) {
            return ['ok' => $answer];
        }
        foreach ($input->objects('writes') as $written) {
            $hosts = Bound::of($written->texts('hosts'));
            $bound = $written->any('plain') === true ? $hosts->overPlain() : $hosts;
            $dial = $dial->writing((new Secret('tok-4f9a', $written->text('name')))->boundTo($bound));
        }
        $refused = $dial->misdirects();
        $answer['misdirects'] = $refused === null ? null : [
            'kind' => $refused->kind(),
            'secret' => $refused->secret,
            'host' => $refused->host,
        ];

        return ['ok' => $answer];
    }

    /** @return array<string, mixed> */
    private static function handshake(Input $input): array
    {
        $handshake = new Handshake(self::held($input, 'url', 'url_secret', 'url_bound'));
        foreach ($input->objects('headers') as $header) {
            $held = self::held($header, 'value', 'secret', 'bound');
            $handshake = $handshake->header($header->text('name'), $held);
        }
        foreach ($input->texts('protocols') as $protocol) {
            $handshake = $handshake->protocol($protocol);
        }
        if ($input->any('cleartext') === true) {
            $handshake = $handshake->cleartextAllowed();
        }

        return [
            'secured' => $handshake->secured(),
            'holds_secret' => $handshake->holdsSecret(),
            'exposes_secret' => $handshake->exposesSecret(),
            'unsendable' => $handshake->unsendable(),
        ];
    }

    /**
     * The text `$input` names `$value`, a secret where `$secret` says so, bound to the hosts
     * `$bound` names where it names any or none.
     */
    private static function held(Input $input, string $value, string $secret, string $bound): SecretText
    {
        $text = $input->text($value);
        if ($input->any($secret) !== true) {
            return SecretText::of($text);
        }
        $made = new Secret($text);

        return SecretText::of($input->has($bound) ? $made->onlyTo($input->texts($bound)) : $made);
    }

    private static function unchosen(Input $input): ?string
    {
        $handshake = new Handshake('wss://example.com/');
        foreach ($input->texts('offered') as $protocol) {
            $handshake = $handshake->protocol($protocol);
        }

        return $handshake->unchosen($input->texts('chosen'));
    }

    /** The bytes `hex` writes. */
    private static function bytes(string $hex): string
    {
        $bytes = hex2bin($hex);

        return $bytes === false ? throw new RuntimeException("{$hex} is no hex") : $bytes;
    }
}
