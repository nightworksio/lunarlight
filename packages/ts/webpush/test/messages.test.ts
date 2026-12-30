// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.kindEndpoint(3),
        'the endpoint is not an https URL with a host, no login and no fragment, of at most 3 bytes',
        'webpush.kind.endpoint',
        { most: 3 },
    ],
    [
        messages.kindSubscription(3),
        'the subscription is not a JSON object of at most 3 bytes with an endpoint and the keys p256dh and auth as text',
        'webpush.kind.subscription',
        { most: 3 },
    ],
    [
        messages.kindService(),
        'the endpoint is not at a push service a browser subscribes through',
        'webpush.kind.service',
        {},
    ],
    [messages.kindKeys(), "the browser's p256dh or auth cannot be read", 'webpush.kind.keys', {}],
    [
        messages.kindTopic(3),
        'a topic is 1 to 3 letters, digits, - and _',
        'webpush.kind.topic',
        { most: 3 },
    ],
    [
        messages.kindTtl(3),
        'a push service keeps a message for at most 3 seconds',
        'webpush.kind.ttl',
        { most: 3 },
    ],
    [
        messages.kindTooLong(3),
        'the payload and its padding are longer than the 3 bytes a push message holds',
        'webpush.kind.too_long',
        { most: 3 },
    ],
    [
        messages.kindLifetime(),
        'a VAPID token is good for at least a second and at most 24 hours',
        'webpush.kind.lifetime',
        {},
    ],
    [
        messages.kindSealing(),
        'the payload could not be sealed for the browser',
        'webpush.kind.sealing',
        {},
    ],
    [
        messages.kindSigning(),
        'the VAPID token could not be signed with the key',
        'webpush.kind.signing',
        {},
    ],
    [
        messages.because(within, within),
        'within: within',
        'webpush.because',
        {
            what: { id: 'acme.within', arguments: {} },
            reason: { id: 'acme.within', arguments: {} },
        },
    ],
    [
        messages.explainedUnsent(),
        'Nothing was sent to the push service.',
        'webpush.explained.unsent',
        {},
    ],
    [
        messages.explainedEndpointWhat(),
        "The subscription's endpoint is not a push service's URL.",
        'webpush.explained.endpoint.what',
        {},
    ],
    [
        messages.explainedEndpointTodo(),
        "Drop the subscription, and ask the browser to subscribe again: a push service's endpoint is an https URL with a host and no login.",
        'webpush.explained.endpoint.todo',
        {},
    ],
    [
        messages.explainedServiceWhat(),
        "The subscription's endpoint is not at a push service that is known.",
        'webpush.explained.service.what',
        {},
    ],
    [
        messages.explainedServiceTodo(),
        "Drop the subscription: a browser subscribes through Google's, Mozilla's, Microsoft's or Apple's push service, and an endpoint elsewhere was not written by one.",
        'webpush.explained.service.todo',
        {},
    ],
    [
        messages.explainedSubscriptionWhat(),
        'The subscription is not one a browser writes.',
        'webpush.explained.subscription.what',
        {},
    ],
    [
        messages.explainedSubscriptionTodo(),
        "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh and auth.",
        'webpush.explained.subscription.todo',
        {},
    ],
    [
        messages.explainedKeysWhat(),
        "The subscription's keys cannot be read.",
        'webpush.explained.keys.what',
        {},
    ],
    [
        messages.explainedKeysTodo(),
        'Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as it wrote them, in base64url.',
        'webpush.explained.keys.todo',
        {},
    ],
    [
        messages.explainedTopicWhat(),
        'The topic is not one a push service takes.',
        'webpush.explained.topic.what',
        {},
    ],
    [
        messages.explainedTopicTodo(),
        'Name the topic with 1 to 32 letters, digits, - and _.',
        'webpush.explained.topic.todo',
        {},
    ],
    [
        messages.explainedTtlWhat(),
        'The message is asked to be kept longer than a push service reads.',
        'webpush.explained.ttl.what',
        {},
    ],
    [
        messages.explainedTtlTodo(),
        'Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most whatever it is asked.',
        'webpush.explained.ttl.todo',
        {},
    ],
    [
        messages.explainedTooLongWhat(),
        'The message is too long for one push.',
        'webpush.explained.too_long.what',
        {},
    ],
    [
        messages.explainedTooLongTodo(),
        'Send less in the message, or less padding, and have the service worker fetch the rest when it arrives.',
        'webpush.explained.too_long.todo',
        {},
    ],
    [
        messages.explainedLifetimeWhat(),
        'The VAPID token would not last as long as a push service allows.',
        'webpush.explained.lifetime.what',
        {},
    ],
    [
        messages.explainedLifetimeTodo(),
        'Have each token last at least a second and at most 24 hours; 12 hours is usual.',
        'webpush.explained.lifetime.todo',
        {},
    ],
    [
        messages.explainedSealingWhat(),
        'The message could not be sealed for the browser.',
        'webpush.explained.sealing.what',
        {},
    ],
    [
        messages.explainedSealingTodo(),
        'Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send from a host that has a source of random bytes.',
        'webpush.explained.sealing.todo',
        {},
    ],
    [
        messages.explainedSigningWhat(),
        "The VAPID token could not be signed with the application server's key.",
        'webpush.explained.signing.what',
        {},
    ],
    [
        messages.explainedSigningTodo(),
        'Give the key with its own public half, as the Web Push library that made it wrote the pair.',
        'webpush.explained.signing.todo',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
