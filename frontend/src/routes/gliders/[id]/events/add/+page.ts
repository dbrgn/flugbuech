import {z} from 'zod';

import {loadGliderEventFormData} from '../../data';

export const prerender = false;

export type Data = Awaited<ReturnType<typeof loadGliderEventFormData>>;

export async function load({fetch, params, url}): Promise<Data> {
    const gliderId = z.coerce.number().int().parse(params.id);
    return await loadGliderEventFormData(fetch, gliderId, url.pathname);
}
