// A run, its failed jobs or one job started again, asked of each forge its own way.
import { Api, type HttpRequest, MOST_NUMBER } from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { describe, expect, test } from 'vitest';

import { kindOf } from '../../forge/test/thrown.ts';
import { rerun, rerunFailed, rerunJob } from '../src/index.ts';

/** The URL `request` asks. */
function asked(request: HttpRequest): string {
    return request.url.expose();
}

describe('a run started again', () => {
    test('is asked of each forge its own way', () => {
        const github = Api.github().repository('a/b');
        const gitlab = Api.gitlab().project(7);
        const forgejo = Api.codeberg().repository('a/b');
        expect(asked(rerun(github, 5).start())).toBe(
            'https://api.github.com/repos/a/b/actions/runs/5/rerun',
        );
        expect(asked(rerun(forgejo, 5).start())).toBe(
            'https://codeberg.org/api/v1/repos/a/b/actions/runs/5/rerun',
        );
        expect(asked(rerunFailed(github, 5).start())).toBe(
            'https://api.github.com/repos/a/b/actions/runs/5/rerun-failed-jobs',
        );
        expect(asked(rerunFailed(gitlab, 5).start())).toBe(
            'https://gitlab.com/api/v4/projects/7/pipelines/5/retry',
        );
        expect(asked(rerunJob(github, 9).start())).toBe(
            'https://api.github.com/repos/a/b/actions/jobs/9/rerun',
        );
        expect(asked(rerunJob(gitlab, 9).start())).toBe(
            'https://gitlab.com/api/v4/projects/7/jobs/9/retry',
        );
        expect(asked(rerunJob(forgejo, 9).start())).toBe(
            'https://codeberg.org/api/v1/repos/a/b/actions/jobs/9/rerun',
        );
        const request = rerun(github, 5).start();
        expect([request.method, exposedBody(request)]).toEqual(['POST', undefined]);
        expect(kindOf(() => rerun(gitlab, 5))).toBe('unsupported');
        expect(kindOf(() => rerunFailed(forgejo, 5))).toBe('unsupported');
        for (const past of [
            () => rerun(github, MOST_NUMBER + 1),
            () => rerunFailed(github, -1),
            () => rerunJob(github, 1.5),
        ]) {
            expect(kindOf(past)).toBe('bad_name');
        }
    });
});
