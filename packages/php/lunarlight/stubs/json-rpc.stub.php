<?php

// The classes ext-lunarlight registers for `json`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Json\`: the envelopes of JSON-RPC, written and read. The stubs of
// `json` are a file for each part of it, `json.stub.php` and `json-<part>.stub.php`. A plain value
// is a `readonly` property, which the extension serves by a getter; what a document says may be a
// credential, and is read through a method. It is never loaded: the extension defines these
// classes. The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Json {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use SensitiveParameter;

    /** The version of JSON-RPC an envelope is written in. */
    enum RpcVersion: string
    {
        /** 1.0: no `jsonrpc` member, an `id` on every call, and a `result` and an `error` on every answer. */
        case One = '1.0';

        /** 2.0: `"jsonrpc": "2.0"` on every envelope. */
        case Two = '2.0';
    }

    /** What makes an envelope no JSON-RPC one. */
    enum RpcFlaw: string
    {
        /** It is not an object. */
        case NotAnObject = 'not_an_object';

        /** It has a key twice. */
        case Repeated = 'repeated';

        /** Its `jsonrpc` is not `"2.0"`. */
        case Version = 'version';

        /** A request's `method` is not a string, or it has none. */
        case Method = 'method';

        /** A request's `params` is not an array or, in 2.0, an object, or a request of 1.0 has none. */
        case Params = 'params';

        /** Its `id` is not a string, a number or `null`, or one it must have is missing. */
        case Id = 'id';

        /** An answer has both a result and an error, or neither. */
        case Outcome = 'outcome';

        /** An answer of 2.0 has an `error` that is not an object with an integer code and a string message. */
        case Error = 'error';

        /** A batch is an empty array. */
        case Empty = 'empty';
    }

    /** A JSON-RPC call to write. */
    final class RpcCall
    {
        /** A call of `method` in `version`, with no parameters and no id. */
        public function __construct(RpcVersion $version, string $method)
        {
        }

        /**
         * The same call, with positional parameters.
         *
         * @param list<NewValue> $params
         */
        public function withPositional(#[SensitiveParameter] array $params): self
        {
        }

        /**
         * The same call, with named parameters, each `[name, value]`.
         *
         * @param list<array{string, NewValue}> $params
         */
        public function withNamed(#[SensitiveParameter] array $params): self
        {
        }

        /** The same call, with the id `id`. */
        public function withId(string|JsonNumber|null $id): self
        {
        }

        /** Whether it is answered with nothing. */
        public function isNotification(): bool
        {
        }

        /** It written as compact JSON. */
        public function compact(): string
        {
        }
    }

    /** An error a server answers with. */
    final class RpcFailure
    {
        /** The code of a text that is no JSON. */
        public const int PARSE_ERROR = -32_700;

        /** The code of a request that is no JSON-RPC request. */
        public const int INVALID_REQUEST = -32_600;

        /** The code of a method the server does not have. */
        public const int METHOD_NOT_FOUND = -32_601;

        /** The code of parameters the method does not take. */
        public const int INVALID_PARAMS = -32_602;

        /** The code of an error within the server. */
        public const int INTERNAL_ERROR = -32_603;

        /** Its code. */
        public readonly int $code;

        /** The error of `code`, saying `message`. */
        public function __construct(int $code, string $message)
        {
        }

        /** The error of a text that is no JSON, as the specification words it. */
        public static function parseError(): self
        {
        }

        /** The error of a request that is no JSON-RPC request, as the specification words it. */
        public static function invalidRequest(): self
        {
        }

        /** The error of a method the server does not have, as the specification words it. */
        public static function methodNotFound(): self
        {
        }

        /** The error of parameters the method does not take, as the specification words it. */
        public static function invalidParams(): self
        {
        }

        /** The error within the server, as the specification words it. */
        public static function internalError(): self
        {
        }

        /** The same error, with `data`. */
        public function withData(#[SensitiveParameter] NewValue $data): self
        {
        }

        /** Its message. */
        public function message(): string
        {
        }
    }

    /** A reply a server writes. */
    final class RpcReply
    {
        private function __construct()
        {
        }

        /** The reply to the call of `id`, with its result. */
        public static function result(
            RpcVersion $version,
            string|JsonNumber|null $id,
            #[SensitiveParameter]
            NewValue $result,
        ): self {
        }

        /** The reply to the call of `id`, with an error. */
        public static function error(RpcVersion $version, string|JsonNumber|null $id, RpcFailure $failure): self
        {
        }

        /** It written as compact JSON. */
        public function compact(): string
        {
        }
    }

    /** A call a server received. */
    final class RpcRequest
    {
        /** The version it is written in. */
        public readonly RpcVersion $version;

        /** The method it calls. */
        public readonly string $method;

        /** Whether it is answered with nothing. */
        public readonly bool $notification;

        private function __construct()
        {
        }

        /** Its parameters, where it has them. */
        public function params(): ?Node
        {
        }

        /** Its id, or `null` where it has none, which {@see RpcRequest::hasId()} tells apart. */
        public function id(): string|JsonNumber|null
        {
        }

        /** Whether it has an id, `null` among them. */
        public function hasId(): bool
        {
        }
    }

    /** The error an answer holds. */
    final class RpcFault
    {
        private function __construct()
        {
        }

        /** Its code, where it is an integer. */
        public function code(): ?int
        {
        }

        /** Its message, where it is a string. */
        public function message(): ?string
        {
        }

        /** Its data, where it has some. */
        public function data(): ?Node
        {
        }

        /** The `error` value itself. */
        public function node(): Node
        {
        }
    }

    /** What a client was answered. */
    final class RpcAnswer
    {
        /** The version it is written in. */
        public readonly RpcVersion $version;

        private function __construct()
        {
        }

        /** Its id, or `null` where it has none, which {@see RpcAnswer::hasId()} tells apart. */
        public function id(): string|JsonNumber|null
        {
        }

        /** Whether it has an id, `null` among them. */
        public function hasId(): bool
        {
        }

        /** Its result, where it is a success. */
        public function result(): ?Node
        {
        }

        /** Its fault, where it is an error. */
        public function fault(): ?RpcFault
        {
        }
    }

    /**
     * An envelope that is no JSON-RPC one. Where the extension carries `problem`, it explains itself as
     * the problem its reader sees.
     */
    final class RpcInvalid implements Explain
    {
        /** What is wrong. */
        public readonly RpcFlaw $reason;

        /** The byte of the text the flaw is at. */
        public readonly int $at;

        /** The version a reply is written in. */
        public readonly RpcVersion $version;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`. */
        public function kind(): string
        {
        }

        /** Its id, or `null` where none was read, which {@see RpcInvalid::hasId()} tells apart. */
        public function id(): string|JsonNumber|null
        {
        }

        /** Whether an id was read, `null` among them. */
        public function hasId(): bool
        {
        }

        /** The reply a server answers it with, as compact JSON. */
        public function reply(): string
        {
        }

        /**
         * This envelope, explained as the problem `code`: what happened, what it means and what to do,
         * with its flaw and where it is as the detail, never what it says.
         */
        public function explain(Code $code): Problem
        {
        }
    }

    /** One envelope, or a batch of them, as they were written. */
    final class RpcBatched
    {
        /** Whether the text is a batch. */
        public readonly bool $isBatch;

        private function __construct()
        {
        }

        /** @return list<RpcRequest|RpcAnswer|RpcInvalid> each envelope, in order */
        public function items(): array
        {
        }
    }

    /** What a server received and what a client was answered, and replies in one batch. */
    final class Rpc
    {
        private function __construct()
        {
        }

        /** The requests `document` holds: one envelope or a batch of them. */
        public static function requests(Document $document): RpcBatched
        {
        }

        /** The answers `document` holds: one envelope or a batch of them. */
        public static function answers(Document $document): RpcBatched
        {
        }

        /**
         * The calls or replies `written` as one batch, or `null` for none.
         *
         * @param list<string> $written
         */
        public static function batch(array $written): ?string
        {
        }
    }
}
