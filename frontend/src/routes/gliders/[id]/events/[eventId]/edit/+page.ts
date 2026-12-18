import {error} from '@sveltejs/kit';
import {z} from 'zod';

import {loadGliderEventFormData} from '../../../data';

export const prerender = false;

export async function load({fetch, params, url}) {
    const gliderId = z.coerce.number().int().parse(params.id);
    const eventId = z.coerce.number().int().parse(params.eventId);
    const data = await loadGliderEventFormData(fetch, gliderId, url.pathname);
    const event = data.events.find((candidate) => candidate.id === eventId);
    if (event === undefined) {
        throw error(404, `Glider event with ID ${eventId} not found`);
    }
    return {...data, event};
}

export type Data = Awaited<ReturnType<typeof load>>;
