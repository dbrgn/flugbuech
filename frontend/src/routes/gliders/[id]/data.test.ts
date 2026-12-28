import {isRedirect} from '@sveltejs/kit';
import {describe, expect, test} from 'vitest';

import type {GliderId} from '#lib/ids.ts';
import {tag} from '#lib/newtype.ts';

import {loadGliderEventFormData} from './data';

describe('loadGliderEventFormData', () => {
    test('redirects to the login page, which returns to the current page', async () => {
        const fetch = (): Promise<Response> => Promise.resolve(new Response(null, {status: 401}));
        const result = await loadGliderEventFormData(
            fetch,
            tag<GliderId>(1),
            '/gliders/1/events/9/edit/',
        ).catch((error: unknown) => error);
        expect(isRedirect(result)).toBe(true);
        expect(isRedirect(result) && result.location).toBe(
            '/auth/login/?redirect=/gliders/1/events/9/edit/',
        );
    });
});
