// The data of an event: a value of JSON, a text or bytes.

import { textOf, thrownAs, utf8, wellFormed } from '@nightworksio/lunarlight-shared';
import { JsonError, type Node, parseUnique } from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { CloudEventError, type Kind } from './error.ts';
import { Limits } from './limits.ts';

/**
 * The limits of a value of JSON its own application wrote: its depth, and no length, since the
 * application holds it already.
 */
const UNBOUNDED = new Limits(Number.MAX_SAFE_INTEGER);

/** What an event's data is. */
export type DataKind = 'json' | 'text' | 'bytes';

/**
 * What an event is about, by its producer's word for it: a value of JSON, a text of another media
 * type such as an XML document, or bytes, which a document in JSON holds as base64.
 *
 * A value of JSON is kept as the text that writes it, every byte as its producer wrote it, so a
 * number no double holds and the order of an object's members come through a hop unchanged. It
 * shows what it is and how long, and never what it says: it may be or hold a credential.
 */
export class Data {
    /** What it is. */
    readonly kind: DataKind;
    readonly #bytes: Uint8Array;

    private constructor(kind: DataKind, bytes: Uint8Array) {
        this.kind = kind;
        this.#bytes = bytes;
    }

    /**
     * The value of JSON `text` writes, without the space around it. An application's own is held to
     * the depth a reader takes and to no length, unless it gives `limits`.
     *
     * @throws {@link CloudEventError} of `data` where it is no JSON or holds half of a character, and
     *     of `repeated`, `too_large` or `too_deep` where it names a member twice or passes `limits`
     */
    static json(text: string, limits: Limits = UNBOUNDED): Data {
        const bytes = whole(text);
        try {
            return Data.of(bytes, parseUnique(text, limits.json()).root());
        } catch (error) {
            const kind = unread(error);
            throw new CloudEventError(kind === 'json' ? 'data' : kind, 'data');
        }
    }

    /**
     * `text`, of a media type that is not JSON's.
     *
     * @throws {@link CloudEventError} of `data` where it holds half of a character, which no bytes
     *     write
     */
    static text(text: string): Data {
        return new Data('text', whole(text));
    }

    /** `bytes`, copied. */
    static bytes(bytes: Uint8Array): Data {
        return new Data('bytes', bytes.slice());
    }

    /** @internal The value of JSON at `node` of the document `bytes` write. */
    static of(bytes: Uint8Array, node: Node): Data {
        return new Data('json', bytes.slice(...node.span));
    }

    /** The bytes of the data, as the body of a message carries them. */
    bytes(): Uint8Array {
        return this.#bytes.slice();
    }

    /** The text of a value of JSON or of a text, and nothing for bytes. */
    text(): string | undefined {
        return this.kind === 'bytes' ? undefined : textOf(this.#bytes);
    }

    /** What it is and how many bytes. */
    toJSON(): { readonly kind: DataKind; readonly length: number } {
        return { kind: this.kind, length: this.#bytes.length };
    }
}

inspectedAs(Data, 'Data', (data) => data.toJSON());

/** The bytes of `text`, which holds no half of a character: no bytes write one. */
function whole(text: string): Uint8Array {
    if (wellFormed(text) !== text) {
        throw new CloudEventError('data', 'data');
    }
    return utf8(text);
}

/** Why a document is not read, of the reasons the reader of JSON throws. */
export function unread(error: unknown): Kind {
    // Nothing else is thrown: the depth is bounded before it could reach the stack's.
    const { kind } = thrownAs(error, JsonError);
    if (kind === 'not_an_object') {
        // Of an event read by itself: what is no object is none.
        return 'not_an_event';
    }
    return kind === 'too_large' || kind === 'too_deep' || kind === 'repeated' ? kind : 'json';
}
