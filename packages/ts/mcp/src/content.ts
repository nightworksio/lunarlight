// What the application answers a question with: what a tool gave, what a resource holds, and the
// messages of a prompt.

import { append, byteLength } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';
import { NewValue } from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { JUNE_2025, type Revision } from './revision.ts';
import { type Members, said } from './written.ts';

/**
 * What a resource holds: text, or bytes, at its URI and of its media type. Its JSON and what Node's
 * inspector prints say whether it is text or bytes and how long, never what it holds: a resource
 * may be a credential's file.
 */
export class Contents {
    readonly #uri: string;
    readonly #mime: string | undefined;
    /** Whether the body is bytes in base64, and no text. */
    readonly #blob: boolean;
    readonly #body: string;

    private constructor(uri: string, mime: string | undefined, blob: boolean, body: string) {
        this.#uri = uri;
        this.#mime = mime;
        this.#blob = blob;
        this.#body = body;
    }

    /** The text `text` of the resource at `uri`, of the media type `mime` where it has one. */
    static text(uri: string, mime: string | undefined, text: string): Contents {
        return new Contents(uri, mime, false, text);
    }

    /**
     * The bytes `bytes` of the resource at `uri`, of the media type `mime` where it has one. They
     * are written as base64, as the protocol carries bytes.
     */
    static blob(uri: string, mime: string | undefined, bytes: Uint8Array): Contents {
        return new Contents(uri, mime, true, base64(bytes));
    }

    /**
     * The contents as the protocol writes them.
     *
     * @internal
     */
    value(): NewValue {
        return NewValue.object([
            ['uri', NewValue.string(this.#uri)],
            ...said('mimeType', this.#mime),
            [this.#blob ? 'blob' : 'text', NewValue.string(this.#body)],
        ]);
    }

    /** Whether it is bytes, and how many bytes its body is as it is written. */
    toJSON(): { readonly blob: boolean; readonly bytes: number } {
        return { blob: this.#blob, bytes: byteLength(this.#body) };
    }
}

inspectedAs(Contents, 'Contents', (one) => one.toJSON());

/** What a block is. */
type Block =
    | { readonly kind: 'text'; readonly text: string }
    | { readonly kind: 'image' | 'audio'; readonly data: string; readonly mime: string }
    | {
          readonly kind: 'resource_link';
          readonly uri: string;
          readonly name: string;
          readonly mime: string | undefined;
      }
    | { readonly kind: 'resource'; readonly contents: Contents };

/**
 * One block of what a tool gave or of a prompt's message. Its JSON and what Node's inspector prints
 * say the kind of block and how long it is, never what it says.
 */
export class Content {
    readonly #block: Block;

    private constructor(block: Block) {
        this.#block = block;
    }

    /** The text `text`. */
    static text(text: string): Content {
        return new Content({ kind: 'text', text });
    }

    /** The image whose bytes are `bytes`, of the media type `mime`. */
    static image(bytes: Uint8Array, mime: string): Content {
        return new Content({ kind: 'image', data: base64(bytes), mime });
    }

    /** The sound whose bytes are `bytes`, of the media type `mime`. */
    static audio(bytes: Uint8Array, mime: string): Content {
        return new Content({ kind: 'audio', data: base64(bytes), mime });
    }

    /**
     * A link to the resource at `uri`, named `name`, of the media type `mime` where it has one. A
     * link has a form from `2025-06-18` on.
     */
    static link(uri: string, name: string, mime?: string): Content {
        return new Content({ kind: 'resource_link', uri, name, mime });
    }

    /** The resource `contents`, carried within the block. */
    static embedded(contents: Contents): Content {
        return new Content({ kind: 'resource', contents });
    }

    /**
     * Whether `revision` has a form for the block: a link came with `2025-06-18`.
     *
     * @internal
     */
    fits(revision: Revision): boolean {
        return this.#block.kind !== 'resource_link' || revision >= JUNE_2025;
    }

    /**
     * The block as the protocol writes it.
     *
     * @internal
     */
    value(): NewValue {
        const block = this.#block;
        const members: Members = [['type', NewValue.string(block.kind)]];
        switch (block.kind) {
            case 'text':
                members.push(['text', NewValue.string(block.text)]);
                break;
            case 'image':
            case 'audio':
                members.push(
                    ['data', NewValue.string(block.data)],
                    ['mimeType', NewValue.string(block.mime)],
                );
                break;
            case 'resource_link':
                append(members, [
                    ['uri', NewValue.string(block.uri)],
                    ['name', NewValue.string(block.name)],
                    ...said('mimeType', block.mime),
                ]);
                break;
            default:
                members.push(['resource', block.contents.value()]);
        }
        return NewValue.object(members);
    }

    /** The kind of block, and how many bytes what it says is as it is written. */
    toJSON(): { readonly kind: string; readonly bytes: number } {
        const block = this.#block;
        switch (block.kind) {
            case 'text':
                return { kind: block.kind, bytes: byteLength(block.text) };
            case 'image':
            case 'audio':
                return { kind: block.kind, bytes: byteLength(block.data) };
            case 'resource_link':
                return { kind: block.kind, bytes: byteLength(block.uri) };
            default:
                return { kind: block.kind, bytes: block.contents.toJSON().bytes };
        }
    }
}

inspectedAs(Content, 'Content', (one) => one.toJSON());

/**
 * What a tool gave: its blocks, what it gave as a JSON object where it has structure, and whether it
 * is the tool's own failure. Its JSON and what Node's inspector prints say how many blocks and how
 * many bytes of structure, never what they say.
 */
export class ToolResult {
    readonly #content: readonly Content[];
    #structured: string | undefined;
    #failed = false;

    /** What a tool gave, as `content`. */
    constructor(content: readonly Content[]) {
        this.#content = [...content];
    }

    /**
     * The same, with what it gave as the JSON object `json`, which is read when the result is
     * handed to its session.
     */
    structured(json: string): ToolResult {
        const result = new ToolResult(this.#content);
        result.#structured = json;
        result.#failed = this.#failed;
        return result;
    }

    /**
     * The same, as the tool's own failure, which its blocks tell of and a model may correct itself
     * by.
     */
    failed(): ToolResult {
        const result = new ToolResult(this.#content);
        result.#structured = this.#structured;
        result.#failed = true;
        return result;
    }

    /**
     * What it holds, for the session that writes it.
     *
     * @internal
     */
    parts(): {
        readonly content: readonly Content[];
        readonly structured: string | undefined;
        readonly failed: boolean;
    } {
        return { content: this.#content, structured: this.#structured, failed: this.#failed };
    }

    /**
     * Each block as it shows itself, the bytes of its structure where it has one, and whether it
     * failed.
     */
    toJSON(): {
        readonly content: readonly Content[];
        readonly structuredBytes: number | undefined;
        readonly failed: boolean;
    } {
        const structured = this.#structured;
        return {
            content: this.#content,
            structuredBytes: structured === undefined ? undefined : byteLength(structured),
            failed: this.#failed,
        };
    }
}

inspectedAs(ToolResult, 'ToolResult', (one) => one.toJSON());

/**
 * The messages of a prompt, each said by the user or by the assistant. Its JSON and what Node's
 * inspector prints say who says each message and how each block shows itself, never what one says.
 */
export class Prompted {
    #description: string | undefined;
    /** Each message: whether the assistant says it, and what it is. */
    #messages: readonly (readonly [boolean, Content])[] = [];

    /** The same, described as `description`. */
    description(description: string): Prompted {
        return this.#with(description, this.#messages);
    }

    /** The same, with `content` said by the user after its messages. */
    user(content: Content): Prompted {
        return this.#with(this.#description, [...this.#messages, [false, content]]);
    }

    /** The same, with `content` said by the assistant after its messages. */
    assistant(content: Content): Prompted {
        return this.#with(this.#description, [...this.#messages, [true, content]]);
    }

    /**
     * What it holds, for the session that writes it.
     *
     * @internal
     */
    parts(): {
        readonly description: string | undefined;
        readonly messages: readonly (readonly [boolean, Content])[];
    } {
        return { description: this.#description, messages: this.#messages };
    }

    /** Whether it is described, and each message's role and block as the block shows itself. */
    toJSON(): {
        readonly described: boolean;
        readonly messages: readonly { readonly role: string; readonly content: Content }[];
    } {
        return {
            described: this.#description !== undefined,
            messages: this.#messages.map(([assistant, content]) => ({
                role: roleOf(assistant),
                content,
            })),
        };
    }

    /** A prompt described as `description`, with `messages`. */
    #with(
        description: string | undefined,
        messages: readonly (readonly [boolean, Content])[],
    ): Prompted {
        const prompted = new Prompted();
        prompted.#description = description;
        prompted.#messages = messages;
        return prompted;
    }
}

inspectedAs(Prompted, 'Prompted', (one) => one.toJSON());

/**
 * Who says a message, as the protocol names the role.
 *
 * @internal
 */
export function roleOf(assistant: boolean): string {
    return assistant ? 'assistant' : 'user';
}

/**
 * What the application answers a question with: what the tool that was called gave; what the
 * resource that was read holds, a part for each of its contents; the messages of the prompt that
 * was asked for; `not_found` where there is no resource at the URI that was read; or `failed` where
 * the application failed, and says no more of it to the client.
 */
export type Outcome =
    | { readonly tool: ToolResult }
    | { readonly resource: readonly Contents[] }
    | { readonly prompt: Prompted }
    | 'not_found'
    | 'failed';
