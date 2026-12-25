// The members of an object a reply holds, written where they have something to say.

import { NewValue } from '@nightworksio/lunarlight-json';

import { JUNE_2025, type Revision } from './revision.ts';

/** The members of an object to write, in their order. */
export type Members = (readonly [string, NewValue])[];

/** The member `name` of `text`, where there is one. */
export function said(name: string, text: string | undefined): Members {
    return text === undefined ? [] : [[name, NewValue.string(text)]];
}

/** The `title` member of `title`, where there is one and `revision` has a form for it. */
export function titled(revision: Revision, title: string | undefined): Members {
    return revision >= JUNE_2025 ? said('title', title) : [];
}
