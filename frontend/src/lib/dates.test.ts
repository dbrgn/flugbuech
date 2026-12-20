import {get} from 'svelte/store';
import {describe, expect, test, vi} from 'vitest';

import {formatLocalDate, getDaysBetween, getRelativeDate, today} from './dates';

describe('formatLocalDate', () => {
    test('uses local calendar components', () => {
        expect(formatLocalDate(new Date(2024, 1, 29, 23, 59))).toBe('2024-02-29');
        expect(formatLocalDate(new Date(2025, 0, 1, 0, 0))).toBe('2025-01-01');
    });
});

describe('getDaysBetween', () => {
    test.each([
        ['2024-02-28', '2024-03-01', 2],
        ['2024-03-01', '2024-02-28', -2],
        ['2024-05-10', '2024-05-10', 0],
        ['2024-01-01', '2025-01-01', 366],
    ] as const)('from %s to %s is %i days', (from, to, expected) => {
        expect(getDaysBetween(from, to)).toBe(expected);
    });
});

describe('getRelativeDate', () => {
    test.each([
        ['2024-05-10', 'days', 0],
        ['2024-05-11', 'days', 1],
        ['2024-05-09', 'days', 1],
        ['2024-06-09', 'days', 30],
        ['2024-06-10', 'months', 1],
        ['2024-03-10', 'months', 2],
        ['2025-10-09', 'months', 16],
        ['2025-10-10', 'months', 17],
        ['2026-05-09', 'months', 23],
        ['2026-05-10', 'years', 2],
        ['2021-05-10', 'years', 3],
    ] as const)('%s relative to 2024-05-10 is %s %i', (date, unit, count) => {
        expect(getRelativeDate(date, '2024-05-10')).toEqual({unit, count});
    });

    test('counts calendar days across leap days without UTC parsing', () => {
        expect(getRelativeDate('2024-03-01', '2024-02-28')).toEqual({unit: 'days', count: 2});
    });
});

describe('today', () => {
    test('is current when subscribed again later', () => {
        vi.useFakeTimers();
        try {
            vi.setSystemTime(new Date(2026, 11, 18, 12, 0));
            expect(get(today)).toBe('2026-12-18');
            // Nobody is subscribed in the meantime, so no interval updates the store
            vi.setSystemTime(new Date(2026, 11, 19, 12, 0));
            expect(get(today)).toBe('2026-12-19');
        } finally {
            vi.useRealTimers();
        }
    });
});
