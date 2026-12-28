import {describe, expect, it} from 'vitest';

import {type FlightId, type GliderId, parseIdParam, SCHEMA_GLIDER_ID} from './ids';
import {tag} from './newtype';

it('parses IDs in API responses', () => {
    expect(SCHEMA_GLIDER_ID.parse(5)).toBe(5);
    expect(SCHEMA_GLIDER_ID.safeParse('5').success).toBe(false);
});

describe('parseIdParam', () => {
    it('parses a valid ID', () => {
        expect(parseIdParam(SCHEMA_GLIDER_ID, '5')).toBe(5);
    });

    it.each(['abc', '1.5', '-1', '0', ''])('responds with 404 to "%s"', (param) => {
        expect(() => parseIdParam(SCHEMA_GLIDER_ID, param)).toThrow(
            expect.objectContaining({status: 404}),
        );
    });
});

// Checked by the compiler: an unused `@ts-expect-error` is an error
it('ID types are distinct, but usable as numbers', () => {
    const gliderId = tag<GliderId>(1);
    const flightId = tag<FlightId>(1);
    const accept = (id: GliderId) => id;

    accept(gliderId);
    // @ts-expect-error -- ID of another entity
    accept(flightId);
    // @ts-expect-error -- Plain number
    accept(1);
    // @ts-expect-error -- Not the underlying type
    tag<GliderId>('1');

    expect(`/gliders/${gliderId}/`).toBe('/gliders/1/');
    expect(gliderId + 1).toBe(2);
});
