import type {i18n as I18nextType} from 'i18next';

import {flightName} from '#lib/flights.ts';

import type {FlightReference, GliderEventType} from './api';

/** Whether this event can determine the next inspection threshold. */
export function canSetNextInspection(
    eventType: GliderEventType,
    countsForNextInspection: boolean,
): boolean {
    return (
        eventType === 'official_inspection' ||
        (eventType === 'professional_inspection' && countsForNextInspection)
    );
}

/** Whether a next-inspection threshold is not yet reached, reached right now, or exceeded. */
export type ThresholdStatus = 'upcoming' | 'due' | 'overdue';

const STATUS_SEVERITY: Record<ThresholdStatus, number> = {upcoming: 0, due: 1, overdue: 2};

/** Format a date as ISO `YYYY-MM-DD` using its local calendar components (not UTC). */
export function formatLocalDate(date: Date): string {
    const year = date.getFullYear().toString().padStart(4, '0');
    const month = (date.getMonth() + 1).toString().padStart(2, '0');
    const day = date.getDate().toString().padStart(2, '0');
    return `${year}-${month}-${day}`;
}

/** Compare an ISO due date with today's ISO date (both `YYYY-MM-DD`, so comparable as strings). */
export function getDateThresholdStatus(dueDate: string, today: string): ThresholdStatus {
    if (dueDate < today) {
        return 'overdue';
    }
    return dueDate === today ? 'due' : 'upcoming';
}

/** Compare known flight seconds with a total flight hour threshold, without rounding. */
export function getHourThresholdStatus(
    thresholdHours: number,
    knownSeconds: number,
): ThresholdStatus {
    const thresholdSeconds = thresholdHours * 3600;
    if (knownSeconds > thresholdSeconds) {
        return 'overdue';
    }
    return knownSeconds === thresholdSeconds ? 'due' : 'upcoming';
}

/** Whole known flight hours, for display only. */
export function getKnownFlightHours(seconds: number): number {
    return Math.floor(seconds / 3600);
}

/** The most severe of the given statuses, i.e. a reminder is reached as soon as any threshold is. */
export function getCombinedThresholdStatus(statuses: ThresholdStatus[]): ThresholdStatus {
    return statuses.reduce<ThresholdStatus>(
        (combined, status) =>
            STATUS_SEVERITY[status] > STATUS_SEVERITY[combined] ? status : combined,
        'upcoming',
    );
}

/** Upper limit for the months until the next inspection, enforced by the backend as well. */
export const MAX_NEXT_INSPECTION_MONTHS = 120;

/**
 * Translated label of an event type.
 *
 * Note: Translation keys are spelled out, so that the i18n extractor finds them.
 */
export function gliderEventTypeLabel(eventType: GliderEventType, i18n: I18nextType): string {
    switch (eventType) {
        case 'official_inspection':
            return i18n.t('gliderEvent.type--official_inspection');
        case 'professional_inspection':
            return i18n.t('gliderEvent.type--professional_inspection');
        case 'self_inspection':
            return i18n.t('gliderEvent.type--self_inspection');
        case 'repair':
            return i18n.t('gliderEvent.type--repair');
        case 'tree_landing':
            return i18n.t('gliderEvent.type--tree_landing');
        case 'other':
            return i18n.t('gliderEvent.type--other');
    }
}

/** Translated label of a reached threshold status. */
export function reachedThresholdLabel(
    status: Exclude<ThresholdStatus, 'upcoming'>,
    i18n: I18nextType,
): string {
    switch (status) {
        case 'due':
            return i18n.t('gliders.status--due');
        case 'overdue':
            return i18n.t('gliders.status--overdue');
    }
}

/** Translated name of a referenced flight, with its launch date if known. */
export function flightReferenceName(flight: FlightReference, i18n: I18nextType): string {
    const name = flightName(flight, i18n);
    return flight.launchDate === undefined ? name : `${name} · ${flight.launchDate}`;
}
