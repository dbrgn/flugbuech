import {SCHEMA_LOCATION_ID, parseIdParam} from '#lib/ids.ts';

import {loadApiLocation, type Location} from '../../api';

// Dynamic URL, don't prerender
export const prerender = false;

export interface Data {
    readonly location: Location;
}

export async function load({fetch, params}): Promise<Data> {
    const id = parseIdParam(SCHEMA_LOCATION_ID, params.id);
    const location = await loadApiLocation(fetch, id);
    return {location};
}
