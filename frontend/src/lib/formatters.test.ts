import {describe, it, expect} from 'vitest';

import type {u53} from '#lib/number-types.ts';

import {
    formatCost,
    formatDistance,
    formatDuration,
    formatFileSize,
    formatTimeOfDay,
    formatPercentage,
} from './formatters';

describe('formatDuration', () => {
    const testCases = [
        [0, '00:00'],
        [60 * 7, '00:07'],
        [60 * 59, '00:59'],
        [60 * 60, '01:00'],
        [60 * 61, '01:01'],
        [60 * 642, '10:42'],
        [3600 * 99 + 3599, '99:59'],
        [3600 * 99 + 3600, '100:00'],
    ] as const;

    for (const [seconds, expected] of testCases) {
        it(`formats ${seconds} seconds`, () => {
            expect(formatDuration(seconds)).to.equal(expected);
        });
    }
});

describe('formatTimeOfDay', () => {
    it.each<[string, [u53, u53, u53], string]>([
        ['pads with zeros', [7, 5, 0], '07:05'],
        ['rounds 29 seconds down', [14, 5, 29], '14:05'],
        ['rounds 30 seconds up', [14, 5, 30], '14:06'],
        ['rounds 59 seconds up', [14, 5, 59], '14:06'],
        ['rounds up to the next hour', [14, 59, 30], '15:00'],
        ['stays on the same day', [23, 59, 59], '23:59'],
    ])('%s', (_, hms, expected) => {
        expect(formatTimeOfDay(hms)).toBe(expected);
    });
});

describe('formatDistance', () => {
    const testCases = [
        [0, '0 km'],
        [3, '3 km'],
        [3.1, '3.1 km'],
        [3.45, '3.45 km'],
        [3.4521, '3.45 km'],
    ] as const;

    for (const [km, expected] of testCases) {
        it(`formats ${km} km`, () => {
            expect(formatDistance(km)).to.equal(expected);
        });
    }
});

describe('formatPercentage', () => {
    const testCases = [
        [0, 10, '0%'],
        [1, 3, '33%'],
        [2, 3, '67%'],
        [1, 2, '50%'],
        [10, 10, '100%'],
        [1, 1000, '<1%'],
    ] as const;

    for (const [part, total, expected] of testCases) {
        it(`formats ${part} of ${total}`, () => {
            expect(formatPercentage(part, total)).to.equal(expected);
        });
    }
});

describe('formatFileSize', () => {
    const testCases = [
        [0, '0 B'],
        [500, '500 B'],
        [1023, '1023 B'],
        [1024, '1.0 KiB'],
        [1536, '1.5 KiB'],
        [1024 * 1024, '1.0 MiB'],
        [8 * 1024 * 1024, '8.0 MiB'],
    ] as const;

    for (const [bytes, expected] of testCases) {
        it(`formats ${bytes} bytes`, () => {
            expect(formatFileSize(bytes)).to.equal(expected);
        });
    }
});

describe('formatCost', () => {
    const testCases = [
        [4200, 'CHF', 'en', 'CHF\u00a04,200'],
        [4200, 'CHF', 'de-CH', "CHF\u00a04'200"],
        [4200, 'EUR', 'de', '4.200\u00a0€'],
        [0, 'CHF', 'en', 'CHF\u00a00'],
        // Well-formed, but not an existing currency
        [5, 'XQZ', 'en', 'XQZ\u00a05'],
        // Unknown currency
        [4200, undefined, 'en', '4,200'],
    ] as const;

    for (const [cost, currency, locale, expected] of testCases) {
        it(`formats ${cost} with currency ${currency} in locale ${locale}`, () => {
            expect(formatCost(cost, currency, locale)).to.equal(expected);
        });
    }
});
