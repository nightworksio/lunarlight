// Each message this package says, its English, its id and what of it leaves as JSON: the forge's own
// words are held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another, and what it leaves as. */
const within = new Message('acme.within', 'within');
const WITHIN = { id: 'acme.within', arguments: {} };

test.each([
    [
        messages.reasonBadUrl(),
        'the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own',
        'forge.reason.bad_url',
        {},
    ],
    [
        messages.reasonBadRepository(),
        "the repository's path is not the names its forge takes, joined by `/`",
        'forge.reason.bad_repository',
        {},
    ],
    [
        messages.reasonBadName(),
        'the tag, branch, commit, marker or number names nothing a forge is asked for',
        'forge.reason.bad_name',
        {},
    ],
    [
        messages.reasonBadPath(),
        'the path is not names joined by `/`, none of them empty',
        'forge.reason.bad_path',
        {},
    ],
    [
        messages.reasonEmpty(),
        "the title, the comment, the message, the branch, the change, the app's issuer or the batch is empty",
        'forge.reason.empty',
        {},
    ],
    [
        messages.reasonTooMany(),
        'the change names more files than one commit takes, or one twice, or the batch asks more than one query takes',
        'forge.reason.too_many',
        {},
    ],
    [
        messages.reasonUnsupported(),
        "the forge's API cannot do what was asked",
        'forge.reason.unsupported',
        {},
    ],
    [
        messages.reasonMalformed(),
        "the forge's answer is not the JSON it should be",
        'forge.reason.malformed',
        {},
    ],
    [
        messages.reasonTooLong(),
        "the forge's answer is longer than is read",
        'forge.reason.too_long',
        {},
    ],
    [
        messages.reasonBadLink(),
        "the listing's links are not written as RFC 8288 says",
        'forge.reason.bad_link',
        {},
    ],
    [
        messages.reasonElsewhere(),
        "the listing's next page is outside the API it was asked of",
        'forge.reason.elsewhere',
        {},
    ],
    [
        messages.reasonUnauthorized(),
        'the forge asks for a token that was not given or was refused',
        'forge.reason.unauthorized',
        {},
    ],
    [
        messages.reasonForbidden(),
        'the token may not do what was asked',
        'forge.reason.forbidden',
        {},
    ],
    [
        messages.reasonRateLimited(),
        "the forge's rate limit was reached",
        'forge.reason.rate_limited',
        {},
    ],
    [messages.reasonNotAFile(), 'what is at the path is not a file', 'forge.reason.not_a_file', {}],
    [
        messages.reasonConflict(),
        'the branch holds other than the write expected',
        'forge.reason.conflict',
        {},
    ],
    [
        messages.reasonMissing(),
        'what the write or the listing names is not there',
        'forge.reason.missing',
        {},
    ],
    [
        messages.reasonNotAnEvent(),
        "the delivery's headers name no forge's event",
        'forge.reason.not_an_event',
        {},
    ],
    [
        messages.reasonNoToken(),
        'the forge answered with no token that can be used',
        'forge.reason.no_token',
        {},
    ],
    [messages.reasonUnsigned(), "the app's JWT could not be signed", 'forge.reason.unsigned', {}],
    [
        messages.reasonDeclined(),
        'the forge declined to do what was asked',
        'forge.reason.declined',
        {},
    ],
    [
        messages.reasonAnswered(),
        'the forge answered with a status that is no answer to what was asked',
        'forge.reason.answered',
        {},
    ],
    [messages.reasonUnanswered(), 'nothing answered', 'forge.reason.unanswered', {}],
    [
        messages.partDetail(within, 'x-member'),
        'within: `x-member` did not read',
        'forge.part.detail',
        { what: WITHIN, member: 'x-member' },
    ],
    [
        messages.partOrigin(within, 'x-origin'),
        'within at x-origin',
        'forge.part.origin',
        { what: WITHIN, origin: 'x-origin' },
    ],
    [
        messages.partReset(within, 8),
        'within; it resets in 8s',
        'forge.part.reset',
        { what: WITHIN, seconds: 8 },
    ],
    [
        messages.partSaid(within, 'x-said'),
        'within: x-said',
        'forge.part.said',
        { what: WITHIN, said: null },
    ],
    [
        messages.unansweredUnsendable(within),
        'within: the forge cannot be sent as it is written',
        'forge.unanswered.unsendable',
        { what: WITHIN },
    ],
    [
        messages.unansweredRefused(within),
        'within: the forge may not be reached',
        'forge.unanswered.refused',
        { what: WITHIN },
    ],
    [
        messages.unansweredUnconnected(within),
        'within: the forge could not be reached',
        'forge.unanswered.unconnected',
        { what: WITHIN },
    ],
    [
        messages.unansweredBroken(within),
        'within: the forge broke off before it answered',
        'forge.unanswered.broken',
        { what: WITHIN },
    ],
    [
        messages.unansweredTimedOut(within),
        'within: the forge did not answer in time',
        'forge.unanswered.timed_out',
        { what: WITHIN },
    ],
    [messages.explainedUnasked(), 'Nothing was asked of the forge.', 'forge.explained.unasked', {}],
    [
        messages.explainedRefused(),
        'Nothing the forge answered was used.',
        'forge.explained.refused',
        {},
    ],
    [messages.explainedUnwritten(), 'Nothing was written.', 'forge.explained.unwritten', {}],
    [
        messages.explainedWrittenWhat(),
        'The forge, the repository or what was asked of it is not written as the forge reads it.',
        'forge.explained.written.what',
        {},
    ],
    [
        messages.explainedWrittenTodo(),
        "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, give each title, branch, tag, message and app's issuer, and each file by its path, once.",
        'forge.explained.written.todo',
        {},
    ],
    [
        messages.explainedConflictWhat(),
        'The branch holds other than the write expected.',
        'forge.explained.conflict.what',
        {},
    ],
    [
        messages.explainedConflictTodo(),
        'Read what the branch holds now, then write again against it.',
        'forge.explained.conflict.todo',
        {},
    ],
    [
        messages.explainedFileWhat(),
        'What is at the path is not a file: a directory, a link or a submodule.',
        'forge.explained.file.what',
        {},
    ],
    [messages.explainedFileTodo(), 'Name the path of a file.', 'forge.explained.file.todo', {}],
    [
        messages.explainedMissingWhat(),
        "What the write or the listing names is not there: the repository, the branch, the commit, the run, the job, the variable or the pull request, or the project a listing's later page reads.",
        'forge.explained.missing.what',
        {},
    ],
    [
        messages.explainedMissingMeans(),
        'Nothing was written, and a listing cut short is not answered as if it were whole.',
        'forge.explained.missing.means',
        {},
    ],
    [
        messages.explainedMissingTodo(),
        'Make the branch, or name what is there, and read a listing again from its first page.',
        'forge.explained.missing.todo',
        {},
    ],
    [
        messages.explainedDeclinedWhat(),
        'The forge declined to do what was asked.',
        'forge.explained.declined.what',
        {},
    ],
    [messages.explainedDeclinedMeans(), 'Nothing was done.', 'forge.explained.declined.means', {}],
    [
        messages.explainedDeclinedTodo(),
        'Read what the forge said of it, put that right, then ask again.',
        'forge.explained.declined.todo',
        {},
    ],
    [
        messages.explainedUnsupportedWhat(),
        "The forge's API cannot do what was asked.",
        'forge.explained.unsupported.what',
        {},
    ],
    [
        messages.explainedUnsupportedTodo(),
        'Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on GitLab.',
        'forge.explained.unsupported.todo',
        {},
    ],
    [
        messages.explainedTokenWhat(),
        'The forge refuses the token, or what it may do.',
        'forge.explained.token.what',
        {},
    ],
    [
        messages.explainedTokenTodo(),
        'Give a token that may read or write the repository, with the scopes the forge asks for.',
        'forge.explained.token.todo',
        {},
    ],
    [
        messages.explainedLimitedWhat(),
        "The forge's rate limit was reached.",
        'forge.explained.limited.what',
        {},
    ],
    [
        messages.explainedLimitedTodo(),
        'Wait until it resets, then ask again; with a token the limit is higher.',
        'forge.explained.limited.todo',
        {},
    ],
    [
        messages.explainedElsewhereWhat(),
        'The forge led to a page outside the API it was asked of.',
        'forge.explained.elsewhere.what',
        {},
    ],
    [
        messages.explainedElsewhereTodo(),
        'Name the API at the address the forge writes its own links with.',
        'forge.explained.elsewhere.todo',
        {},
    ],
    [
        messages.explainedEventWhat(),
        "The delivery's headers name no event of a forge this reads.",
        'forge.explained.event.what',
        {},
    ],
    [
        messages.explainedEventMeans(),
        'Nothing of the delivery was read.',
        'forge.explained.event.means',
        {},
    ],
    [
        messages.explainedEventTodo(),
        "Send the forge's webhook here with its own headers, and read it as the forge that sends it.",
        'forge.explained.event.todo',
        {},
    ],
    [
        messages.explainedNoTokenWhat(),
        'The forge answered with no token that can be used.',
        'forge.explained.no_token.what',
        {},
    ],
    [
        messages.explainedNoTokenTodo(),
        'Ask for the token again later, and report the forge if it answers the same.',
        'forge.explained.no_token.todo',
        {},
    ],
    [
        messages.explainedUnsignedWhat(),
        "The app's JWT could not be signed.",
        'forge.explained.unsigned.what',
        {},
    ],
    [
        messages.explainedUnsignedTodo(),
        "Give the app's private key, as GitHub wrote it, to a signer that signs RS256 with it, and sign at the time it is now.",
        'forge.explained.unsigned.todo',
        {},
    ],
    [
        messages.explainedUnansweredWhat(),
        'The forge did not answer.',
        'forge.explained.unanswered.what',
        {},
    ],
    [
        messages.explainedUnansweredMeans(),
        'The request may or may not have reached it.',
        'forge.explained.unanswered.means',
        {},
    ],
    [
        messages.explainedUnansweredTodo(),
        'Check that the forge can be reached from here, then try again.',
        'forge.explained.unanswered.todo',
        {},
    ],
    [
        messages.explainedUnreadWhat(),
        "The forge's answer cannot be read.",
        'forge.explained.unread.what',
        {},
    ],
    [
        messages.explainedUnreadTodo(),
        'Try again later, and report the forge if it answers the same.',
        'forge.explained.unread.todo',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
