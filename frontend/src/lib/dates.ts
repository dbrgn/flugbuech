import {readable, type Readable} from 'svelte/store';

import {assert} from '#lib/assert.ts';
import type {i53, u53} from '#lib/number-types.ts';

/** Format a date as ISO `YYYY-MM-DD` using its local calendar components (not UTC). */
export function formatLocalDate(date: Date): string {
    const year = date.getFullYear().toString().padStart(4, '0');
    const month = (date.getMonth() + 1).toString().padStart(2, '0');
    const day = date.getDate().toString().padStart(2, '0');
    return `${year}-${month}-${day}`;
}

function parseIsoDate(date: string): [year: u53, month: u53, day: u53] {
    const [year, month, day] = date.split('-').map(Number);
    assert(
        year !== undefined && month !== undefined && day !== undefined,
        `Not an ISO date: ${date}`,
    );
    return [year, month, day];
}

/** Number of calendar days from one ISO date (`YYYY-MM-DD`) to another, negative if earlier. */
export function getDaysBetween(from: string, to: string): i53 {
    const [y1, m1, d1] = parseIsoDate(from);
    const [y2, m2, d2] = parseIsoDate(to);
    return (Date.UTC(y2, m2 - 1, d2) - Date.UTC(y1, m1 - 1, d1)) / 86_400_000;
}

/** Absolute distance between two calendar dates, in the largest sensible unit. */
export interface RelativeDate {
    readonly unit: 'days' | 'months' | 'years';
    readonly count: u53;
}

/**
 * Distance between two ISO dates (`YYYY-MM-DD`): days below a month, months below two years,
 * years otherwise. Calendar based, without parsing the dates as UTC timestamps.
 */
export function getRelativeDate(date: string, today: string): RelativeDate {
    const [earlier, later] = date < today ? [date, today] : [today, date];
    const [y1, m1, d1] = parseIsoDate(earlier);
    const [y2, m2, d2] = parseIsoDate(later);
    const days = getDaysBetween(earlier, later);
    const months = (y2 - y1) * 12 + (m2 - m1) - (d2 < d1 ? 1 : 0);
    if (months < 1) {
        return {unit: 'days', count: days};
    }
    if (months < 24) {
        return {unit: 'months', count: months};
    }
    return {unit: 'years', count: Math.floor(months / 12)};
}

/**
 * Today's local date (`YYYY-MM-DD`), kept current so that date-dependent states also update in
 * long-lived tabs.
 */
export const today: Readable<string> = readable(formatLocalDate(new Date()), (set) => {
    // Also update when subscribed again later, e.g. after returning to a page the next day
    set(formatLocalDate(new Date()));
    const interval = setInterval(() => set(formatLocalDate(new Date())), 60_000);
    return () => clearInterval(interval);
});
