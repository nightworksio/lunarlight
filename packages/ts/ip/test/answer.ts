// What this package answers for a vector of `vectors/ip/`, whose shapes are written at the head of
// `crates/lunarlight-ip/tests/vectors.rs`. The kind of a case is its directory, which `cases.ts`
// hands over as `kind`.

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { Address, type Carried, Range, type Special } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'address': {
            const read = Address.read(text(fields(rest, ['text'])['text']));
            return { address: read.toString(), version: read.version() };
        }
        case 'carried':
            return carried(Address.read(text(fields(rest, ['address'])['address'])).carried());
        case 'range/read': {
            const range = Range.read(text(fields(rest, ['text'])['text']));
            return {
                range: range.toString(),
                first: range.first().toString(),
                last: range.last().toString(),
                prefix: range.prefix(),
            };
        }
        case 'range/around': {
            const { address, prefix } = fields(rest, ['address', 'prefix']);
            if (typeof prefix !== 'number') {
                throw new TypeError(`${JSON.stringify(prefix)} is no number`);
            }
            return Range.around(Address.read(text(address)), prefix).toString();
        }
        case 'range/contains': {
            const { range, address } = fields(rest, ['range', 'address']);
            return Range.read(text(range)).contains(Address.read(text(address)));
        }
        case 'key':
            return Range.key(Address.read(text(fields(rest, ['address'])['address']))).toString();
        case 'special':
            return Address.read(text(fields(rest, ['address'])['address']))
                .special()
                .map(block);
        case 'public':
            return Address.read(text(fields(rest, ['address'])['address'])).public();
        case 'not-public':
            fields(rest, []);
            return Range.notPublic().map((range) => range.toString());
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The IPv4 address carried, as a vector writes it. */
function carried(found: Carried | undefined): unknown {
    return found === undefined
        ? null
        : {
              form: found.form,
              ipv4: found.ipv4.toString(),
              server: found.server?.toString() ?? null,
          };
}

/** A block of the registries, as a vector writes it. */
function block(found: Special): unknown {
    const flag = (value: boolean | undefined): boolean | null => value ?? null;
    return {
        range: found.range,
        name: found.name,
        source: flag(found.source),
        destination: flag(found.destination),
        forwardable: flag(found.forwardable),
        globally_reachable: flag(found.globallyReachable),
        reserved_by_protocol: flag(found.reservedByProtocol),
    };
}
