import {z} from 'zod';

import type {u53} from '#lib/number-types.ts';
import {numeric} from '#lib/zod-helpers.ts';

export interface GlobalStats {
    /**
     * Number of registered users.
     */
    readonly userCount: u53;
    /**
     * Number of registered gliders.
     */
    readonly gliderCount: u53;
    /**
     * Total flights in database.
     */
    readonly flightCount: u53;
}

const SCHEMA_API_STATS = z.object({
    user_count: numeric.u53(),
    glider_count: numeric.u53(),
    flight_count: numeric.u53(),
});

/**
 * Load global stats from API.
 */
export async function _loadApiStats(): Promise<GlobalStats> {
    const res = await fetch('/api/v1/global-stats');
    if (res.status !== 200) {
        // TODO: Better error handling
        throw new Error(`Could not reach API: HTTP ${res.status}`);
    }
    const parsed = SCHEMA_API_STATS.parse(await res.json());
    return {
        userCount: parsed.user_count,
        gliderCount: parsed.glider_count,
        flightCount: parsed.flight_count,
    };
}
