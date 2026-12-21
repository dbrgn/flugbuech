import {error} from '@sveltejs/kit';
import {z} from 'zod';

import type {SvelteKitFetch} from '#lib';
import {apiDelete, apiPost, apiPostBlob, extractResponseError} from '#lib/api.ts';
import {AuthenticationError, ensureClientOrServerErrorCode} from '#lib/errors.ts';
import {SCHEMA_DATE_STRING} from '#lib/zod-helpers.ts';

import {SubmitError} from '../flights/api';

const SCHEMA_INSPECTION_SOURCE = z.object({
    eventType: z.enum(['official_inspection', 'professional_inspection']),
    eventDate: SCHEMA_DATE_STRING,
});

/** The inspection that set the next inspection thresholds. */
export type InspectionSource = z.infer<typeof SCHEMA_INSPECTION_SOURCE>;

const SCHEMA_NEXT_INSPECTION = z.object({
    dueDate: SCHEMA_DATE_STRING.optional(),
    /** Flight hours after the source inspection */
    dueAfterFlightHours: z.number().optional(),
    /** Known flight time after the source inspection */
    flightSecondsSinceInspection: z.number(),
    flightSecondsSinceInspectionComplete: z.boolean(),
    source: SCHEMA_INSPECTION_SOURCE,
});

export type NextInspection = z.infer<typeof SCHEMA_NEXT_INSPECTION>;

const SCHEMA_GLIDER_CERTIFICATION = z.enum([
    'en_a',
    'en_b',
    'en_c',
    'en_d',
    'ccc',
    'ltf_1',
    'ltf_1_2',
    'ltf_2',
    'ltf_2_3',
    'ltf_3',
    'uncertified',
    'other',
]);

export type GliderCertification = z.infer<typeof SCHEMA_GLIDER_CERTIFICATION>;

/** All certification classes, in the order they are offered to the user. */
export const GLIDER_CERTIFICATIONS: readonly GliderCertification[] =
    SCHEMA_GLIDER_CERTIFICATION.options;

const SCHEMA_API_GLIDER = z.object({
    id: z.number(),
    /** Unique name, e.g. "Advance Xi (23)", with a suffix if several gliders share it */
    name: z.string(),
    manufacturer: z.string(),
    model: z.string(),
    since: z.string().optional(),
    until: z.string().optional(),
    source: z.string().optional(),
    cost: z.number().optional(),
    comment: z.string().optional(),
    serialNumber: z.string().optional(),
    size: z.string().optional(),
    color: z.string().optional(),
    certification: SCHEMA_GLIDER_CERTIFICATION.optional(),
    /** Certified takeoff weight range, e.g. "75-95 kg" */
    weightRange: z.string().optional(),
    yearOfManufacture: z.number().optional(),
    /** Flights before the glider was logged here, e.g. by a previous owner */
    priorFlights: z.number().optional(),
    /** Whole flight hours before the glider was logged here */
    priorHours: z.number().optional(),
    stats: z.object({
        flights: z.number(),
        seconds: z.number(),
        secondsComplete: z.boolean(),
    }),
    nextInspection: SCHEMA_NEXT_INSPECTION.optional(),
});

export type Glider = z.infer<typeof SCHEMA_API_GLIDER>;

const SCHEMA_API_GLIDERS_RESPONSE = z.object({
    gliders: z.array(SCHEMA_API_GLIDER),
    lastGliderId: z.number().optional(),
});

export interface GlidersInfo {
    readonly gliders: Glider[];
    readonly lastGliderId?: number;
}

/**
 * Load gliders from API.
 *
 * If the user is not logged in, redirect to the login page, which returns to {@link redirectPath}.
 */
export async function loadApiGliders(
    fetch: SvelteKitFetch,
    redirectPath = '/gliders/',
): Promise<GlidersInfo> {
    const res = await fetch('/api/v1/gliders');
    switch (res.status) {
        case 200: {
            const response = SCHEMA_API_GLIDERS_RESPONSE.parse(await res.json());
            return {
                gliders: response.gliders,
                lastGliderId: response.lastGliderId,
            };
        }
        case 401:
            throw AuthenticationError.redirectToLogin(redirectPath);
        default: {
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not fetch gliders from API: ${await extractResponseError(res)}`,
            );
        }
    }
}

const SCHEMA_GLIDER_EVENT_TYPE = z.enum([
    'official_inspection',
    'professional_inspection',
    'self_inspection',
    'repair',
    'tree_landing',
    'other_incident',
    'other',
]);

export type GliderEventType = z.infer<typeof SCHEMA_GLIDER_EVENT_TYPE>;

/** All event types, in the order they are offered to the user. */
export const GLIDER_EVENT_TYPES: readonly GliderEventType[] = SCHEMA_GLIDER_EVENT_TYPE.options;

const SCHEMA_FLIGHT_REFERENCE = z.object({
    id: z.number(),
    number: z.number().optional(),
    launchDate: SCHEMA_DATE_STRING.optional(),
    /** Name of the launch location */
    launchAt: z.string().optional(),
    /** Name of the landing location */
    landingAt: z.string().optional(),
});

/** A short reference to a flight, enough to name and link it. */
export type FlightReference = z.infer<typeof SCHEMA_FLIGHT_REFERENCE>;

export type GliderEventFormData = {
    eventType: GliderEventType;
    eventDate: string;
    performedBy?: string;
    cost?: number;
    notes?: string;
    flightId?: number;
    countsForNextInspection: boolean;
    nextInspectionMonths?: number;
    nextInspectionHours?: number;
};

const SCHEMA_GLIDER_EVENT_DOCUMENT = z.object({
    id: z.number(),
    filename: z.string(),
    contentType: z.enum(['application/pdf', 'image/png', 'image/jpeg']),
    sizeBytes: z.number(),
    /** Upload time as RFC 3339 string */
    uploadedAt: z.string(),
});

/** A document (PDF or image) attached to a glider event. */
export type GliderEventDocument = z.infer<typeof SCHEMA_GLIDER_EVENT_DOCUMENT>;

const SCHEMA_API_GLIDER_EVENT = z.object({
    id: z.number(),
    gliderId: z.number(),
    eventType: SCHEMA_GLIDER_EVENT_TYPE,
    eventDate: SCHEMA_DATE_STRING,
    performedBy: z.string().optional(),
    cost: z.number().optional(),
    notes: z.string().optional(),
    flight: SCHEMA_FLIGHT_REFERENCE.optional(),
    countsForNextInspection: z.boolean(),
    nextInspectionMonths: z.number().int().positive().optional(),
    nextInspectionHours: z.number().int().positive().optional(),
    documents: z.array(SCHEMA_GLIDER_EVENT_DOCUMENT),
});

export type GliderEvent = z.infer<typeof SCHEMA_API_GLIDER_EVENT>;

async function submitGliderEvent(
    url: string,
    expectedStatus: number,
    data: GliderEventFormData,
): Promise<Response> {
    let response;
    try {
        response = await apiPost(url, data);
    } catch (requestError) {
        // E.g. no network connection
        throw new SubmitError('API request failed', {
            type: 'api-error',
            message: requestError instanceof Error ? requestError.message : String(requestError),
        });
    }
    if (response.status === expectedStatus) {
        return response;
    }
    if (response.status === 401) {
        throw new SubmitError('API authentication failed', {type: 'authentication'});
    }
    throw new SubmitError('API error', {
        type: 'api-error',
        message: await extractResponseError(response),
    });
}

/**
 * Parse a JSON response body, converting failures (e.g. a connection lost while reading it) into
 * a {@link SubmitError}.
 */
async function parseResponseBody<S extends z.ZodType>(
    response: Response,
    schema: S,
): Promise<z.output<S>> {
    try {
        return schema.parse(await response.json());
    } catch (parseError) {
        throw new SubmitError('Invalid API response', {
            type: 'api-error',
            message: parseError instanceof Error ? parseError.message : String(parseError),
        });
    }
}

const SCHEMA_API_CREATED_ID = z.object({id: z.number()});

/** Create a glider event and return its ID. */
export async function addApiGliderEvent(
    gliderId: number,
    data: GliderEventFormData,
): Promise<number> {
    const response = await submitGliderEvent(`/api/v1/gliders/${gliderId}/events/`, 201, data);
    return (await parseResponseBody(response, SCHEMA_API_CREATED_ID)).id;
}

export async function editApiGliderEvent(
    gliderId: number,
    eventId: number,
    data: GliderEventFormData,
): Promise<void> {
    await submitGliderEvent(`/api/v1/gliders/${gliderId}/events/${eventId}`, 204, data);
}

/** URL to download a glider event document. */
export function gliderEventDocumentUrl(
    gliderId: number,
    eventId: number,
    documentId: number,
): string {
    return `/api/v1/gliders/${gliderId}/events/${eventId}/documents/${documentId}`;
}

/** Run an API request and convert network errors into a {@link SubmitError}. */
async function sendDocumentRequest(request: () => Promise<Response>): Promise<Response> {
    try {
        return await request();
    } catch (requestError) {
        // E.g. no network connection
        throw new SubmitError('API request failed', {
            type: 'api-error',
            message: requestError instanceof Error ? requestError.message : String(requestError),
        });
    }
}

async function documentResponseError(response: Response): Promise<SubmitError> {
    if (response.status === 401) {
        return new SubmitError('API authentication failed', {type: 'authentication'});
    }
    return new SubmitError('API error', {
        type: 'api-error',
        message: await extractResponseError(response),
    });
}

/** Upload a document to a glider event. */
export async function uploadApiGliderEventDocument(
    gliderId: number,
    eventId: number,
    file: File,
): Promise<GliderEventDocument> {
    const url = `/api/v1/gliders/${gliderId}/events/${eventId}/documents?filename=${encodeURIComponent(file.name)}`;
    const response = await sendDocumentRequest(() => apiPostBlob(url, file));
    if (response.status !== 201) {
        throw await documentResponseError(response);
    }
    return await parseResponseBody(response, SCHEMA_GLIDER_EVENT_DOCUMENT);
}

/** Delete a document of a glider event. A document that is already gone counts as deleted. */
export async function deleteApiGliderEventDocument(
    gliderId: number,
    eventId: number,
    documentId: number,
): Promise<void> {
    const response = await sendDocumentRequest(() =>
        apiDelete(gliderEventDocumentUrl(gliderId, eventId, documentId)),
    );
    if (response.status !== 204 && response.status !== 404) {
        throw await documentResponseError(response);
    }
}

const SCHEMA_API_GLIDER_EVENTS_RESPONSE = z.object({
    events: z.array(SCHEMA_API_GLIDER_EVENT),
});

/**
 * Load the history for one glider, newest first.
 *
 * If the user is not logged in, redirect to the login page, which returns to {@link redirectPath}.
 */
export async function loadApiGliderEvents(
    fetch: SvelteKitFetch,
    gliderId: number,
    redirectPath: string,
): Promise<GliderEvent[]> {
    const res = await fetch(`/api/v1/gliders/${gliderId}/events`);
    switch (res.status) {
        case 200:
            return SCHEMA_API_GLIDER_EVENTS_RESPONSE.parse(await res.json()).events;
        case 401:
            throw AuthenticationError.redirectToLogin(redirectPath);
        case 403:
            throw error(403, 'This is not your glider, viewing its history is not allowed');
        case 404:
            throw error(404, `Glider with ID ${gliderId} not found`);
        default:
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not fetch glider events from API: ${await extractResponseError(res)}`,
            );
    }
}

const SCHEMA_API_GLIDER_FLIGHTS_RESPONSE = z.object({
    flights: z.array(SCHEMA_FLIGHT_REFERENCE),
});

/**
 * Load references to the flights of one glider, newest first.
 *
 * If the user is not logged in, redirect to the login page, which returns to {@link redirectPath}.
 */
export async function loadApiGliderFlights(
    fetch: SvelteKitFetch,
    gliderId: number,
    redirectPath: string,
): Promise<FlightReference[]> {
    const res = await fetch(`/api/v1/gliders/${gliderId}/flights`);
    switch (res.status) {
        case 200:
            return SCHEMA_API_GLIDER_FLIGHTS_RESPONSE.parse(await res.json()).flights;
        case 401:
            throw AuthenticationError.redirectToLogin(redirectPath);
        case 403:
            throw error(403, 'This is not your glider, viewing its flights is not allowed');
        case 404:
            throw error(404, `Glider with ID ${gliderId} not found`);
        default:
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not fetch glider flights from API: ${await extractResponseError(res)}`,
            );
    }
}
