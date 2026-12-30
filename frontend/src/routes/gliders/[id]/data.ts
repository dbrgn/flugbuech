import {error} from '@sveltejs/kit';

import type {SvelteKitFetch} from '#lib';
import type {GliderId} from '#lib/ids.ts';

import {loadApiProfile} from '../../profile/api';
import {
    loadApiGliderEvents,
    loadApiGliderFlights,
    loadApiGliders,
    type FlightReference,
    type Glider,
    type GliderEvent,
} from '../api';

export interface GliderHistoryData {
    readonly glider: Glider;
    readonly events: GliderEvent[];
}

export interface GliderEventFormData extends GliderHistoryData {
    /** Flights of this glider, which can be linked to an event */
    readonly flights: FlightReference[];
    /** Currency to preselect for a new cost */
    readonly defaultCurrency?: string;
}

/**
 * Load one glider and its history.
 *
 * If the user is not logged in, redirect to the login page, which returns to {@link currentPath}.
 */
export async function loadGliderHistoryData(
    fetch: SvelteKitFetch,
    gliderId: GliderId,
    currentPath: string,
): Promise<GliderHistoryData> {
    const [gliders, events] = await Promise.all([
        loadApiGliders(fetch, currentPath),
        loadApiGliderEvents(fetch, gliderId, currentPath),
    ]);
    const glider = gliders.gliders.find((candidate) => candidate.id === gliderId);
    if (glider === undefined) {
        throw error(404, `Glider with ID ${gliderId} not found`);
    }
    return {glider, events};
}

/**
 * Load one glider, its history, the flights that can be linked to its events, and the default
 * currency.
 *
 * If the user is not logged in, redirect to the login page, which returns to {@link currentPath}.
 */
export async function loadGliderEventFormData(
    fetch: SvelteKitFetch,
    gliderId: GliderId,
    currentPath: string,
): Promise<GliderEventFormData> {
    const [history, flights, {defaultCurrency}] = await Promise.all([
        loadGliderHistoryData(fetch, gliderId, currentPath),
        loadApiGliderFlights(fetch, gliderId, currentPath),
        loadApiProfile(fetch, currentPath),
    ]);
    return {...history, flights, defaultCurrency};
}
