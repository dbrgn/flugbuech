import {describe, expect, test} from 'vitest';

import type {GliderEventType} from './api';
import {canSetNextInspection} from './glider-events';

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
