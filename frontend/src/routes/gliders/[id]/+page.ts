import {z} from 'zod';

import {loadGliderHistoryData} from './data';

export const prerender = false;

export type Data = Awaited<ReturnType<typeof loadGliderHistoryData>>;

export async function load({fetch, params, url}): Promise<Data> {
    const gliderId = z.coerce.number().int().parse(params.id);
    return await loadGliderHistoryData(fetch, gliderId, url.pathname);
}
