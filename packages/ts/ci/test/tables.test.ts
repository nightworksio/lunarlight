// What is written in two languages is the same in both: the Rust crate's tables say what it is.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    AZURE_ACCESS_TOKEN,
    AZURE_API_VERSION,
    AZURE_REQUEST_URL,
    AZURE_SERVICE_CONNECTION,
    BITBUCKET_TOKEN,
    CIRCLECI_TOKENS,
    CIS,
    GITHUB_REQUEST_TOKEN,
    GITHUB_REQUEST_URL,
    ID_TOKEN_KINDS,
    MOST_ID_TOKEN_ANSWER_BYTES,
    MOST_ID_TOKEN_BYTES,
    MOST_STEP_SUMMARY_BYTES,
    OUTPUT_KINDS,
    title,
} from '../src/index.ts';

const crate = tables('ci');

test('the variables and the bounds are the crate’s', () => {
    expect({
        AZURE_ACCESS_TOKEN,
        AZURE_API_VERSION,
        AZURE_REQUEST_URL,
        AZURE_SERVICE_CONNECTION,
        BITBUCKET_TOKEN,
        CIRCLECI_TOKENS,
        GITHUB_REQUEST_TOKEN,
        GITHUB_REQUEST_URL,
        MOST_ID_TOKEN_ANSWER_BYTES,
        MOST_ID_TOKEN_BYTES,
        MOST_STEP_SUMMARY_BYTES,
    }).toEqual(
        Object.fromEntries(
            Object.entries(crate).filter(
                ([name]) =>
                    !['CIS', 'ID_TOKEN_KINDS', 'OUTPUT_KINDS', 'USES_KINDS'].includes(name),
            ),
        ),
    );
});

test('every CI and every kind is named in the crate’s order', () => {
    expect(CIS.map((ci) => [ci, title(ci)])).toEqual(crate['CIS']);
    expect(ID_TOKEN_KINDS).toEqual(crate['ID_TOKEN_KINDS']);
    expect(OUTPUT_KINDS).toEqual(crate['OUTPUT_KINDS']);
});
