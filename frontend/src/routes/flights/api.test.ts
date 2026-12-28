import {describe, expect, it, vi} from 'vitest';

import {loadApiFlights} from './api';

function mockFetch(json: unknown) {
    return vi.fn(async () => new Response(JSON.stringify(json)));
}

describe('loadApiFlights', () => {
    const FLIGHT = {id: 1, hikeandfly: false, hasIgc: false};

    it('accepts a valid flight', async () => {
        const flight = {
            ...FLIGHT,
            number: -1,
            trackDistance: 12.5,
            xcontestTracktype: 'free_flight',
        };
        const fetch = mockFetch({flights: [flight], locations: {}});
        expect((await loadApiFlights(fetch)).flights).toEqual([flight]);
    });

    it.each([
        ['xcontestTracktype', 'zigzag'],
        ['durationSeconds', -1],
        ['launchAt', 1.5],
    ])('reports the field of an invalid value: %s', async (field, value) => {
        const fetch = mockFetch({flights: [{...FLIGHT, [field]: value}], locations: {}});
        await expect(loadApiFlights(fetch)).rejects.toMatchObject({
            issues: [{path: ['flights', 0, field]}],
        });
    });
});
