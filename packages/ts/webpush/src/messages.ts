// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The endpoint is the address at a push service a message for one browser is sent to. */
export function kindEndpoint(most: number | bigint): said.Message {
    return new said.Message('webpush.kind.endpoint', `the endpoint is not an https URL with a host, no login and no fragment, of at most ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The endpoint is the address at a push service a message for one browser is sent to. A browser subscribes through the push service of whoever made it. */
export function kindService(): said.Message {
    return new said.Message('webpush.kind.service', 'the endpoint is not at a push service a browser subscribes through');
}

/** A subscription is what a browser gave a site to push to it. `p256dh` and `auth` are names in it and stay as they are. */
export function kindSubscription(most: number | bigint): said.Message {
    return new said.Message('webpush.kind.subscription', `the subscription is not a JSON object of at most ${most} bytes with an endpoint and the keys p256dh and auth as text`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** `p256dh` and `auth` are the names of two keys a browser gave a site to push to it, and stay as they are. */
export function kindKeys(): said.Message {
    return new said.Message('webpush.kind.keys', "the browser's p256dh or auth cannot be read");
}

/** A topic is a name for a message, so that a newer one of the same name takes its place. */
export function kindTopic(most: number | bigint): said.Message {
    return new said.Message('webpush.kind.topic', `a topic is 1 to ${most} letters, digits, - and _`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** A push service keeps a message for a browser that is not there. */
export function kindTtl(most: number | bigint): said.Message {
    return new said.Message('webpush.kind.ttl', `a push service keeps a message for at most ${most} seconds`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** The payload is what a message says, and its padding what is added to hide how long that is. */
export function kindTooLong(most: number | bigint): said.Message {
    return new said.Message('webpush.kind.too_long', `the payload and its padding are longer than the ${most} bytes a push message holds`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/** VAPID is the way a site says to a push service who it is, by a token it signs. */
export function kindLifetime(): said.Message {
    return new said.Message('webpush.kind.lifetime', 'a VAPID token is good for at least a second and at most 24 hours');
}

/** The payload is what a message says. To seal it is to encrypt it, so that the browser alone reads it. */
export function kindSealing(): said.Message {
    return new said.Message('webpush.kind.sealing', 'the payload could not be sealed for the browser');
}

/** VAPID is the way a site says to a push service who it is, by a token it signs. */
export function kindSigning(): said.Message {
    return new said.Message('webpush.kind.signing', 'the VAPID token could not be signed with the key');
}

/** What is one of the messages under `kind`. The reason is a message of its own, which says why a key was refused. */
export function because(what: said.Message, reason: said.Message): said.Message {
    return new said.Message('webpush.because', `${what.english}: ${reason.english}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/** A push service sends a site's messages on to a browser. */
export function explainedUnsent(): said.Sentence {
    return new said.Sentence('webpush.explained.unsent', 'Nothing was sent to the push service.');
}

/** The endpoint is the address at a push service a message for one browser is sent to. */
export function explainedEndpointWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.endpoint.what', "The subscription's endpoint is not a push service's URL.");
}

/** A subscription is what a browser gave a site to push to it, and the endpoint the address in it. */
export function explainedEndpointTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.endpoint.todo', "Drop the subscription, and ask the browser to subscribe again: a push service's endpoint is an https URL with a host and no login.");
}

/** The endpoint is the address at a push service a message for one browser is sent to. */
export function explainedServiceWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.service.what', "The subscription's endpoint is not at a push service that is known.");
}

/** A subscription is what a browser gave a site to push to it. Google, Mozilla, Microsoft and Apple make browsers, and each runs a push service. */
export function explainedServiceTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.service.todo', "Drop the subscription: a browser subscribes through Google's, Mozilla's, Microsoft's or Apple's push service, and an endpoint elsewhere was not written by one.");
}

/** A subscription is what a browser gave a site to push to it. */
export function explainedSubscriptionWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.subscription.what', 'The subscription is not one a browser writes.');
}

/** `PushSubscription.toJSON()` is what a page calls for the subscription of a browser. That and `p256dh` and `auth` stay as they are. */
export function explainedSubscriptionTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.subscription.todo', "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh and auth.");
}

/** A subscription is what a browser gave a site to push to it. */
export function explainedKeysWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.keys.what', "The subscription's keys cannot be read.");
}

/** A subscription is what a browser gave a site to push to it. `p256dh` and `auth` are names in it, and base64url a way to write bytes as text. */
export function explainedKeysTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.keys.todo', 'Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as it wrote them, in base64url.');
}

/** A topic is a name for a message, so that a newer one of the same name takes its place. */
export function explainedTopicWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.topic.what', 'The topic is not one a push service takes.');
}

/** A topic is a name for a message, so that a newer one of the same name takes its place. */
export function explainedTopicTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.topic.todo', 'Name the topic with 1 to 32 letters, digits, - and _.');
}

/** A push service keeps a message for a browser that is not there. */
export function explainedTtlWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.ttl.what', 'The message is asked to be kept longer than a push service reads.');
}

/** TTL is the name of the header that says how long a message is kept, and stays as it is. */
export function explainedTtlTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.ttl.todo', 'Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most whatever it is asked.');
}

/** A push is a message sent to a browser. */
export function explainedTooLongWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.too_long.what', 'The message is too long for one push.');
}

/** Padding is what is added to a message to hide how long it is. A service worker is the part of a site a browser runs when a message arrives. */
export function explainedTooLongTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.too_long.todo', 'Send less in the message, or less padding, and have the service worker fetch the rest when it arrives.');
}

/** VAPID is the way a site says to a push service who it is, by a token it signs. */
export function explainedLifetimeWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.lifetime.what', 'The VAPID token would not last as long as a push service allows.');
}

/** It is said of the tokens a site says to a push service by who it is. */
export function explainedLifetimeTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.lifetime.todo', 'Have each token last at least a second and at most 24 hours; 12 hours is usual.');
}

/** To seal a message is to encrypt it, so that the browser alone reads it. */
export function explainedSealingWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.sealing.what', 'The message could not be sealed for the browser.');
}

/** A subscription is what a browser gave a site to push to it, and a host the machine or the platform the program runs on. */
export function explainedSealingTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.sealing.todo', 'Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send from a host that has a source of random bytes.');
}

/** VAPID is the way a site says to a push service who it is, by a token it signs. The application server is the site's. */
export function explainedSigningWhat(): said.Sentence {
    return new said.Sentence('webpush.explained.signing.what', "The VAPID token could not be signed with the application server's key.");
}

/** A key is a pair of a private and a public half, and Web Push the name of the standard. */
export function explainedSigningTodo(): said.Sentence {
    return new said.Sentence('webpush.explained.signing.todo', 'Give the key with its own public half, as the Web Push library that made it wrote the pair.');
}
