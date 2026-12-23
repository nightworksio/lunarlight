// A description with its Markdown kept, where the generator is asked to.

import { Schema } from '@nightworksio/lunarlight-schema';
import { expect, test } from 'vitest';

import { blockless } from '../src/doc.ts';
import { type File, Generator, type Language, LANGUAGES, type Options } from '../src/index.ts';
import { lines } from '../src/writer.ts';
import { described, documented, HOSTILE, INFOS } from './hostile.ts';

/**
 * A schema whose descriptions hold Markdown, a tag, the end of a comment and a character that turns
 * the text around: of a type, of a field and of a variant of a union.
 */
const DESCRIBED = JSON.stringify({
    $defs: {
        Pet: {
            type: 'object',
            required: ['name'],
            description:
                'A pet.\n\n```\nexit(1);\n```\n\n    exit(2);\n@var int\n**bold** */ \u{202e}x',
            properties: {
                name: { type: 'string', description: 'See [`exit`] & <b>{@link a}</b>' },
            },
        },
        Shape: {
            oneOf: [
                {
                    type: 'object',
                    description: 'A *square*.',
                    required: ['kind'],
                    properties: { kind: { const: 'square' } },
                },
                { type: 'object', required: ['kind'], properties: { kind: { const: 'dot' } } },
            ],
        },
    },
});

/** The files `language` writes for `schema` as `options` ask. */
function files(language: Language, schema: string, options: Options): File[] {
    return new Generator(language, options).files(Schema.read(schema).model());
}

/** What `language` writes to `path` for the schema with its Markdown kept. */
function live(language: Language, path: string): string {
    const file = files(language, DESCRIBED, { liveMarkdown: true }).find(
        (one) => one.path === path,
    );
    return file?.text ?? '';
}

test('a description keeps its Markdown where the generator is asked to', () => {
    const field = 'See [`exit`] & <b>{@link a}</b>';
    // The fenced block and the indented one are text to rustdoc, which would run either as a test.
    const rust = live('rust', 'pet.rs');
    expect(rust).toContain(
        '/// A pet.\n///\n/// \\`\\`\\`\n/// exit(1);\n/// \\`\\`\\`\n///\n///    exit(2);\n' +
            '/// @var int\n/// **bold** */ \\u{202e}x\n',
    );
    expect(rust).toContain(`    /// ${field}\n`);
    expect(live('rust', 'shape.rs')).toContain('    /// A *square*.\n');
    expect(live('rust', 'shape_square.rs')).toContain('/// A *square*.\n');

    const typescript = live('typescript', 'pet.ts');
    expect(typescript).toContain(
        '/**\n * A pet.\n *\n * ```\n * exit(1);\n * ```\n *\n *     exit(2);\n' +
            ' * @var int\n * **bold** *\\/ \\u202ex\n */\n',
    );
    expect(typescript).toContain(`  /** ${field} */\n`);

    const php = live('php', 'Pet.php');
    expect(php).toContain(' * @var int\n * **bold** *\\/ \\u{202e}x\n */\n');
    expect(php).toContain(`        /** ${field} */\n`);

    const python = live('python', 'pet.py');
    expect(python).toContain('    @var int\n    **bold** */ \\u202ex\n    """\n');
    expect(python).toContain(`    """${field}"""\n`);
});

test('a description is plain text unless the generator is asked for its Markdown', () => {
    const bare = JSON.stringify({ $defs: { Pet: { type: 'string' } } });
    for (const language of LANGUAGES) {
        const plain = files(language, DESCRIBED, {});
        expect(files(language, DESCRIBED, { liveMarkdown: false })).toEqual(plain);
        expect(files(language, DESCRIBED, { liveMarkdown: true })).not.toEqual(plain);
        const said = plain.map((file) => file.text).join('');
        expect(said).not.toContain('```');
        expect(said).not.toContain('<b>');
        expect(said).not.toContain('**bold**');
        // A schema with no description is written alike by both.
        expect(files(language, bare, { liveMarkdown: true })).toEqual(files(language, bare, {}));
    }
});

/**
 * The doc comment Rust writes of a type described as `description` with its Markdown kept, as
 * rustdoc reads it. No line of it opens a block of code: none holds three of a fence's marks in a
 * row, a tab or four spaces in a row, wherever in the line.
 */
function kept(description: string): string[] {
    const written = documented(files('rust', described(description), { liveMarkdown: true }));
    for (const line of written) {
        expect(line).not.toMatch(/```|~~~|\t| {4}/u);
    }
    expect(written, description).toEqual([...lines(blockless(description))]);
    return written;
}

test('no block of code of Markdown that is kept is one in Rust', () => {
    for (const description of HOSTILE) {
        expect(kept(description), description).not.toEqual([]);
    }
    expect(kept('A pet.\n\n    ```\n    x\n    ```\n    exit(1);')).toEqual([
        'A pet.',
        '',
        '   \\`\\`\\`',
        '   x',
        '   \\`\\`\\`',
        '   exit(1);',
    ]);
    expect(kept('> ```rust\n> exit(1);\n> ```\n-\t\texit(2);\n>     exit(3);')).toEqual([
        '> \\`\\`\\`rust',
        '> exit(1);',
        '> \\`\\`\\`',
        '-  exit(2);',
        '>   exit(3);',
    ]);
});

test('rustdoc reads no fence of Markdown that is kept, whatever its info', () => {
    for (const info of INFOS) {
        expect(kept(`\`\`\`${info}\nx\n\`\`\`\n~~~~${info}\ny\n~~~~`), info).toEqual([
            String.raw`\`\`\`` + info,
            'x',
            '\\`\\`\\`',
            String.raw`\~\~\~\~` + info,
            'y',
            '\\~\\~\\~\\~',
        ]);
    }
});
