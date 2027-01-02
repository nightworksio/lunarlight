import { defineConfig } from 'eslint/config';
import tseslint from 'typescript-eslint';

export default defineConfig(
    { ignores: ['*.config.js', '**/dist/', 'coverage/', 'reports/', '.stryker-tmp/'] },
    ...tseslint.configs.strictTypeChecked,
    ...tseslint.configs.stylisticTypeChecked,
    {
        languageOptions: { parserOptions: { projectService: true } },
        linterOptions: { noInlineConfig: true, reportUnusedDisableDirectives: 'error' },
        rules: {
            eqeqeq: 'error',
            'no-console': 'error',
            // A number in a message is written the same everywhere.
            '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
        },
    },
    { files: ['tools/*.ts'], rules: { 'no-console': 'off' } },
    {
        // A spread passes each item of a list as an argument of its own, and an engine takes some
        // 120,000 before it throws a bare `RangeError`: a list a caller's limit or a caller's value
        // sizes can reach that. `shared`'s helpers take one item at a time.
        files: ['*/src/**/*.ts'],
        rules: {
            'no-restricted-syntax': [
                'error',
                {
                    selector: "CallExpression[callee.property.name='push'] > SpreadElement",
                    message: 'Add the items with append of the shared package, or a loop.',
                },
                {
                    selector:
                        "CallExpression[callee.object.name='Math'][callee.property.name=/^m(ax|in)$/] > SpreadElement",
                    message:
                        'Take the largest or the smallest with largest or smallest of the shared package.',
                },
                {
                    selector:
                        "CallExpression[callee.object.name='String'][callee.property.name=/^fromC(harCode|odePoint)$/] > SpreadElement",
                    message: 'Write the code points with fromPoints of the shared package.',
                },
            ],
        },
    },
    {
        // A decoder made without `ignoreBOM` drops a byte order mark in front, and the text is
        // another than the one Rust reads; `shared` holds the one encoder and the decoders that
        // keep it, so that no package can come to read bytes differently. `encoding` needs no
        // package, and writes a text it is handed as bytes with an encoder of its own.
        files: ['*/src/**/*.ts'],
        ignores: ['encoding/src/**', 'shared/src/**'],
        rules: {
            'no-restricted-globals': [
                'error',
                {
                    name: 'TextDecoder',
                    message: 'Read bytes as text with textOf or lossy of the shared package.',
                },
                {
                    name: 'TextEncoder',
                    message: 'Write text as bytes with utf8 of the shared package.',
                },
            ],
        },
    },
);
