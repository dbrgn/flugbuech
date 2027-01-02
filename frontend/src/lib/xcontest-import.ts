/**
 * Import of a flight from XContest: Communication with the bookmarklet (which runs in another tab,
 * see `xcontest-bookmarklet.ts`), and interpretation of the data it sends.
 *
 * The bookmarklet only passes on raw data, because browsers don't update bookmarks: An
 * installed bookmarklet stays at its old version, while this file is updated with every release.
 * Therefore, only change the messages in a backwards compatible way.
 */
import {z} from 'zod';

import type {f64} from '#lib/number-types.ts';
import type {XContestTracktype} from '#lib/xcontest.ts';
import {numeric} from '#lib/zod-helpers.ts';

export const XCONTEST_ORIGIN = 'https://www.xcontest.org';

/** Flugbuech -> bookmarklet: The form is ready to receive the flight. */
export interface ReadyMessage {
    type: 'flugbuech:ready';
}

/** Bookmarklet -> Flugbuech: Sent immediately in response to the {@link ReadyMessage}. */
export interface LoadingMessage {
    type: 'flugbuech:loading';
}

/** Bookmarklet -> Flugbuech: The raw data. */
export interface FlightMessage {
    type: 'flugbuech:flight';
    /** URL of the flight page. */
    url: string;
    /** Response of the XContest API, or `undefined` if it could not be loaded. */
    flight: unknown;
    /** Content of the IGC file, or `undefined` if it could not be loaded. */
    igc: ArrayBuffer | undefined;
}

export interface XContestImport {
    url: string | undefined;
    tracktype: XContestTracktype | undefined;
    /** Scored distance in kilometers. */
    distance: f64 | undefined;
    /** Comment as HTML. Convert it with {@link htmlToPlainText}, never render it. */
    commentHtml: string | undefined;
    igcFile: File | undefined;
    /** `partial`: Flight data or IGC file missing. `failed`: Both missing. */
    result: 'complete' | 'partial' | 'failed';
}

const SCHEMA_LOADING_MESSAGE = z.object({type: z.literal('flugbuech:loading')});

// Note: This is an undocumented API. If a field changes, the other fields should still be imported.
const SCHEMA_XCONTEST_FLIGHT = z
    .object({
        comment: z.string().optional().catch(undefined),
        igc: z
            .object({name: z.string().optional().catch(undefined)})
            .optional()
            .catch(undefined),
        league: z
            .object({
                route: z
                    .object({
                        type: z.string().optional().catch(undefined),
                        distance: numeric.f64().nonnegative().optional().catch(undefined),
                    })
                    .optional()
                    .catch(undefined),
            })
            .optional()
            .catch(undefined),
    })
    .optional()
    .catch(undefined);

const SCHEMA_FLIGHT_MESSAGE = z.object({
    type: z.literal('flugbuech:flight'),
    url: z.string().optional().catch(undefined),
    flight: SCHEMA_XCONTEST_FLIGHT,
    igc: z.instanceof(ArrayBuffer).optional().catch(undefined),
});

function parseTracktype(routeType: string | undefined): XContestTracktype | undefined {
    switch (routeType) {
        case 'FREE_FLIGHT':
            return 'free_flight';
        case 'FREE_TRIANGLE':
            return 'flat_triangle';
        case 'FAI_TRIANGLE':
            return 'fai_triangle';
        default:
            return undefined;
    }
}

function parseFlightUrl(value: string | undefined): string | undefined {
    if (value === undefined || !URL.canParse(value)) {
        return undefined;
    }
    const url = new URL(value);
    if (url.origin !== XCONTEST_ORIGIN) {
        return undefined;
    }
    url.hash = '';
    return url.href;
}

/**
 * Whether the IGC file is usable, i.e. neither empty nor a web page (e.g. a login page).
 */
function isUsableIgc(igc: ArrayBuffer): boolean {
    const start = new TextDecoder().decode(igc.slice(0, 100)).trimStart();
    return start !== '' && !start.startsWith('<');
}

/**
 * Validate and interpret a {@link FlightMessage}. Unusable values are `undefined`.
 *
 * Returns `undefined` if the data is not a flight message.
 */
export function parseFlightMessage(data: unknown): XContestImport | undefined {
    const parsed = SCHEMA_FLIGHT_MESSAGE.safeParse(data);
    if (!parsed.success) {
        return undefined;
    }
    const {url, flight, igc} = parsed.data;

    const tracktype = parseTracktype(flight?.league?.route?.type);
    const distance = flight?.league?.route?.distance;
    const commentHtml = flight?.comment === '' ? undefined : flight?.comment;

    let igcFile: File | undefined;
    if (igc !== undefined && isUsableIgc(igc)) {
        const name = flight?.igc?.name;
        igcFile = new File(
            [igc],
            name?.toLowerCase().endsWith('.igc') === true ? name : 'xcontest.igc',
        );
    }

    const hasFlightData =
        tracktype !== undefined || distance !== undefined || commentHtml !== undefined;
    const hasIgcFile = igcFile !== undefined;
    let result: XContestImport['result'] = 'partial';
    if (hasFlightData && hasIgcFile) {
        result = 'complete';
    } else if (!hasFlightData && !hasIgcFile) {
        result = 'failed';
    }

    return {url: parseFlightUrl(url), tracktype, distance, commentHtml, igcFile, result};
}

/**
 * Convert HTML to plain text, with line breaks for `<br>` and empty lines between paragraphs.
 *
 * The HTML is parsed into an inert document, i.e. scripts and event handlers don't run and no
 * resources are loaded.
 */
export function htmlToPlainText(html: string): string {
    const {body} = new DOMParser().parseFromString(html, 'text/html');
    for (const lineBreak of body.querySelectorAll('br')) {
        lineBreak.replaceWith('\n');
    }
    for (const paragraph of body.querySelectorAll('p')) {
        paragraph.append('\n\n');
    }
    return (body.textContent ?? '').replace(/\n{3,}/gu, '\n\n').trim();
}

/**
 * Receive a flight from the bookmarklet, if this tab was opened by it. Otherwise, nothing happens.
 *
 * Returns a function to stop listening.
 */
export function receiveXContestFlight({
    onLoading,
    onFlight,
}: {
    /** Called when the bookmarklet has confirmed that it's loading the flight. */
    onLoading: () => void;
    /** Called at most once. */
    onFlight: (flight: XContestImport) => void;
}): () => void {
    const opener: Window | null = window.opener;
    if (opener === null) {
        return () => undefined;
    }

    function onMessage(event: MessageEvent<unknown>): void {
        if (event.origin !== XCONTEST_ORIGIN || event.source !== opener) {
            return;
        }
        if (SCHEMA_LOADING_MESSAGE.safeParse(event.data).success) {
            onLoading();
            return;
        }
        const flight = parseFlightMessage(event.data);
        if (flight !== undefined) {
            stop();
            onFlight(flight);
        }
    }

    function stop(): void {
        window.removeEventListener('message', onMessage);
    }

    window.addEventListener('message', onMessage);
    // Note: The browser only delivers this message if the opener is actually on XContest
    opener.postMessage({type: 'flugbuech:ready'} satisfies ReadyMessage, XCONTEST_ORIGIN);
    return stop;
}
