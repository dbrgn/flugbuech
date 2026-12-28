import {error} from '@sveltejs/kit';
import {z} from 'zod';

import {tag, type WeakOpaque} from '#lib/newtype.ts';
import type {u53} from '#lib/number-types.ts';
import {numeric} from '#lib/zod-helpers.ts';

// ID types of all entities. They can be used as numbers, but neither plain numbers nor IDs of other
// entities are accepted in their place. Outside of tests, IDs are only created by parsing them with
// these schemas.

const SCHEMA_ID = numeric.u53().positive();

export type FlightId = WeakOpaque<u53, {readonly FlightId: unique symbol}>;
export const SCHEMA_FLIGHT_ID = SCHEMA_ID.transform(tag<FlightId>);

export type GliderId = WeakOpaque<u53, {readonly GliderId: unique symbol}>;
export const SCHEMA_GLIDER_ID = SCHEMA_ID.transform(tag<GliderId>);

export type GliderEventId = WeakOpaque<u53, {readonly GliderEventId: unique symbol}>;
export const SCHEMA_GLIDER_EVENT_ID = SCHEMA_ID.transform(tag<GliderEventId>);

export type GliderEventDocumentId = WeakOpaque<
    u53,
    {readonly GliderEventDocumentId: unique symbol}
>;
export const SCHEMA_GLIDER_EVENT_DOCUMENT_ID = SCHEMA_ID.transform(tag<GliderEventDocumentId>);

export type LocationId = WeakOpaque<u53, {readonly LocationId: unique symbol}>;
export const SCHEMA_LOCATION_ID = SCHEMA_ID.transform(tag<LocationId>);

/**
 * Parse an ID in a route parameter. If it's invalid, throw a 404 error, as for an unknown ID.
 */
export function parseIdParam<Id>(schema: z.ZodType<Id, u53>, param: string): Id {
    const result = z.coerce.number().pipe(schema).safeParse(param);
    if (!result.success) {
        throw error(404, `Invalid ID: ${param}`);
    }
    return result.data;
}
