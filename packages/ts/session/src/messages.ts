// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The browser says so of a request that would change something.
 *
 * `session.refused.cross_origin`
 */
export function refusedCrossOrigin(): said.Message {
    return new said.Message('session.refused.cross_origin', "the request was sent by another site's page");
}

/**
 * A form token is a text the application puts in its own forms, which another site cannot know.
 *
 * `session.refused.form_token`
 */
export function refusedFormToken(): said.Message {
    return new said.Message('session.refused.form_token', "the request does not carry its session's form token");
}

/**
 * What is in backquotes is written so in the key and stays as it is.
 *
 * `session.unmade.bad_key`
 */
export function unmadeBadKey(): said.Message {
    return new said.Message('session.unmade.bad_key', 'a kept key is not `sha256:` and 64 lowercase hex digits');
}

/**
 * An origin is the address of a site: its scheme, host and port.
 *
 * `session.unmade.bad_origin`
 */
export function unmadeBadOrigin(): said.Message {
    return new said.Message('session.unmade.bad_origin', 'an origin is no URL of https or http with a host');
}

/**
 * A session's id is made of random bytes, so that nobody can guess it.
 *
 * `session.unmade.unrandom`
 */
export function unmadeUnrandom(): said.Message {
    return new said.Message('session.unmade.unrandom', 'no random bytes could be drawn');
}

/**
 * The reason is what the source of the random bytes said, in English.
 *
 * `session.unmade.unrandom_because`
 */
export function unmadeUnrandomBecause(reason: string): said.Message {
    return new said.Message('session.unmade.unrandom_because', `no random bytes could be drawn: ${reason}`, [
        said.privately('reason', said.text(reason)),
    ]);
}

/**
 * It follows what happened to the request.
 *
 * `session.explained.refused`
 */
export function explainedRefused(): said.Sentence {
    return new said.Sentence('session.explained.refused', 'Nothing the request asked for was done.');
}

/**
 * It follows what was wrong with what the application itself gave.
 *
 * `session.explained.unmade`
 */
export function explainedUnmade(): said.Sentence {
    return new said.Sentence('session.explained.unmade', 'No session was begun, found or checked.');
}

/**
 * The request would change something, and came from a page that is not the application's.
 *
 * `session.explained.cross_origin.what`
 */
export function explainedCrossOriginWhat(): said.Sentence {
    return new said.Sentence('session.explained.cross_origin.what', "Another site's page sent the request.");
}

/**
 * It is said to the person whose browser sent the request.
 *
 * `session.explained.cross_origin.todo`
 */
export function explainedCrossOriginTodo(): said.Sentence {
    return new said.Sentence('session.explained.cross_origin.todo', "Send it again from the application's own page.");
}

/**
 * The token is a text the application puts in its own forms, which another site cannot know.
 *
 * `session.explained.form_token.what`
 */
export function explainedFormTokenWhat(): said.Sentence {
    return new said.Sentence('session.explained.form_token.what', "The request does not carry its form's token.");
}

/**
 * It is said to the person whose browser sent the form.
 *
 * `session.explained.form_token.todo`
 */
export function explainedFormTokenTodo(): said.Sentence {
    return new said.Sentence('session.explained.form_token.todo', 'Reload the page and send the form again.');
}

/**
 * The key is what the application's store keeps the session under.
 *
 * `session.explained.bad_key.what`
 */
export function explainedBadKeyWhat(): said.Sentence {
    return new said.Sentence('session.explained.bad_key.what', "A session's kept key is not written as one.");
}

/**
 * What is in backquotes is written so in the key and stays as it is; SHA-256 is the name of a hash.
 *
 * `session.explained.bad_key.todo`
 */
export function explainedBadKeyTodo(): said.Sentence {
    return new said.Sentence('session.explained.bad_key.todo', "Keep it as `sha256:` and the 64 lowercase hex digits of the id's SHA-256.");
}

/**
 * An origin is the address of a site: its scheme, host and port.
 *
 * `session.explained.bad_origin.what`
 */
export function explainedBadOriginWhat(): said.Sentence {
    return new said.Sentence('session.explained.bad_origin.what', 'An origin the application names as its own is not one.');
}

/**
 * What is in backquotes is an example of an origin and stays as it is.
 *
 * `session.explained.bad_origin.todo`
 */
export function explainedBadOriginTodo(): said.Sentence {
    return new said.Sentence('session.explained.bad_origin.todo', 'Name each origin as a browser does, such as `https://notes.example`.');
}

/**
 * A session's id is made of random bytes, so that nobody can guess it.
 *
 * `session.explained.unrandom.what`
 */
export function explainedUnrandomWhat(): said.Sentence {
    return new said.Sentence('session.explained.unrandom.what', 'No random bytes could be drawn.');
}

/**
 * The host is the machine or the platform the application runs on.
 *
 * `session.explained.unrandom.todo`
 */
export function explainedUnrandomTodo(): said.Sentence {
    return new said.Sentence('session.explained.unrandom.todo', 'Check that the host has a source of random bytes; no id is made from a weaker one.');
}
