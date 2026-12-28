import {describe, expect, test} from 'vitest';

import type {GliderEventId, GliderId} from '#lib/ids.ts';
import {tag} from '#lib/newtype.ts';
import type {u53} from '#lib/number-types.ts';

import type {Glider, GliderEvent, GliderEventType} from './api';
import {
    getTimeProgress,
    canHavePerformerAndCost,
    canLinkFlight,
    canSetNextInspection,
    checkDocumentFiles,
    DOCUMENT_ACCEPT,
    documentContentTypeOfFile,
    documentIcon,
    MAX_DOCUMENT_BYTES,
    getCombinedThresholdStatus,
    getDateThresholdStatus,
    getHourThresholdStatus,
    getHoursProgress,
    getGliderTimeline,
} from './glider-events';

const EVENT_TYPES: GliderEventType[] = [
    'official_inspection',
    'professional_inspection',
    'self_inspection',
    'repair',
    'tree_landing',
    'other_incident',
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

describe('getHoursProgress', () => {
    test.each([
        [100, 359_999, {kind: 'left', hours: 1}],
        [100, 360_000, {kind: 'reached'}],
        [100, 360_001, {kind: 'reached'}],
        [100, 363_600, {kind: 'over', hours: 1}],
        [150, 126 * 3600, {kind: 'left', hours: 24}],
        [40, 12_720, {kind: 'left', hours: 37}],
    ] as const)('threshold %i h with %i s flown', (threshold, seconds, expected) => {
        expect(getHoursProgress(threshold, seconds)).toEqual(expected);
    });
});

describe('canHavePerformerAndCost', () => {
    for (const eventType of EVENT_TYPES) {
        test(eventType, () => {
            expect(canHavePerformerAndCost(eventType)).toBe(
                ['official_inspection', 'professional_inspection', 'repair', 'other'].includes(
                    eventType,
                ),
            );
        });
    }
});

describe('canLinkFlight', () => {
    for (const eventType of EVENT_TYPES) {
        test(eventType, () => {
            expect(canLinkFlight(eventType)).toBe(
                ['tree_landing', 'other_incident'].includes(eventType),
            );
        });
    }
});

describe('getTimeProgress', () => {
    test.each([
        ['2024-01-01', 0],
        ['2024-07-01', 182 / 366],
        ['2025-01-01', 1],
        ['2026-01-01', 1],
        ['2023-12-01', 0],
    ] as const)('on %s', (currentDate, expected) => {
        expect(getTimeProgress('2024-01-01', '2025-01-01', currentDate)).toBeCloseTo(expected);
    });

    test('is complete for an inspection due on its own date', () => {
        expect(getTimeProgress('2024-01-01', '2024-01-01', '2024-01-01')).toBe(1);
    });
});

describe('getGliderTimeline', () => {
    const glider: Glider = {
        id: tag<GliderId>(1),
        name: 'Ozone Enzo 2',
        manufacturer: 'Ozone',
        model: 'Enzo 2',
        stats: {flights: 0, seconds: 0, secondsComplete: true},
    };

    function event(id: u53, eventDate: string): GliderEvent {
        return {
            id: tag<GliderEventId>(id),
            gliderId: glider.id,
            eventType: 'repair',
            eventDate,
            countsForNextInspection: false,
            documents: [],
        };
    }

    /** Kind and ID (for events) of each entry */
    function summary(timelineGlider: Glider, events: GliderEvent[]): string[] {
        return getGliderTimeline(timelineGlider, events).map((entry) =>
            entry.kind === 'event' ? `event ${entry.event.id}` : entry.kind,
        );
    }

    test('without since and until, only the events are shown', () => {
        expect(summary(glider, [event(2, '2025-01-01'), event(1, '2024-01-01')])).toEqual([
            'event 2',
            'event 1',
        ]);
    });

    test('acquisition and end of ownership are sorted by date', () => {
        const owned = {...glider, since: '2024-06-01', until: '2025-06-01'};
        const events = [event(3, '2026-01-01'), event(2, '2025-01-01'), event(1, '2024-01-01')];
        expect(summary(owned, events)).toEqual([
            'event 3',
            'end_of_ownership',
            'event 2',
            'acquisition',
            'event 1',
        ]);
    });

    test('on the same day, ownership ends after and starts before the events', () => {
        const owned = {...glider, since: '2024-01-01', until: '2024-01-01'};
        const events = [event(2, '2024-01-01'), event(1, '2024-01-01')];
        expect(summary(owned, events)).toEqual([
            'end_of_ownership',
            'event 2',
            'event 1',
            'acquisition',
        ]);
    });

    test('dates are kept', () => {
        const owned = {...glider, since: '2024-06-01', until: '2025-06-01'};
        expect(getGliderTimeline(owned, []).map((entry) => entry.date)).toEqual([
            '2025-06-01',
            '2024-06-01',
        ]);
    });
});

function makeFile(name: string, size: u53, type: string): File {
    return new File([new Uint8Array(size)], name, {type});
}

describe('checkDocumentFiles', () => {
    test('accepts a small PDF', () => {
        const file = makeFile('a.pdf', 1, 'application/pdf');
        expect(checkDocumentFiles([file], 5)).toEqual({accepted: [file], rejected: []});
    });

    test('rejects files over the size limit, accepts exactly the limit', () => {
        const ok = makeFile('ok.pdf', MAX_DOCUMENT_BYTES, 'application/pdf');
        const big = makeFile('big.pdf', MAX_DOCUMENT_BYTES + 1, 'application/pdf');
        expect(checkDocumentFiles([ok, big], 5)).toEqual({
            accepted: [ok],
            rejected: [{file: big, reason: 'too-large'}],
        });
    });

    test('accepts a known extension with an empty media type', () => {
        const file = makeFile('scan.JPG', 10, '');
        expect(checkDocumentFiles([file], 5).accepted).toEqual([file]);
    });

    test('rejects unsupported types', () => {
        const file = makeFile('notes.txt', 10, 'text/plain');
        expect(checkDocumentFiles([file], 5).rejected).toEqual([{file, reason: 'wrong-type'}]);
    });

    test('rejects empty files', () => {
        const file = makeFile('empty.pdf', 0, 'application/pdf');
        expect(checkDocumentFiles([file], 5).rejected).toEqual([{file, reason: 'empty'}]);
    });

    test('rejects files beyond the free slots', () => {
        const files = [1, 2, 3, 4].map((i) => makeFile(`f${i}.png`, 5, 'image/png'));
        expect(checkDocumentFiles(files, 2)).toEqual({
            accepted: files.slice(0, 2),
            rejected: [
                {file: files[2], reason: 'too-many'},
                {file: files[3], reason: 'too-many'},
            ],
        });
    });
});

describe('documentContentTypeOfFile', () => {
    test('uses the reported media type', () => {
        expect(documentContentTypeOfFile(makeFile('scan', 1, 'image/png'))).toBe('image/png');
    });

    test('falls back to the extension', () => {
        expect(documentContentTypeOfFile(makeFile('scan.JPEG', 1, ''))).toBe('image/jpeg');
        expect(documentContentTypeOfFile(makeFile('scan.pdf', 1, 'application/x-unknown'))).toBe(
            'application/pdf',
        );
    });

    test('returns undefined for unsupported files', () => {
        expect(documentContentTypeOfFile(makeFile('notes.txt', 1, 'text/plain'))).toBeUndefined();
        expect(documentContentTypeOfFile(makeFile('pdf', 1, ''))).toBeUndefined();
    });
});

describe('documentIcon', () => {
    test('returns the icon of the type', () => {
        expect(documentIcon('application/pdf')).toBe('fa-file-pdf');
        expect(documentIcon('image/jpeg')).toBe('fa-file-image');
    });

    test('returns a generic icon for an unknown type', () => {
        expect(documentIcon(undefined)).toBe('fa-file');
    });
});

describe('DOCUMENT_ACCEPT', () => {
    test('lists all extensions and media types', () => {
        expect(DOCUMENT_ACCEPT).toBe('.pdf,application/pdf,.png,image/png,.jpg,.jpeg,image/jpeg');
    });
});
