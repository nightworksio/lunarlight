// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** It is said of what a forge was asked, or what it answered. */
export function reasonBadUrl(): said.Message {
    return new said.Message('forge.reason.bad_url', 'the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonBadRepository(): said.Message {
    return new said.Message('forge.reason.bad_repository', "the repository's path is not the names its forge takes, joined by `/`");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonBadName(): said.Message {
    return new said.Message('forge.reason.bad_name', 'the tag, branch, commit, marker or number names nothing a forge is asked for');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonBadPath(): said.Message {
    return new said.Message('forge.reason.bad_path', 'the path is not names joined by `/`, none of them empty');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonEmpty(): said.Message {
    return new said.Message('forge.reason.empty', "the title, the comment, the message, the branch, the change, the app's issuer or the batch is empty");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonTooMany(): said.Message {
    return new said.Message('forge.reason.too_many', 'the change names more files than one commit takes, or one twice, or the batch asks more than one query takes');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonUnsupported(): said.Message {
    return new said.Message('forge.reason.unsupported', "the forge's API cannot do what was asked");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonMalformed(): said.Message {
    return new said.Message('forge.reason.malformed', "the forge's answer is not the JSON it should be");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonTooLong(): said.Message {
    return new said.Message('forge.reason.too_long', "the forge's answer is longer than is read");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonBadLink(): said.Message {
    return new said.Message('forge.reason.bad_link', "the listing's links are not written as RFC 8288 says");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonElsewhere(): said.Message {
    return new said.Message('forge.reason.elsewhere', "the listing's next page is outside the API it was asked of");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonUnauthorized(): said.Message {
    return new said.Message('forge.reason.unauthorized', 'the forge asks for a token that was not given or was refused');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonForbidden(): said.Message {
    return new said.Message('forge.reason.forbidden', 'the token may not do what was asked');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonRateLimited(): said.Message {
    return new said.Message('forge.reason.rate_limited', "the forge's rate limit was reached");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonNotAFile(): said.Message {
    return new said.Message('forge.reason.not_a_file', 'what is at the path is not a file');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonConflict(): said.Message {
    return new said.Message('forge.reason.conflict', 'the branch holds other than the write expected');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonMissing(): said.Message {
    return new said.Message('forge.reason.missing', 'what the write or the listing names is not there');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonNotAnEvent(): said.Message {
    return new said.Message('forge.reason.not_an_event', "the delivery's headers name no forge's event");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonNoToken(): said.Message {
    return new said.Message('forge.reason.no_token', 'the forge answered with no token that can be used');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonUnsigned(): said.Message {
    return new said.Message('forge.reason.unsigned', "the app's JWT could not be signed");
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonDeclined(): said.Message {
    return new said.Message('forge.reason.declined', 'the forge declined to do what was asked');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonAnswered(): said.Message {
    return new said.Message('forge.reason.answered', 'the forge answered with a status that is no answer to what was asked');
}

/** It is said of what a forge was asked, or what it answered. */
export function reasonUnanswered(): said.Message {
    return new said.Message('forge.reason.unanswered', 'nothing answered');
}

/** What is one of the messages under `reason`. The member is the name of the part of the answer that did not read, as the forge writes it. */
export function partDetail(what: said.Message, member: string): said.Message {
    return new said.Message('forge.part.detail', `${what.english}: \`${member}\` did not read`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('member', said.text(member)),
    ]);
}

/** What is one of the messages under `reason`, or one around it. The origin is the scheme, host and port the listing led to. */
export function partOrigin(what: said.Message, origin: string): said.Message {
    return new said.Message('forge.part.origin', `${what.english} at ${origin}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('origin', said.text(origin)),
    ]);
}

/** What is one of the messages under `reason`, or one around it. It is the rate limit, and the seconds how long until it resets. */
export function partReset(what: said.Message, seconds: number | bigint): said.Message {
    return new said.Message('forge.part.reset', `${what.english}; it resets in ${seconds}s`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('seconds', said.whole(seconds)),
    ]);
}

/** What is one of the messages under `reason`, or one around it. What was said is the forge's own reason, in its own words. */
export function partSaid(what: said.Message, said_: string): said.Message {
    return new said.Message('forge.part.said', `${what.english}: ${said_}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('said', said.text(said_)),
    ]);
}

/** What is one of the messages under `reason`. A forge is a service that holds repositories. */
export function unansweredUnsendable(what: said.Message): said.Message {
    return new said.Message('forge.unanswered.unsendable', `${what.english}: the forge cannot be sent as it is written`, [
        said.publicly('what', said.nested(what.said)),
    ]);
}

/** What is one of the messages under `reason`. A rule of the program's own keeps the forge from being asked. */
export function unansweredRefused(what: said.Message): said.Message {
    return new said.Message('forge.unanswered.refused', `${what.english}: the forge may not be reached`, [
        said.publicly('what', said.nested(what.said)),
    ]);
}

/** What is one of the messages under `reason`. */
export function unansweredUnconnected(what: said.Message): said.Message {
    return new said.Message('forge.unanswered.unconnected', `${what.english}: the forge could not be reached`, [
        said.publicly('what', said.nested(what.said)),
    ]);
}

/** What is one of the messages under `reason`. It is the connection that broke off. */
export function unansweredBroken(what: said.Message): said.Message {
    return new said.Message('forge.unanswered.broken', `${what.english}: the forge broke off before it answered`, [
        said.publicly('what', said.nested(what.said)),
    ]);
}

/** What is one of the messages under `reason`. */
export function unansweredTimedOut(what: said.Message): said.Message {
    return new said.Message('forge.unanswered.timed_out', `${what.english}: the forge did not answer in time`, [
        said.publicly('what', said.nested(what.said)),
    ]);
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedUnasked(): said.Sentence {
    return new said.Sentence('forge.explained.unasked', 'Nothing was asked of the forge.');
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedRefused(): said.Sentence {
    return new said.Sentence('forge.explained.refused', 'Nothing the forge answered was used.');
}

/** It is said of a write to a repository. */
export function explainedUnwritten(): said.Sentence {
    return new said.Sentence('forge.explained.unwritten', 'Nothing was written.');
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedWrittenWhat(): said.Sentence {
    return new said.Sentence('forge.explained.written.what', 'The forge, the repository or what was asked of it is not written as the forge reads it.');
}

/** owner/name is how a repository's path is written, and GitLab a forge; both stay as they are. */
export function explainedWrittenTodo(): said.Sentence {
    return new said.Sentence('forge.explained.written.todo', "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, give each title, branch, tag, message and app's issuer, and each file by its path, once.");
}

/** A write to a branch expects what it holds. */
export function explainedConflictWhat(): said.Sentence {
    return new said.Sentence('forge.explained.conflict.what', 'The branch holds other than the write expected.');
}

/** A write to a branch expects what it holds. */
export function explainedConflictTodo(): said.Sentence {
    return new said.Sentence('forge.explained.conflict.todo', 'Read what the branch holds now, then write again against it.');
}

/** A submodule is a repository within another. */
export function explainedFileWhat(): said.Sentence {
    return new said.Sentence('forge.explained.file.what', 'What is at the path is not a file: a directory, a link or a submodule.');
}

/** The path is the one in the repository. */
export function explainedFileTodo(): said.Sentence {
    return new said.Sentence('forge.explained.file.todo', 'Name the path of a file.');
}

/** A listing is read page by page. */
export function explainedMissingWhat(): said.Sentence {
    return new said.Sentence('forge.explained.missing.what', "What the write or the listing names is not there: the repository, the branch, the commit, the run, the job, the variable or the pull request, or the project a listing's later page reads.");
}

/** A listing is read page by page. */
export function explainedMissingMeans(): said.Sentence {
    return new said.Sentence('forge.explained.missing.means', 'Nothing was written, and a listing cut short is not answered as if it were whole.');
}

/** A listing is read page by page. */
export function explainedMissingTodo(): said.Sentence {
    return new said.Sentence('forge.explained.missing.todo', 'Make the branch, or name what is there, and read a listing again from its first page.');
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedDeclinedWhat(): said.Sentence {
    return new said.Sentence('forge.explained.declined.what', 'The forge declined to do what was asked.');
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedDeclinedMeans(): said.Sentence {
    return new said.Sentence('forge.explained.declined.means', 'Nothing was done.');
}

/** What the forge said is in the error. */
export function explainedDeclinedTodo(): said.Sentence {
    return new said.Sentence('forge.explained.declined.todo', 'Read what the forge said of it, put that right, then ask again.');
}

/** The API is the forge's. */
export function explainedUnsupportedWhat(): said.Sentence {
    return new said.Sentence('forge.explained.unsupported.what', "The forge's API cannot do what was asked.");
}

/** Forgejo and GitLab are forges, and their names stay as they are. */
export function explainedUnsupportedTodo(): said.Sentence {
    return new said.Sentence('forge.explained.unsupported.todo', 'Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on GitLab.');
}

/** A token is what a forge is asked with. */
export function explainedTokenWhat(): said.Sentence {
    return new said.Sentence('forge.explained.token.what', 'The forge refuses the token, or what it may do.');
}

/** Scopes are what a token may do. */
export function explainedTokenTodo(): said.Sentence {
    return new said.Sentence('forge.explained.token.todo', 'Give a token that may read or write the repository, with the scopes the forge asks for.');
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedLimitedWhat(): said.Sentence {
    return new said.Sentence('forge.explained.limited.what', "The forge's rate limit was reached.");
}

/** The rate limit resets after a while. */
export function explainedLimitedTodo(): said.Sentence {
    return new said.Sentence('forge.explained.limited.todo', 'Wait until it resets, then ask again; with a token the limit is higher.');
}

/** A listing's pages are linked by the forge. */
export function explainedElsewhereWhat(): said.Sentence {
    return new said.Sentence('forge.explained.elsewhere.what', 'The forge led to a page outside the API it was asked of.');
}

/** A listing's pages are linked by the forge. */
export function explainedElsewhereTodo(): said.Sentence {
    return new said.Sentence('forge.explained.elsewhere.todo', 'Name the API at the address the forge writes its own links with.');
}

/** A delivery is what a forge's webhook sends. */
export function explainedEventWhat(): said.Sentence {
    return new said.Sentence('forge.explained.event.what', "The delivery's headers name no event of a forge this reads.");
}

/** A delivery is what a forge's webhook sends. */
export function explainedEventMeans(): said.Sentence {
    return new said.Sentence('forge.explained.event.means', 'Nothing of the delivery was read.');
}

/** A webhook is how a forge sends its events. */
export function explainedEventTodo(): said.Sentence {
    return new said.Sentence('forge.explained.event.todo', "Send the forge's webhook here with its own headers, and read it as the forge that sends it.");
}

/** A token is what a forge is asked with. */
export function explainedNoTokenWhat(): said.Sentence {
    return new said.Sentence('forge.explained.no_token.what', 'The forge answered with no token that can be used.');
}

/** To report it is to tell whoever runs the forge. */
export function explainedNoTokenTodo(): said.Sentence {
    return new said.Sentence('forge.explained.no_token.todo', 'Ask for the token again later, and report the forge if it answers the same.');
}

/** A JWT is the token an app signs to be given another. */
export function explainedUnsignedWhat(): said.Sentence {
    return new said.Sentence('forge.explained.unsigned.what', "The app's JWT could not be signed.");
}

/** RS256 is a way to sign, and GitHub a forge; both stay as they are. */
export function explainedUnsignedTodo(): said.Sentence {
    return new said.Sentence('forge.explained.unsigned.todo', "Give the app's private key, as GitHub wrote it, to a signer that signs RS256 with it, and sign at the time it is now.");
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedUnansweredWhat(): said.Sentence {
    return new said.Sentence('forge.explained.unanswered.what', 'The forge did not answer.');
}

/** The request is the one sent to the forge. */
export function explainedUnansweredMeans(): said.Sentence {
    return new said.Sentence('forge.explained.unanswered.means', 'The request may or may not have reached it.');
}

/** Here is where the request is sent from. */
export function explainedUnansweredTodo(): said.Sentence {
    return new said.Sentence('forge.explained.unanswered.todo', 'Check that the forge can be reached from here, then try again.');
}

/** A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo. */
export function explainedUnreadWhat(): said.Sentence {
    return new said.Sentence('forge.explained.unread.what', "The forge's answer cannot be read.");
}

/** To report it is to tell whoever runs the forge. */
export function explainedUnreadTodo(): said.Sentence {
    return new said.Sentence('forge.explained.unread.todo', 'Try again later, and report the forge if it answers the same.');
}
