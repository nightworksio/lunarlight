<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Redact\Gate;
use SensitiveParameter;

/**
 * The places in a cassette that still hold a credential: the check a cassette passes before
 * anyone is handed it.
 *
 * What looks for a secret is redact's {@see Gate}, which shares no code with what removes one.
 * What is the cassette's own is where it looks, and a credential in the clear, which a header
 * or a body that tells of one carries.
 *
 * @internal
 */
final class Leaks
{
    /**
     * Each place in `cassette` that holds one of the secrets `gate` looks for, or a credential
     * in the clear. It says where, and never what.
     *
     * @return list<string>
     */
    public static function in(Gate $gate, Cassette $cassette): array
    {
        $found = [];
        foreach ($cassette->exchanges as $index => $exchange) {
            $request = $exchange->request;
            if ($gate->finds($request->url())) {
                $found[] = "exchange {$index}, in the URL";
            }
            $messages = ['request' => [$request->headers(), $request->body()]];
            if ($exchange->answer instanceof Answered) {
                $messages['response'] = [$exchange->answer->headers(), $exchange->answer->body()];
            }
            foreach ($messages as $of => [$headers, $body]) {
                foreach ($headers as [$name, $value]) {
                    if ((Credentials::carries($name) && Credentials::masked($name, $value) !== $value)
                        || $gate->finds("{$name}: {$value}")) {
                        $found[] = "exchange {$index}, in a header of the {$of}: {$name}";
                    }
                }
                $bytes = $body->bytes() ?? '';
                if (self::inClear($bytes) || $gate->finds($bytes)) {
                    $found[] = "exchange {$index}, in the body of the {$of}";
                }
            }
        }

        return $found;
    }

    /** Whether `body` is JSON that tells of a header and holds its credential: `{"name": "Cookie", …}`. */
    private static function inClear(#[SensitiveParameter] string $body): bool
    {
        if (!Utf8::is($body)) {
            return false;
        }
        $told = Document::rewritten($body, new Told());

        return $told !== null && $told !== $body;
    }
}
