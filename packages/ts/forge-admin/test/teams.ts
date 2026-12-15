// The calls of an owner's teams and their members.

import type { Flow, Repository } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import { fields, number, text } from '../../tools/vectors.ts';
import { Team, teamMembers, teams } from '../src/index.ts';
import { listed, member, named, written } from './shown.ts';

/** A team, as a vector writes one. */
function team(found: Team): unknown {
    return { id: found.id() ?? null, name: found.name(), slug: found.slug() };
}

/** The team `value` writes, as `team` writes one. */
function teamOf(value: unknown): Team {
    const { id, name, slug } = fields(value, ['id', 'name', 'slug']);
    return new Team(
        id === undefined || id === null ? undefined : number(id),
        text(name),
        text(slug),
    );
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    if (name === 'teams') {
        return listed(teams(named(asked, value)), team);
    }
    const {
        organization,
        user,
        team: held,
        inherited,
    } = fields(value, ['organization', 'user', 'team', 'inherited']);
    const owner = named(asked, { organization, user });
    const membership = inherited === true ? 'inherited' : 'direct';
    return listed(teamMembers(owner, teamOf(held), membership), member);
}

/** The calls of teams and their members. */
export const teamCalls: Calls = {
    calls: ['teams', 'team_members'],
    flow,
    written,
};
