import { fileURLToPath } from 'node:url';

import { defineConfig } from 'vitest/config';

// The packages a run is limited to, space separated, which CI names for what a push reaches
// (.github/scripts/affected.py): their tests, and their source held to the floor. The tools' tests
// run either way, since they hold the source of every package to the repository's rules, which a
// change to one package can break. Without it, every package and the tools.
const only = process.env.LUNARLIGHT_PACKAGES?.split(' ').filter((name) => name !== '');

export default defineConfig({
    // A package that depends on another is tested against its source, as tsconfig.json says.
    resolve: {
        alias: [
            // The forge's `./family/…` entries, which its families' packages import.
            {
                find: /^@nightworksio\/lunarlight-forge\/family\/(.*)$/,
                replacement: fileURLToPath(new URL('./forge/src/family/$1.ts', import.meta.url)),
            },
            // Openid's entry of how a token is read, which `webhook` reads its own tokens through.
            {
                find: '@nightworksio/lunarlight-openid/token',
                replacement: fileURLToPath(new URL('./openid/src/token.ts', import.meta.url)),
            },
            // Schema's entry of formats, which `cloudevents` asks for a URI and a moment.
            {
                find: '@nightworksio/lunarlight-schema/formats',
                replacement: fileURLToPath(new URL('./schema/src/formats.ts', import.meta.url)),
            },
            {
                find: /^@nightworksio\/lunarlight-(.*)$/,
                replacement: fileURLToPath(new URL('./$1/src/index.ts', import.meta.url)),
            },
        ],
    },
    test: {
        // A busy machine is no failure. A test that never ends still is one.
        testTimeout: 120_000,
        include: [
            ...(only?.map((name) => `${name}/test/**/*.test.ts`) ?? ['*/test/**/*.test.ts']),
            'tools/*.test.ts',
        ],
        coverage: {
            include: only?.map((name) => `${name}/src/**/*.ts`) ?? [
                '*/src/**/*.ts',
                'tools/vectors.ts',
            ],
            thresholds: { 100: true },
        },
    },
});
