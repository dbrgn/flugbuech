import type {u53} from '#lib/number-types.ts';

import {loadApiFlights, type FlightListItem, type FlightLocation} from './api';

export interface Data {
    readonly flights: FlightListItem[];
    readonly locations: Record<u53, FlightLocation>;
}

export async function load({fetch}): Promise<Data> {
    return await loadApiFlights(fetch);
}
