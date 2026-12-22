// A member of an answer's data read where it is there, for the flows that read what a query answers
// field by field, a field the forge could not answer being `null`.

import { type Json, JsonObject } from '@nightworksio/lunarlight-json';

/** The member `name` of `value`, where it is an object that has one that is not `null`. */
export function memberOf(value: Json | undefined, name: string): Json | undefined {
    return value instanceof JsonObject ? value.member(name) : undefined;
}
