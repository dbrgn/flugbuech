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

/** Translated name of a referenced flight, with its launch date if known. */
export function flightReferenceName(flight: FlightReference, i18n: I18nextType): string {
    const name = flightName(flight, i18n);
    return flight.launchDate === undefined ? name : `${name} · ${flight.launchDate}`;
}
