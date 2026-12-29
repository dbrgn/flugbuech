import {error} from '@sveltejs/kit';

import {SCHEMA_GLIDER_ID, parseIdParam} from '#lib/ids.ts';

import {loadApiProfile} from '../../../profile/api';
import {loadApiGliders, type Glider} from '../../api';

// Dynamic URL, don't prerender
export const prerender = false;

export interface Data {
    readonly glider: Glider;
    /** Currency to preselect for a new cost */
    readonly defaultCurrency?: string;
}

export async function load({fetch, params, url}): Promise<Data> {
    const id = parseIdParam(SCHEMA_GLIDER_ID, params.id);
    // TODO: Add endpoint to fetch glider by ID
    const [info, {defaultCurrency}] = await Promise.all([
        loadApiGliders(fetch, url.pathname),
        loadApiProfile(fetch, url.pathname),
    ]);
    const glider = info.gliders.filter((g) => g.id === id)[0];
    if (glider === undefined) {
        throw error(404, `Glider with ID ${id} not found`);
    }
    return {glider, defaultCurrency};
}
