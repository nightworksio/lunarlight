// Each refusal says what is wrong, and explains what happened, what it means and what to do, word
// for word as the Rust crate's `Kind` and its `Explain` say them.
import { CryptoError } from '@nightworksio/lunarlight-crypto';
import { Credential } from '@nightworksio/lunarlight-http';
import { codes } from '@nightworksio/lunarlight-problem';
import { expect, test } from 'vitest';

import { ForgeError, KINDS, type Kind, says } from '../src/index.ts';

const UNASKED = 'Nothing was asked of the service.';
const REFUSED = 'Nothing the service answered was used.';

const WRITTEN: readonly [string, string, string] = [
    'The forge, the repository or what was asked of it is not written as the forge reads it.',
    UNASKED,
    "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, give each title, branch, tag, message and app's issuer, and each file by its path, once.",
];

const TOKEN: readonly [string, string, string] = [
    'The forge refuses the token, or what it may do.',
    REFUSED,
    'Give a token that may read or write the repository, with the scopes the forge asks for.',
];

const UNREAD: readonly [string, string, string] = [
    "The service's answer cannot be read.",
    REFUSED,
    'Try again later, and report the service if it answers the same.',
];

/** Each kind, its sentence, and what it explains. */
const SAID: readonly (readonly [Kind, string, readonly [string, string, string]])[] = [
    [
        'bad_url',
        'the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own',
        WRITTEN,
    ],
    ['bad_token', Credential.REFUSED, Credential.EXPLAINED],
    [
        'bad_repository',
        "the repository's path is not the names its forge takes, joined by `/`",
        WRITTEN,
    ],
    [
        'bad_name',
        'the tag, branch, commit, marker or number names nothing a forge is asked for',
        WRITTEN,
    ],
    ['bad_path', 'the path is not names joined by `/`, none of them empty', WRITTEN],
    [
        'empty',
        "the title, the comment, the message, the branch, the change, the app's issuer or the batch is empty",
        WRITTEN,
    ],
    [
        'too_many',
        'the change names more files than one commit takes, or one twice, or the batch asks more than one query takes',
        WRITTEN,
    ],
    [
        'unsupported',
        "the forge's API cannot do what was asked",
        [
            "The forge's API cannot do what was asked.",
            UNASKED,
            'Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on GitLab.',
        ],
    ],
    ['malformed', "the forge's answer is not the JSON it should be", UNREAD],
    ['too_long', "the forge's answer is longer than is read", UNREAD],
    ['bad_link', "the listing's links are not written as RFC 8288 says", UNREAD],
    [
        'elsewhere',
        "the listing's next page is outside the API it was asked of",
        [
            'The forge led to a page outside the API it was asked of.',
            REFUSED,
            'Name the API at the address the forge writes its own links with.',
        ],
    ],
    ['unauthorized', 'the forge asks for a token that was not given or was refused', TOKEN],
    ['forbidden', 'the token may not do what was asked', TOKEN],
    [
        'rate_limited',
        "the forge's rate limit was reached",
        [
            "The forge's rate limit was reached.",
            REFUSED,
            'Wait until it resets, then ask again; with a token the limit is higher.',
        ],
    ],
    [
        'not_a_file',
        'what is at the path is not a file',
        [
            'What is at the path is not a file: a directory, a link or a submodule.',
            REFUSED,
            'Name the path of a file.',
        ],
    ],
    [
        'conflict',
        'the branch holds other than the write expected',
        [
            'The branch holds other than the write expected.',
            'Nothing was written.',
            'Read what the branch holds now, then write again against it.',
        ],
    ],
    [
        'missing',
        'what the write or the listing names is not there',
        [
            "What the write or the listing names is not there: the repository, the branch, the commit, the run, the job, the variable or the pull request, or the project a listing's later page reads.",
            'Nothing was written, and a listing cut short is not answered as if it were whole.',
            'Make the branch, or name what is there, and read a listing again from its first page.',
        ],
    ],
    [
        'not_an_event',
        "the delivery's headers name no forge's event",
        [
            "The delivery's headers name no event of a forge this reads.",
            'Nothing of the delivery was read.',
            "Send the forge's webhook here with its own headers, and read it as the forge that sends it.",
        ],
    ],
    [
        'no_token',
        'the forge answered with no token that can be used',
        [
            'The forge answered with no token that can be used.',
            REFUSED,
            'Ask for the token again later, and report the forge if it answers the same.',
        ],
    ],
    [
        'unsigned',
        "the app's JWT could not be signed",
        [
            "The app's JWT could not be signed.",
            UNASKED,
            "Give the app's private key, as GitHub wrote it, to a signer that signs RS256 with it, and sign at the time it is now.",
        ],
    ],
    [
        'declined',
        'the forge declined to do what was asked',
        [
            'The forge declined to do what was asked.',
            'Nothing was done.',
            'Read what the forge said of it, put that right, then ask again.',
        ],
    ],
    ['answered', 'the forge answered with a status that is no answer to what was asked', UNREAD],
    [
        'unanswered',
        'nothing answered',
        [
            'The service did not answer.',
            'The request may or may not have reached it.',
            'Check that the service can be reached from here, then try again.',
        ],
    ],
];

test('each kind says what is wrong, and explains it, as the crate does', () => {
    const { FORGE: code } = codes('https://acme.example/errors', {
        FORGE: { code: 'ACME-8', status: 502, title: 'Forge', docs: 'Look.' },
    });
    expect(SAID.map(([kind]) => kind)).toEqual(KINDS);
    for (const [kind, sentence, [what, means, todo]] of SAID) {
        const error = new ForgeError(kind);
        expect([error.name, error.kind, error.message]).toEqual(['ForgeError', kind, sentence]);
        expect(says(kind)).toBe(sentence);
        const id = kind === 'bad_token' ? Credential.refused().said.id : `forge.reason.${kind}`;
        expect(error.said.id).toBe(id);
        const problem = error.explain(code);
        expect([problem.what, problem.means, problem.todo, problem.detail]).toEqual([
            what,
            means,
            todo,
            sentence,
        ]);
        expect(problem.detailSaid?.id).toBe(id);
    }
});

test('what more is known is a message around the reason, the forge’s words apart', () => {
    const limited = new ForgeError('rate_limited', {
        status: 403,
        retryAfter: 60_000_000_000n,
        answered: 'slow down',
    });
    expect(limited.message).toBe(
        "the forge's rate limit was reached (403); it resets in 60s: slow down",
    );
    expect(JSON.stringify(limited.said)).toBe(
        '{"id":"http.answer.said","arguments":{"fault":{"id":"forge.part.reset","arguments":' +
            '{"what":{"id":"http.answer.status","arguments":{"fault":' +
            '{"id":"forge.reason.rate_limited","arguments":{}},"status":403}},"seconds":60}},' +
            '"said":null}}',
    );
    const unread = new ForgeError('malformed', { detail: 'full_name' });
    expect([unread.message, unread.said.id]).toEqual([
        "the forge's answer is not the JSON it should be: `full_name` did not read",
        'forge.part.detail',
    ]);
    const led = new ForgeError('elsewhere', { origin: 'https://other.example' });
    expect([led.message, led.said.id]).toEqual([
        "the listing's next page is outside the API it was asked of at https://other.example",
        'forge.part.origin',
    ]);
});

test.each([
    ['unsendable', 'cannot be sent as it is written'],
    ['refused', 'may not be reached'],
    ['unconnected', 'could not be reached'],
    ['broken', 'broke off before it answered'],
    ['timed_out', 'did not answer in time'],
] as const)('nothing answered as the request was %s', (why, sentence) => {
    const error = ForgeError.unanswered(why);
    expect(error.message).toBe(`nothing answered: the forge ${sentence}`);
    expect(error.said.id).toBe(`forge.unanswered.${why}`);
});

test('what a signer threw is in no public argument', () => {
    const refused = new CryptoError('refused', 'APP_KEY');
    const ours = new ForgeError('unsigned', { crypto: refused });
    expect(ours.message).toBe(`the app's JWT could not be signed: ${refused.message}`);
    expect(ours.said.id).toBe('said.joined.because_withheld');
    expect(JSON.stringify(ours.said)).not.toContain('APP_KEY');
    const other = new ForgeError('unsigned', { crypto: new Error('no card') });
    expect(other.message).toBe("the app's JWT could not be signed: no card");
    expect(JSON.stringify(other.said)).not.toContain('no card');
    // What is no error says nothing of why.
    expect(new ForgeError('unsigned', { crypto: 'no' }).message).toBe(says('unsigned'));
});

test('a conflict names its file and shows it nowhere', () => {
    const error = new ForgeError('conflict', { path: 'notes/a.txt' });
    expect(error.path).toBe('notes/a.txt');
    expect(error.message).toBe(new ForgeError('conflict').message);
    expect(new ForgeError('conflict').path).toBeUndefined();
});

test('what may be answered otherwise later is transient', () => {
    expect(new ForgeError('answered', { status: 500 }).transient()).toBe(true);
    expect(new ForgeError('answered', { status: 503 }).transient()).toBe(true);
    expect(new ForgeError('answered', { status: 499 }).transient()).toBe(false);
    expect(new ForgeError('conflict', { status: 409 }).transient()).toBe(false);
    expect(new ForgeError('malformed').transient()).toBe(false);
    expect(new ForgeError('rate_limited').transient()).toBe(true);
    const unanswered = [
        ['timed_out', true],
        ['broken', true],
        ['unconnected', true],
        ['refused', false],
        ['unsendable', false],
    ] as const;
    for (const [why, transient] of unanswered) {
        expect(ForgeError.unanswered(why).transient(), why).toBe(transient);
    }
});
