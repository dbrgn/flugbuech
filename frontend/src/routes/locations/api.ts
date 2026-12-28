import {error} from '@sveltejs/kit';
import {z} from 'zod';

import type {SvelteKitFetch} from '#lib';
import {extractResponseError} from '#lib/api.ts';
import {AuthenticationError, ensureClientOrServerErrorCode} from '#lib/errors.ts';
import {SCHEMA_LOCATION_ID, type LocationId} from '#lib/ids.ts';
import {numeric} from '#lib/zod-helpers.ts';

export const SCHEMA_API_LOCATION = z.object({
    id: SCHEMA_LOCATION_ID,
    name: z.string(),
    countryCode: z.string(),
    elevation: numeric.i53(),
    coordinates: z
        .object({
            lon: numeric.f64(),
            lat: numeric.f64(),
        })
        .optional(),
    flightCount: numeric.u53(),
});

export type Location = z.infer<typeof SCHEMA_API_LOCATION>;

const SCHEMA_API_LOCATIONS_RESPONSE = z.object({
    locations: z.array(SCHEMA_API_LOCATION),
});

/**
 * Load locations from API.
 */
export async function loadApiLocations(fetch: SvelteKitFetch): Promise<Location[]> {
    const res = await fetch('/api/v1/locations');
    switch (res.status) {
        case 200: {
            const response = SCHEMA_API_LOCATIONS_RESPONSE.parse(await res.json());
            return response.locations.sort((a, b) => a.name.localeCompare(b.name));
        }
        case 401:
            throw AuthenticationError.redirectToLogin(`/locations/`);
        default: {
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not fetch locations from API: ${await extractResponseError(res)}`,
            );
        }
    }
}

/**
 * Load location from API.
 */
export async function loadApiLocation(fetch: SvelteKitFetch, id: LocationId): Promise<Location> {
    const res = await fetch(`/api/v1/locations/${id}`);
    switch (res.status) {
        case 200:
            return SCHEMA_API_LOCATION.parse(await res.json());
        case 401:
            throw AuthenticationError.redirectToLogin(`/locations/${id}`);
        case 403:
            return error(403, `This is not your location, viewing not allowed`);
        case 404:
            return error(404, `Location with ID ${id} not found`);
        default:
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not fetch location from API: ${await extractResponseError(res)}`,
            );
    }
}
