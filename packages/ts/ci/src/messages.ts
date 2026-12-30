// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The output is a value a step of a CI job hands on, by its name. */
export function outputName(): said.Message {
    return new said.Message('ci.output.name', 'the name is empty, or holds a line break, `=` or `<`');
}

/** The delimiter is a line that ends the value. */
export function outputDelimiter(): said.Message {
    return new said.Message('ci.output.delimiter', 'the delimiter is empty, holds a line break, or is in the name');
}

/** The delimiter is a line that ends the value. */
export function outputDelimiterInValue(): said.Message {
    return new said.Message('ci.output.delimiter_in_value', 'the delimiter is in the value');
}

/** What says that a request was refused. The status is the number a service answers with. */
export function partStatus(what: said.Message, status: number | bigint): said.Message {
    return new said.Message('ci.part.status', `${what.english} with ${status}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('status', said.whole(status)),
    ]);
}

/** What says that a request was refused. The answer is what the service said of it, in its own words. */
export function partSaid(what: said.Message, answer: string): said.Message {
    return new said.Message('ci.part.said', `${what.english}: ${answer}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('answer', said.text(answer)),
    ]);
}

/** What says that an address is refused, and the fault why. */
export function partFault(what: said.Message, fault: said.Message): said.Message {
    return new said.Message('ci.part.fault', `${what.english}: ${fault.english}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** What says that nothing answered a request, and the reason how far it got. */
export function partUnanswered(what: said.Message, reason: said.Message): said.Message {
    return new said.Message('ci.part.unanswered', `${what.english}: ${reason.english}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** What says that an answer is longer than is read. */
export function partLimit(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('ci.part.limit', `${what.english}, which is 1 byte`, given);
    }
    return new said.Message('ci.part.limit', `${what.english}, which is ${most} bytes`, given);
}

/** A CI is a service that runs the jobs of a project. */
export function idTokenNoCi(): said.Message {
    return new said.Message('ci.id_token.no_ci', 'no CI known here runs this job, so it has no ID token');
}

/** The CI is a service that runs jobs, by its name. An ID token is a text a job proves itself by. */
export function idTokenUnsupported(ci: string): said.Message {
    return new said.Message('ci.id_token.unsupported', `${ci} hands a job no ID token in a way read here; name the variable that holds one`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. A service connection is a setting of it. */
export function idTokenUnnamedConnection(ci: string, variable: string): said.Message {
    return new said.Message('ci.id_token.unnamed_connection', `${ci} makes an ID token for a service connection; name it, or run the step in a task that sets ${variable}`, [
        said.publicly('ci', said.text(ci)),
        said.publicly('variable', said.text(variable)),
    ]);
}

/** The CI is a service that runs jobs, by its name. `id_tokens` is a word of the job's configuration, and stays as it is. */
export function idTokenUnnamed(ci: string): said.Message {
    return new said.Message('ci.id_token.unnamed', `${ci} holds an ID token in the variable the job's id_tokens names; name that variable`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. */
export function idTokenNotSet(ci: string): said.Message {
    return new said.Message('ci.id_token.not_set', `${ci} set no variable that holds the ID token`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. The URL and the token are names of environment variables, and `System.AccessToken` is one of a variable of the CI. */
export function idTokenNotMapped(ci: string, url: string, token: string): said.Message {
    return new said.Message('ci.id_token.not_mapped', `${ci} hands this step no ${url} and ${token}; map System.AccessToken into the step's environment`, [
        said.publicly('ci', said.text(ci)),
        said.publicly('url', said.text(url)),
        said.publicly('token', said.text(token)),
    ]);
}

/** The CI is a service that runs jobs, by its name. The URL and the token are names of environment variables, and id-token is a word of the job's configuration. */
export function idTokenNotGranted(ci: string, url: string, token: string): said.Message {
    return new said.Message('ci.id_token.not_granted', `${ci} hands this job no ${url} and ${token}; give the job write access to id-token in its permissions`, [
        said.publicly('ci', said.text(ci)),
        said.publicly('url', said.text(url)),
        said.publicly('token', said.text(token)),
    ]);
}

/** The refusal says why a credential is sent by no request. The CI is a service that runs jobs, by its name. */
export function idTokenBadToken(refusal: said.Message, ci: string): said.Message {
    return new said.Message('ci.id_token.bad_token', `${refusal.english}, so no ID token is asked of ${ci}`, [
        said.publicly('refusal', said.nested(refusal.said)),
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. */
export function idTokenAddress(ci: string): said.Message {
    return new said.Message('ci.id_token.address', `${ci} names an address for ID tokens that is refused`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. */
export function idTokenRefused(ci: string): said.Message {
    return new said.Message('ci.id_token.refused', `${ci} refused the request for an ID token`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. */
export function idTokenTooLong(ci: string): said.Message {
    return new said.Message('ci.id_token.too_long', `${ci} answered the request for an ID token with more than is read`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. */
export function idTokenUnanswered(ci: string): said.Message {
    return new said.Message('ci.id_token.unanswered', `${ci} answered the request for an ID token with no token`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** The CI is a service that runs jobs, by its name. JWT is the format the token is written in. */
export function idTokenUnreadable(ci: string, most: number | bigint): said.Message {
    return new said.Message('ci.id_token.unreadable', `the ID token from ${ci} is no JWT of at most ${most} bytes`, [
        said.publicly('ci', said.text(ci)),
        said.publicly('most', said.whole(most)),
    ]);
}

/** The CI is a service that runs jobs, by its name. The audience is the service a token is made for. */
export function idTokenAudience(ci: string): said.Message {
    return new said.Message('ci.id_token.audience', `the ID token from ${ci} is not meant for the audience asked`, [
        said.publicly('ci', said.text(ci)),
    ]);
}

/** An ID token is a text a job proves itself by. */
export function idTokenUnreachable(): said.Message {
    return new said.Message('ci.id_token.unreachable', 'the request for an ID token went unanswered');
}

/** A step is one command of a job, and its output a value it hands on. */
export function explainedOutputWhat(): said.Sentence {
    return new said.Sentence('ci.explained.output.what', "A step's output could not be written.");
}

/** A step is one command of a job. */
export function explainedOutputMeans(): said.Sentence {
    return new said.Sentence('ci.explained.output.means', 'Nothing was written, so no later step reads it.');
}

/** The output is a value a step hands on, by its name. */
export function explainedOutputName(): said.Sentence {
    return new said.Sentence('ci.explained.output.name', 'Name the output with no line break, `=` or `<` in it.');
}

/** The delimiter is a line that ends the value. The runner is the program that runs a job. */
export function explainedOutputDelimiter(): said.Sentence {
    return new said.Sentence('ci.explained.output.delimiter', "Draw a new delimiter at random, one line long, as the runner's toolkit does.");
}

/** An ID token is a text a job proves itself by. A run is one time a CI runs a project's jobs. */
export function explainedIdTokenWhat(): said.Sentence {
    return new said.Sentence('ci.explained.id_token.what', "The run's ID token could not be had.");
}

/** The token is one a job proves itself by. */
export function explainedIdTokenMeans(): said.Sentence {
    return new said.Sentence('ci.explained.id_token.means', 'Nothing that takes the token is reached without it.');
}

/** A CI is a service that runs the jobs of a project. */
export function explainedIdTokenOtherCi(): said.Sentence {
    return new said.Sentence('ci.explained.id_token.other_ci', 'Run the job on a CI that issues ID tokens, or name the variable that holds one.');
}

/** A CI is a service that runs the jobs of a project. */
export function explainedIdTokenGive(): said.Sentence {
    return new said.Sentence('ci.explained.id_token.give', "Give the job its ID token as its CI's documentation says, and name what the CI leaves to the job.");
}

/** A login is a name and a password before the host of an address. */
export function explainedIdTokenAddress(): said.Sentence {
    return new said.Sentence('ci.explained.id_token.address', "Run the job where the CI's address for ID tokens is https, with no login in it.");
}

/** The audience is the service a token is made for. */
export function explainedIdTokenAudience(): said.Sentence {
    return new said.Sentence('ci.explained.id_token.audience', 'Ask for the audience the token is made for, or have the CI make it for the one asked.');
}

/** A CI is a service that runs the jobs of a project. */
export function explainedIdTokenAgain(): said.Sentence {
    return new said.Sentence('ci.explained.id_token.again', 'Ask again; if the CI answers the same, read what it said.');
}
