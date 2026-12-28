import type {LocationId} from '#lib/ids.ts';

import {loadApiFlights, type FlightListItem, type FlightLocation} from './api';

export interface Data {
    readonly flights: FlightListItem[];
    readonly locations: Record<LocationId, FlightLocation>;
}

export async function load({fetch}): Promise<Data> {
    return await loadApiFlights(fetch);
}
