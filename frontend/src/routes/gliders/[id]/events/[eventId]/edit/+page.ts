import {error} from '@sveltejs/kit';

import {SCHEMA_GLIDER_EVENT_ID, SCHEMA_GLIDER_ID, parseIdParam} from '#lib/ids.ts';

import {loadGliderEventFormData} from '../../../data';

export const prerender = false;

export async function load({fetch, params, url}) {
    const gliderId = parseIdParam(SCHEMA_GLIDER_ID, params.id);
    const eventId = parseIdParam(SCHEMA_GLIDER_EVENT_ID, params.eventId);
    const data = await loadGliderEventFormData(fetch, gliderId, url.pathname);
    const event = data.events.find((candidate) => candidate.id === eventId);
    if (event === undefined) {
        throw error(404, `Glider event with ID ${eventId} not found`);
    }
    return {...data, event};
}

export type Data = Awaited<ReturnType<typeof load>>;
