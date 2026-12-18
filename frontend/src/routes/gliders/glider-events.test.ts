import {describe, expect, test} from 'vitest';

import type {GliderEventType} from './api';
import {
    canSetNextInspection,
    formatLocalDate,
    getCombinedThresholdStatus,
    getDateThresholdStatus,
    getHourThresholdStatus,
    getKnownFlightHours,
} from './glider-events';

const EVENT_TYPES: GliderEventType[] = [
    'official_inspection',
    'professional_inspection',
    'self_inspection',
    'repair',
    'tree_landing',
    'other',
];

describe('canSetNextInspection', () => {
    for (const eventType of EVENT_TYPES) {
        for (const countsForNextInspection of [false, true]) {
            const expected =
                eventType === 'official_inspection' ||
                (eventType === 'professional_inspection' && countsForNextInspection);
            test(`${eventType} with flag ${countsForNextInspection}`, () => {
                expect(canSetNextInspection(eventType, countsForNextInspection)).toBe(expected);
            });
        }
    }
});

describe('formatLocalDate', () => {
    test('uses local calendar components', () => {
        expect(formatLocalDate(new Date(2024, 1, 29, 23, 59))).toBe('2024-02-29');
        expect(formatLocalDate(new Date(2025, 0, 1, 0, 0))).toBe('2025-01-01');
    });
});

describe('getDateThresholdStatus', () => {
    test.each([
        ['2024-05-09', 'overdue'],
        ['2024-05-10', 'due'],
        ['2024-05-11', 'upcoming'],
    ] as const)('due date %s relative to 2024-05-10 is %s', (dueDate, expected) => {
        expect(getDateThresholdStatus(dueDate, '2024-05-10')).toBe(expected);
    });
});

describe('getHourThresholdStatus', () => {
    test.each([
        [359_999, 'upcoming'],
        [360_000, 'due'],
        [360_001, 'overdue'],
    ] as const)('%i seconds at a 100 h threshold is %s', (seconds, expected) => {
        expect(getHourThresholdStatus(100, seconds)).toBe(expected);
    });
});

describe('getKnownFlightHours', () => {
    test('floors to whole hours', () => {
        expect(getKnownFlightHours(359_999)).toBe(99);
        expect(getKnownFlightHours(360_000)).toBe(100);
    });
});

describe('getCombinedThresholdStatus', () => {
    test.each([
        [[], 'upcoming'],
        [['upcoming', 'upcoming'], 'upcoming'],
        [['upcoming', 'due'], 'due'],
        [['due', 'overdue'], 'overdue'],
        [['overdue', 'upcoming'], 'overdue'],
    ] as const)('%j combines to %s', (statuses, expected) => {
        expect(getCombinedThresholdStatus([...statuses])).toBe(expected);
    });
});
