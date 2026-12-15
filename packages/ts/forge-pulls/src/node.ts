// The value of a forge's JSON answer the family's readers read, as the core's readers name it.

import type { members } from '@nightworksio/lunarlight-forge/family/read';

/** A value of a forge's JSON answer: what the core's `members` reads an object of. */
export type Node = Parameters<typeof members>[0];
