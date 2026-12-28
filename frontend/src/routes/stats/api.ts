import {error} from '@sveltejs/kit';
import {z} from 'zod';

import type {SvelteKitFetch} from '#lib';
import {extractResponseError} from '#lib/api.ts';
import {AuthenticationError, ensureClientOrServerErrorCode} from '#lib/errors.ts';
import {numeric} from '#lib/zod-helpers.ts';

import {SCHEMA_API_LOCATION} from '../locations/api';

const SCHEMA_API_DISTANCE = z.object({
    track: numeric.u53(),
    scored: numeric.u53(),
});

const SCHEMA_API_STATS = z.object({
    launchLocations: z.array(SCHEMA_API_LOCATION),
    landingLocations: z.array(SCHEMA_API_LOCATION),
    yearlyStats: z.record(
        z.coerce.number().pipe(numeric.u53()),
        z.object({
            flightCount: numeric.u53(),
            hikeandflyCount: numeric.u53(),
            flightSeconds: numeric.u53(),
            flightSecondsIncomplete: z.boolean(),
            distance: SCHEMA_API_DISTANCE,
            distanceTrackIncomplete: z.boolean(),
            distanceScoredIncomplete: z.boolean(),
        }),
    ),
    flightCountTotal: numeric.u53(),
    hikeandflyCountTotal: numeric.u53(),
    flightTimeTotal: numeric.u53(),
    flightTimeTotalIncomplete: z.boolean(),
    flightDistanceTotal: SCHEMA_API_DISTANCE,
    flightsWithoutDate: numeric.u53(),
});

export type Stats = z.infer<typeof SCHEMA_API_STATS>;

/**
 * Load stats from API.
 */
export async function loadApiStats(fetch: SvelteKitFetch): Promise<Stats> {
    const res = await fetch('/api/v1/stats');
    switch (res.status) {
        case 200:
            return SCHEMA_API_STATS.parse(await res.json());
        case 401:
            throw AuthenticationError.redirectToLogin(`/stats/`);
        default:
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not fetch stats from API: ${await extractResponseError(res)}`,
            );
    }
}
