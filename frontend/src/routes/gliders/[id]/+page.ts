import {SCHEMA_GLIDER_ID, parseIdParam} from '#lib/ids.ts';

import {loadGliderHistoryData} from './data';

export const prerender = false;

export type Data = Awaited<ReturnType<typeof loadGliderHistoryData>>;

export async function load({fetch, params, url}): Promise<Data> {
    const gliderId = parseIdParam(SCHEMA_GLIDER_ID, params.id);
    return await loadGliderHistoryData(fetch, gliderId, url.pathname);
}
