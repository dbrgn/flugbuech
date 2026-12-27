import type {i18n as I18nextType} from 'i18next';

import {getDaysBetween, getRelativeDate} from '#lib/dates.ts';
import {flightName} from '#lib/flights.ts';

import type {
    FlightReference,
    Glider,
    GliderEvent,
    GliderEventDocument,
    GliderEventType,
    InspectionSource,
} from './api';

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

/** The most severe of the given statuses, i.e. a reminder is reached as soon as any threshold is. */
export function getCombinedThresholdStatus(statuses: ThresholdStatus[]): ThresholdStatus {
    return statuses.reduce<ThresholdStatus>(
        (combined, status) =>
            STATUS_SEVERITY[status] > STATUS_SEVERITY[combined] ? status : combined,
        'upcoming',
    );
}

/**
 * Whether an event of this type can have a performer and a cost. Inspections by others, repairs
 * and other events can be performed by someone. Self-inspections and incidents aren't, and the
 * costs of fixing an incident's damage belong to a separate repair.
 */
export function canHavePerformerAndCost(eventType: GliderEventType): boolean {
    return (
        eventType === 'official_inspection' ||
        eventType === 'professional_inspection' ||
        eventType === 'repair' ||
        eventType === 'other'
    );
}

/** Whether an event of this type can be linked to a flight. Only incidents happen during a flight. */
export function canLinkFlight(eventType: GliderEventType): boolean {
    return eventType === 'tree_landing' || eventType === 'other_incident';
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
        case 'other_incident':
            return i18n.t('gliderEvent.type--other_incident');
        case 'other':
            return i18n.t('gliderEvent.type--other');
    }
}

/**
 * Translated name of a referenced flight, e.g. "Flight 7 from Niesen to Mülenen · 2025-12-31".
 */
export function flightReferenceName(flight: FlightReference, i18n: I18nextType): string {
    const name = flightName(flight, i18n);
    return flight.launchDate === undefined ? name : `${name} · ${flight.launchDate}`;
}

/**
 * Elapsed share (0 to 1) of the time from an inspection to its due date, for a progress bar.
 */
export function getTimeProgress(inspectionDate: string, dueDate: string, today: string): number {
    const total = getDaysBetween(inspectionDate, dueDate);
    if (total <= 0) {
        return 1;
    }
    return Math.min(Math.max(getDaysBetween(inspectionDate, today) / total, 0), 1);
}

/** How far the known flight time is from a total flight hour threshold, in whole hours. */
export type HoursProgress =
    | {readonly kind: 'left'; readonly hours: number}
    | {readonly kind: 'reached'}
    | {readonly kind: 'over'; readonly hours: number};

/**
 * Hours left are rounded up, hours over the threshold rounded down, so that "0 h" is never shown.
 */
export function getHoursProgress(thresholdHours: number, knownSeconds: number): HoursProgress {
    const differenceSeconds = thresholdHours * 3600 - knownSeconds;
    if (differenceSeconds > 0) {
        return {kind: 'left', hours: Math.ceil(differenceSeconds / 3600)};
    }
    const hoursOver = Math.floor(-differenceSeconds / 3600);
    return hoursOver === 0 ? {kind: 'reached'} : {kind: 'over', hours: hoursOver};
}

/** Translated relative due date, e.g. "due in 17 months" or "8 months overdue". */
export function formatDueDate(dueDate: string, today: string, i18n: I18nextType): string {
    const {unit, count} = getRelativeDate(dueDate, today);
    if (dueDate === today) {
        return i18n.t('gliders.inspection--due-today');
    }
    if (dueDate > today) {
        switch (unit) {
            case 'days':
                return i18n.t('gliders.inspection--due-in-days', {count});
            case 'months':
                return i18n.t('gliders.inspection--due-in-months', {count});
            case 'years':
                return i18n.t('gliders.inspection--due-in-years', {count});
        }
    }
    switch (unit) {
        case 'days':
            return i18n.t('gliders.inspection--overdue-days', {count});
        case 'months':
            return i18n.t('gliders.inspection--overdue-months', {count});
        case 'years':
            return i18n.t('gliders.inspection--overdue-years', {count});
    }
}

/**
 * Translated flight hours progress, e.g. "due after 37 flight hours" or, after a due date,
 * "or after 37 flight hours".
 */
export function formatFlightHours(
    progress: HoursProgress,
    afterDueDate: boolean,
    i18n: I18nextType,
): string {
    switch (progress.kind) {
        case 'left':
            return afterDueDate
                ? i18n.t('gliders.inspection--or-after-hours', {count: progress.hours})
                : i18n.t('gliders.inspection--due-after-hours', {count: progress.hours});
        case 'reached':
            return i18n.t('gliders.inspection--hours-reached');
        case 'over':
            return i18n.t('gliders.inspection--hours-overdue', {count: progress.hours});
    }
}

/** Translated label of a reached next inspection, i.e. "Due" or "Overdue". */
export function reachedStatusLabel(
    status: Exclude<ThresholdStatus, 'upcoming'>,
    i18n: I18nextType,
): string {
    switch (status) {
        case 'due':
            return i18n.t('gliders.inspection--status-due');
        case 'overdue':
            return i18n.t('gliders.inspection--status-overdue');
    }
}

/** Translated flight hours flown since the inspection, e.g. "113 of 150 flight hours flown". */
export function formatFlightHoursFlown(
    secondsFlown: number,
    thresholdHours: number,
    i18n: I18nextType,
): string {
    return i18n.t('gliders.inspection--hours-flown', {
        flown: Math.floor(secondsFlown / 3600),
        threshold: thresholdHours,
    });
}

/** Translated description of the inspection that set the next inspection thresholds. */
export function formatInspectionSource(source: InspectionSource, i18n: I18nextType): string {
    return source.eventType === 'professional_inspection'
        ? i18n.t('gliders.inspection--set-by-professional', {date: source.eventDate})
        : i18n.t('gliders.inspection--set-by-official', {date: source.eventDate});
}

/** The next inspection of a glider, as shown to the user. */
export interface NextInspectionView {
    /** Combined status: the inspection is due as soon as any threshold is reached */
    readonly status: ThresholdStatus;
    readonly source: InspectionSource;
    readonly date?: {readonly dueDate: string; readonly status: ThresholdStatus};
    readonly hours?: {
        readonly threshold: number;
        readonly secondsSinceInspection: number;
        readonly progress: HoursProgress;
        readonly complete: boolean;
        readonly status: ThresholdStatus;
    };
}

/**
 * The next inspection of a glider relative to {@link currentDate}, or `undefined` if there is
 * none or the glider is no longer owned.
 */
export function getNextInspectionView(
    glider: Glider,
    currentDate: string,
): NextInspectionView | undefined {
    // A glider with an "until" date is no longer owned, so its inspections don't matter anymore
    if (glider.until !== undefined || glider.nextInspection === undefined) {
        return undefined;
    }
    const {
        dueDate,
        dueAfterFlightHours,
        flightSecondsSinceInspection,
        flightSecondsSinceInspectionComplete,
        source,
    } = glider.nextInspection;
    const date =
        dueDate === undefined
            ? undefined
            : {dueDate, status: getDateThresholdStatus(dueDate, currentDate)};
    const hours =
        dueAfterFlightHours === undefined
            ? undefined
            : {
                  threshold: dueAfterFlightHours,
                  secondsSinceInspection: flightSecondsSinceInspection,
                  progress: getHoursProgress(dueAfterFlightHours, flightSecondsSinceInspection),
                  complete: flightSecondsSinceInspectionComplete,
                  status: getHourThresholdStatus(dueAfterFlightHours, flightSecondsSinceInspection),
              };
    const statuses = [date?.status, hours?.status].filter((status) => status !== undefined);
    return {status: getCombinedThresholdStatus(statuses), source, date, hours};
}

/**
 * An entry in the history timeline of a glider: a recorded event, or the acquisition or end of
 * ownership, derived from the glider's "since" and "until" dates.
 */
export type GliderTimelineEntry =
    | {readonly kind: 'event'; readonly date: string; readonly event: GliderEvent}
    | {readonly kind: 'acquisition'; readonly date: string}
    | {readonly kind: 'end_of_ownership'; readonly date: string};

/** Order of entries on the same day: ownership ends after and starts before that day's events. */
const TIMELINE_SAME_DAY_RANK: Record<GliderTimelineEntry['kind'], number> = {
    end_of_ownership: 0,
    event: 1,
    acquisition: 2,
};

/**
 * The history timeline of a glider, newest first. Events keep their order from the API on the
 * same day.
 */
export function getGliderTimeline(glider: Glider, events: GliderEvent[]): GliderTimelineEntry[] {
    const entries: GliderTimelineEntry[] = events.map((event) => ({
        kind: 'event',
        date: event.eventDate,
        event,
    }));
    if (glider.since !== undefined) {
        entries.push({kind: 'acquisition', date: glider.since});
    }
    if (glider.until !== undefined) {
        entries.push({kind: 'end_of_ownership', date: glider.until});
    }
    // ISO dates are comparable as strings, and the sort is stable
    return entries.sort(
        (a, b) =>
            b.date.localeCompare(a.date) ||
            TIMELINE_SAME_DAY_RANK[a.kind] - TIMELINE_SAME_DAY_RANK[b.kind],
    );
}

/**
 * Translated label of a timeline entry.
 *
 * Note: Translation keys are spelled out, so that the i18n extractor finds them.
 */
export function gliderTimelineEntryLabel(entry: GliderTimelineEntry, i18n: I18nextType): string {
    switch (entry.kind) {
        case 'event':
            return gliderEventTypeLabel(entry.event.eventType, i18n);
        case 'acquisition':
            return i18n.t('gliderEvent.type--acquisition');
        case 'end_of_ownership':
            return i18n.t('gliderEvent.type--end_of_ownership');
    }
}

/** Maximum size of one event document. */
export const MAX_DOCUMENT_BYTES = 8 * 1024 * 1024;

/** Maximum number of documents per event. */
export const MAX_DOCUMENTS_PER_EVENT = 5;

/** Media type of a document. */
export type DocumentContentType = GliderEventDocument['contentType'];

/** The supported document types, with their common file extensions and Font Awesome icon. */
const DOCUMENT_TYPES: Record<DocumentContentType, {extensions: string[]; icon: string}> = {
    'application/pdf': {extensions: ['pdf'], icon: 'fa-file-pdf'},
    'image/png': {extensions: ['png'], icon: 'fa-file-image'},
    'image/jpeg': {extensions: ['jpg', 'jpeg'], icon: 'fa-file-image'},
};

// `Object.keys` is typed as `string[]`, although the keys are known here
const DOCUMENT_CONTENT_TYPES = Object.keys(DOCUMENT_TYPES) as DocumentContentType[];

/** Value for the `accept` attribute of the document file input. */
export const DOCUMENT_ACCEPT = DOCUMENT_CONTENT_TYPES.flatMap((contentType) => [
    ...DOCUMENT_TYPES[contentType].extensions.map((extension) => `.${extension}`),
    contentType,
]).join(',');

/**
 * The document type of a file picked by the user, or `undefined` if it isn't supported.
 *
 * Uses the media type reported by the browser, or the file extension if the browser reports none
 * or an unknown one. The server detects the actual type from the content.
 */
export function documentContentTypeOfFile(file: File): DocumentContentType | undefined {
    const byMediaType = DOCUMENT_CONTENT_TYPES.find((contentType) => contentType === file.type);
    if (byMediaType !== undefined || !file.name.includes('.')) {
        return byMediaType;
    }
    const extension = file.name.split('.').pop()?.toLowerCase() ?? '';
    return DOCUMENT_CONTENT_TYPES.find((contentType) =>
        DOCUMENT_TYPES[contentType].extensions.includes(extension),
    );
}

/** Font Awesome icon class for a document type, or a generic file icon for an unknown type. */
export function documentIcon(contentType: DocumentContentType | undefined): string {
    return contentType === undefined ? 'fa-file' : DOCUMENT_TYPES[contentType].icon;
}

export type DocumentRejectionReason = 'too-large' | 'wrong-type' | 'too-many' | 'empty';

/**
 * Why a file can't be attached as a document by itself (because of its size or type), or
 * `undefined` if it can. The number of documents of the event isn't checked here.
 */
function fileRejectionReason(file: File): DocumentRejectionReason | undefined {
    if (file.size === 0) {
        return 'empty';
    }
    if (file.size > MAX_DOCUMENT_BYTES) {
        return 'too-large';
    }
    return documentContentTypeOfFile(file) === undefined ? 'wrong-type' : undefined;
}

/**
 * Split files picked by the user into the ones that can be attached to an event, and the ones that
 * are rejected, with the reason.
 *
 * The files are checked in order. Once `freeSlots` files are accepted, further files are rejected
 * as too many.
 *
 * @param freeSlots How many more documents the event can take.
 */
export function checkDocumentFiles(
    files: readonly File[],
    freeSlots: number,
): {accepted: File[]; rejected: {file: File; reason: DocumentRejectionReason}[]} {
    const accepted: File[] = [];
    const rejected: {file: File; reason: DocumentRejectionReason}[] = [];
    for (const file of files) {
        const reason =
            fileRejectionReason(file) ?? (accepted.length >= freeSlots ? 'too-many' : undefined);
        if (reason !== undefined) {
            rejected.push({file, reason});
        } else {
            accepted.push(file);
        }
    }
    return {accepted, rejected};
}
