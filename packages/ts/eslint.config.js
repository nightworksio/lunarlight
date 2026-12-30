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
