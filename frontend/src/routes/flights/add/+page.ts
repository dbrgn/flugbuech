import type {GliderId} from '#lib/ids.ts';
import type {i53} from '#lib/number-types.ts';

import {loadApiGliders, type Glider} from '../../gliders/api';
import {loadApiLocations} from '../../locations/api';
import {loadApiFlights, type FlightLocation} from '../api';

export interface Data {
    /**
     * A sorted array of flight numbers associated with existing flights.
     */
    readonly existingFlightNumbers: i53[];
    /**
     * The user's gliders.
     */
    readonly gliders: Glider[];
    /**
     * The user's last used glider ID.
     */
    readonly lastGliderId?: GliderId;
    /**
     * The user's locations.
     */
    readonly locations: FlightLocation[];
}

export async function load({fetch}): Promise<Data> {
    // TODO: Dedicated endpoint for the values we need
    const flights = await loadApiFlights(fetch, '/flights/add/');
    const gliders = await loadApiGliders(fetch);
    const locations = await loadApiLocations(fetch);
    const existingFlightNumbers = flights.flights
        .map((flight) => flight.number)
        .filter((n): n is i53 => n !== undefined)
        .sort((a, b) => a - b);

    return {
        existingFlightNumbers,
        gliders: gliders.gliders,
        lastGliderId: gliders.lastGliderId,
        locations,
    };
}
