// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.refusedCrossOrigin(),
        "the request was sent by another site's page",
        'session.refused.cross_origin',
        {},
    ],
    [
        messages.refusedFormToken(),
        "the request does not carry its session's form token",
        'session.refused.form_token',
        {},
    ],
    [
        messages.unmadeBadKey(),
        'a kept key is not `sha256:` and 64 lowercase hex digits',
        'session.unmade.bad_key',
        {},
    ],
    [
        messages.unmadeBadOrigin(),
        'an origin is no URL of https or http with a host',
        'session.unmade.bad_origin',
        {},
    ],
    [messages.unmadeUnrandom(), 'no random bytes could be drawn', 'session.unmade.unrandom', {}],
    [
        messages.unmadeUnrandomBecause('r1'),
        'no random bytes could be drawn: r1',
        'session.unmade.unrandom_because',
        { reason: null },
    ],
    [
        messages.explainedRefused(),
        'Nothing the request asked for was done.',
        'session.explained.refused',
        {},
    ],
    [
        messages.explainedUnmade(),
        'No session was begun, found or checked.',
        'session.explained.unmade',
        {},
    ],
    [
        messages.explainedCrossOriginWhat(),
        "Another site's page sent the request.",
        'session.explained.cross_origin.what',
        {},
    ],
    [
        messages.explainedCrossOriginTodo(),
        "Send it again from the application's own page.",
        'session.explained.cross_origin.todo',
        {},
    ],
    [
        messages.explainedFormTokenWhat(),
        "The request does not carry its form's token.",
        'session.explained.form_token.what',
        {},
    ],
    [
        messages.explainedFormTokenTodo(),
        'Reload the page and send the form again.',
        'session.explained.form_token.todo',
        {},
    ],
    [
        messages.explainedBadKeyWhat(),
        "A session's kept key is not written as one.",
        'session.explained.bad_key.what',
        {},
    ],
    [
        messages.explainedBadKeyTodo(),
        "Keep it as `sha256:` and the 64 lowercase hex digits of the id's SHA-256.",
        'session.explained.bad_key.todo',
        {},
    ],
    [
        messages.explainedBadOriginWhat(),
        'An origin the application names as its own is not one.',
        'session.explained.bad_origin.what',
        {},
    ],
    [
        messages.explainedBadOriginTodo(),
        'Name each origin as a browser does, such as `https://notes.example`.',
        'session.explained.bad_origin.todo',
        {},
    ],
    [
        messages.explainedUnrandomWhat(),
        'No random bytes could be drawn.',
        'session.explained.unrandom.what',
        {},
    ],
    [
        messages.explainedUnrandomTodo(),
        'Check that the host has a source of random bytes; no id is made from a weaker one.',
        'session.explained.unrandom.todo',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
