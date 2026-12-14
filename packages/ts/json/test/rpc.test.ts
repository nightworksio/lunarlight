import { describe, expect, test } from 'vitest';

import {
    isNotification,
    JsonNumber,
    NewValue,
    parse,
    RPC_FAILURES,
    RPC_INTERNAL_ERROR,
    RPC_INVALID_PARAMS,
    RPC_INVALID_REQUEST,
    RPC_METHOD_NOT_FOUND,
    RPC_PARSE_ERROR,
    type RpcAnswer,
    rpcAnswers,
    rpcBatch,
    rpcCall,
    RpcInvalid,
    rpcReply,
    type RpcRequest,
    rpcRequests,
} from '../src/index.ts';

/** The one envelope `text` holds, read as requests. */
function request(text: string): RpcRequest | RpcInvalid {
    const read = rpcRequests(parse(text));
    if (!('one' in read)) {
        throw new Error('a batch where one request was');
    }
    return read.one;
}

/** The one envelope `text` holds, read as answers. */
function answer(text: string): RpcAnswer | RpcInvalid {
    const read = rpcAnswers(parse(text));
    if (!('one' in read)) {
        throw new Error('a batch where one answer was');
    }
    return read.one;
}

/** The flaw and the byte `read` is refused at. */
function refused(read: unknown): [string, number] {
    if (!(read instanceof RpcInvalid)) {
        throw new Error('it was read');
    }
    return [read.reason, read.at];
}

describe('a call', () => {
    test('of 2.0 writes what it has in the specification’s order', () => {
        expect(
            rpcCall({
                version: '2.0',
                method: 'subtract',
                params: { positional: [NewValue.number('42'), NewValue.number('23')] },
                id: new JsonNumber('1'),
            }),
        ).toBe('{"jsonrpc":"2.0","method":"subtract","params":[42,23],"id":1}');
        expect(
            rpcCall({
                version: '2.0',
                method: 'subtract',
                params: { named: [['minuend', NewValue.number('42')]] },
                id: 'a"b',
            }),
        ).toBe('{"jsonrpc":"2.0","method":"subtract","params":{"minuend":42},"id":"a\\"b"}');
        expect(rpcCall({ version: '2.0', method: 'update' })).toBe(
            '{"jsonrpc":"2.0","method":"update"}',
        );
        expect(rpcCall({ version: '2.0', method: 'update', id: null })).toBe(
            '{"jsonrpc":"2.0","method":"update","id":null}',
        );
    });

    test('of 1.0 always has its params and its id', () => {
        expect(rpcCall({ version: '1.0', method: 'version' })).toBe(
            '{"method":"version","params":[],"id":null}',
        );
        expect(
            rpcCall({
                version: '1.0',
                method: 'echo',
                params: { positional: [NewValue.string('Hello')] },
                id: new JsonNumber('1'),
            }),
        ).toBe('{"method":"echo","params":["Hello"],"id":1}');
    });

    test('is a notification without an id, and in 1.0 with a null one', () => {
        expect(isNotification('2.0', undefined)).toBe(true);
        expect(isNotification('2.0', null)).toBe(false);
        expect(isNotification('1.0', null)).toBe(true);
        expect(isNotification('1.0', undefined)).toBe(true);
        expect(isNotification('1.0', 'x')).toBe(false);
        expect(isNotification('2.0', new JsonNumber('0'))).toBe(false);
    });
});

describe('a reply', () => {
    test('writes a result or an error and the id', () => {
        const one = new JsonNumber('1');
        expect(rpcReply({ version: '2.0', id: one, result: NewValue.number('19') })).toBe(
            '{"jsonrpc":"2.0","result":19,"id":1}',
        );
        expect(rpcReply({ version: '2.0', id: '1', error: RPC_FAILURES.methodNotFound })).toBe(
            '{"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found"},"id":"1"}',
        );
        const busy = {
            code: -32_000,
            message: 'Busy',
            data: NewValue.array([NewValue.bool(true)]),
        };
        expect(rpcReply({ version: '2.0', id: null, error: busy })).toBe(
            '{"jsonrpc":"2.0","error":{"code":-32000,"message":"Busy","data":[true]},"id":null}',
        );
        expect(rpcReply({ version: '1.0', id: one, result: NewValue.string('Hello') })).toBe(
            '{"result":"Hello","error":null,"id":1}',
        );
        expect(rpcReply({ version: '1.0', id: one, error: RPC_FAILURES.internalError })).toBe(
            '{"result":null,"error":{"code":-32603,"message":"Internal error"},"id":1}',
        );
    });

    test('refuses a code that is no whole number within ±(2⁵³ − 1)', () => {
        for (const code of [Number.NaN, 1.5, 1e21, 2 ** 53, -(2 ** 53), Number.POSITIVE_INFINITY]) {
            expect(
                () => rpcReply({ version: '2.0', id: null, error: { code, message: 'm' } }),
                String(code),
            ).toThrow(RangeError);
        }
        for (const code of [2 ** 53 - 1, -(2 ** 53 - 1)]) {
            expect(rpcReply({ version: '2.0', id: null, error: { code, message: 'm' } })).toBe(
                `{"jsonrpc":"2.0","error":{"code":${String(code)},"message":"m"},"id":null}`,
            );
        }
    });

    test('names the specification’s codes and messages', () => {
        expect([
            RPC_PARSE_ERROR,
            RPC_INVALID_REQUEST,
            RPC_METHOD_NOT_FOUND,
            RPC_INVALID_PARAMS,
            RPC_INTERNAL_ERROR,
        ]).toEqual([-32_700, -32_600, -32_601, -32_602, -32_603]);
        expect(Object.values(RPC_FAILURES).map(({ message }) => message)).toEqual([
            'Parse error',
            'Invalid Request',
            'Method not found',
            'Invalid params',
            'Internal error',
        ]);
    });

    test('several are one batch, and none is no batch', () => {
        expect(rpcBatch(['{"a":1}', '{"b":2}'])).toBe('[{"a":1},{"b":2}]');
        expect(rpcBatch([])).toBeUndefined();
    });
});

describe('a request', () => {
    test('of 2.0 is read with its params and its id', () => {
        const read = request(
            '{"jsonrpc": "2.0", "method": "subtract", "params": [42, 23], "id": 1}',
        );
        expect(read).not.toBeInstanceOf(RpcInvalid);
        const one = read as RpcRequest;
        expect(one.version).toBe('2.0');
        expect(one.method).toBe('subtract');
        expect(one.params?.span).toEqual([51, 59]);
        expect(one.id).toEqual(new JsonNumber('1'));
        expect(one.notification).toBe(false);
        const notified = request('{"jsonrpc":"2.0","method":"update","x":true}') as RpcRequest;
        expect(notified.notification).toBe(true);
        expect(notified.id).toBeUndefined();
        expect(notified.params).toBeUndefined();
    });

    test('that is no call says why and where', () => {
        for (const [text, flaw, at] of [
            ['1', 'not_an_object', 0],
            ['{"method":"a","method":"b"}', 'repeated', 14],
            ['{"jsonrpc":"1.0","method":"a"}', 'version', 11],
            ['{"jsonrpc":"2.0","method":1}', 'method', 26],
            ['{"jsonrpc":"2.0"}', 'method', 0],
            ['{"jsonrpc":"2.0","method":"a","params":"b"}', 'params', 39],
            ['{"jsonrpc":"2.0","method":"a","id":true}', 'id', 35],
            ['{"method":"echo","id":1}', 'params', 0],
            ['{"method":"echo","params":{"a":1},"id":1}', 'params', 26],
            ['{"method":"echo","params":[]}', 'id', 0],
        ] as const) {
            expect(refused(request(text)), text).toEqual([flaw, at]);
        }
    });

    test('that is invalid is answered to its id where one was read', () => {
        const invalid = request('{"jsonrpc":"2.0","method":1,"id":7}') as RpcInvalid;
        expect(invalid.id).toEqual(new JsonNumber('7'));
        expect(invalid.reply()).toBe(
            '{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":7}',
        );
        const unread = request('{"jsonrpc":"2.0","method":"a","id":{}}') as RpcInvalid;
        expect(unread.id).toBeUndefined();
        expect(unread.reply()).toBe(
            '{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":null}',
        );
        const old = request('{"method":"echo","params":"x","id":2}') as RpcInvalid;
        expect(old.version).toBe('1.0');
        expect(old.reply()).toBe(
            '{"result":null,"error":{"code":-32600,"message":"Invalid Request"},"id":2}',
        );
    });

    test('in a batch is read on its own, and an empty batch is one invalid envelope', () => {
        const read = rpcRequests(parse('[{"jsonrpc":"2.0","method":"a","id":"1"}, 1]'));
        expect('batch' in read && read.batch.length).toBe(2);
        expect(rpcRequests(parse(' []'))).toEqual({
            one: new RpcInvalid('empty', 1, '2.0', undefined),
        });
        expect(rpcAnswers(parse('[]'))).toEqual({
            one: new RpcInvalid('empty', 0, '2.0', undefined),
        });
    });
});

describe('an answer', () => {
    test('of 2.0 is a result or a fault', () => {
        const result = answer('{"jsonrpc": "2.0", "result": 19, "id": 1}');
        expect(result).toMatchObject({ version: '2.0', result: { span: [29, 31] } });
        const failed = answer(
            '{"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found",' +
                '"data":{"x":1}},"id":"1"}',
        );
        expect(failed).toMatchObject({
            id: '1',
            fault: {
                code: -32_601,
                message: 'Method not found',
                data: { span: [76, 83] },
                node: { span: [25, 84] },
            },
        });
    });

    test('of 2.0 that is no answer says why and where', () => {
        for (const [text, flaw, at] of [
            ['{"jsonrpc":"2.0","result":1}', 'id', 0],
            ['{"jsonrpc":"2.0","result":1,"error":null,"id":1}', 'outcome', 0],
            ['{"jsonrpc":"2.0","id":1}', 'outcome', 0],
            ['{"jsonrpc":"2.0","error":"no","id":1}', 'error', 25],
            ['{"jsonrpc":"2.0","error":{"code":1.5,"message":"no"},"id":1}', 'error', 25],
            [
                '{"jsonrpc":"2.0","error":{"code":9007199254740992,"message":"x"},"id":1}',
                'error',
                25,
            ],
            ['{"jsonrpc":"2.0","error":{"code":1,"code":2,"message":"no"},"id":1}', 'error', 25],
            ['{"jsonrpc":"2.0","result":1,"id":1,"id":2}', 'repeated', 35],
        ] as const) {
            expect(refused(answer(text)), text).toEqual([flaw, at]);
        }
    });

    test('of 1.0 holds the result or the error that is not null', () => {
        expect(answer('{"result": "Hello", "error": null, "id": 1}')).toMatchObject({
            version: '1.0',
            result: { span: [11, 18] },
        });
        expect(answer('{"result": null, "error": "it broke", "id": 1}')).toMatchObject({
            fault: { code: undefined, message: undefined, node: { span: [26, 36] } },
        });
        const shaped = answer(
            '{"version":"1.1","error":{"name":"JSONRPCError","code":1,"message":"no"}}',
        );
        expect(shaped).toMatchObject({ id: undefined, fault: { code: 1, message: 'no' } });
        expect(answer('{"result":null,"error":null,"id":1}')).toMatchObject({
            result: { kind: 'null' },
        });
        expect(refused(answer('{"result":1,"error":2,"id":1}'))).toEqual(['outcome', 0]);
        expect(refused(answer('{"error":null,"id":1}'))).toEqual(['outcome', 0]);
    });

    test('reads a code of -0 as 0', () => {
        const read = answer('{"jsonrpc":"2.0","error":{"code":-0,"message":"z"},"id":1}');
        expect(Object.is((read as { fault: { code: number } }).fault.code, 0)).toBe(true);
    });
});

describe('at its edges', () => {
    test('a reply refuses a code that is no whole number, and says so', () => {
        expect(() =>
            rpcReply({ version: '2.0', id: null, error: { code: 1.5, message: 'm' } }),
        ).toThrow(
            new RangeError("a failure's code is a whole number within ±(2⁵³ − 1), and 1.5 is not"),
        );
    });

    test('a version is the string 2.0 and no number written so', () => {
        expect(refused(request('{"jsonrpc":2.0,"method":"m","id":1}'))).toEqual(['version', 11]);
    });

    test('an answer of 2.0 has a result or an error and never both, null or not', () => {
        expect(
            refused(
                answer('{"jsonrpc":"2.0","result":null,"error":{"code":1,"message":"m"},"id":1}'),
            ),
        ).toEqual(['outcome', 0]);
    });
});
