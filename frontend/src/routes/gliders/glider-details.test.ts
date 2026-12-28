import {describe, expect, test} from 'vitest';

import type {GliderId} from '#lib/ids.ts';
import {tag} from '#lib/newtype.ts';

import type {Glider} from './api';
import {getTotalUse} from './glider-details';

describe('getTotalUse', () => {
    const glider: Glider = {
        id: tag<GliderId>(1),
        name: 'Advance Alpha 7',
        manufacturer: 'Advance',
        model: 'Alpha 7',
        stats: {flights: 10, seconds: 1800, secondsComplete: true},
    };

    test('is undefined without prior use', () => {
        expect(getTotalUse(glider)).toBeUndefined();
    });

    test('adds prior flights and hours', () => {
        expect(getTotalUse({...glider, priorFlights: 40, priorHours: 25})).toEqual({
            flights: 50,
            seconds: 1800 + 25 * 3600,
        });
    });

    test('counts unknown prior values as zero', () => {
        expect(getTotalUse({...glider, priorFlights: 40})).toEqual({flights: 50, seconds: 1800});
        expect(getTotalUse({...glider, priorHours: 2})).toEqual({flights: 10, seconds: 9000});
    });
});
