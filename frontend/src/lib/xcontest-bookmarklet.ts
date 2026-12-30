/**
 * The XContest bookmarklet: A bookmark with JavaScript code, which passes on a flight from the
 * XContest flight page to the flight form of Flugbuech.
 *
 * See `docs/architecture/decisions/0005-xcontest-import-bookmarklet.md` for the reasons, and
 * `xcontest-import.ts` for the counterpart in Flugbuech.
 */
import type {FlightMessage, LoadingMessage, ReadyMessage} from '#lib/xcontest-import.ts';

export interface BookmarkletConfig {
    /** Absolute URL of the form for adding a flight. */
    addUrl: string;
    /** Translated hint, shown if the current page is not an XContest flight. */
    notFlightPage: string;
    /** Translated hint, shown if the browser blocks the new tab. */
    popupBlocked: string;
}

/**
 * The code of the bookmarklet, which runs on the XContest flight page.
 *
 * IMPORTANT: This function is converted to a string, so it must be self-contained. It must not
 * reference anything outside of the function, except for types and browser APIs.
 *
 * Keep it small and don't interpret the data here: Users have to create the bookmark again to get
 * a new version.
 */
function bookmarklet(config: BookmarkletConfig): void {
    const REQUEST_TIMEOUT_MS = 60_000;

    /** Decode a URL, because the browser encodes paths and query strings differently. */
    function decode(url: string): string {
        try {
            return decodeURIComponent(url);
        } catch {
            return url;
        }
    }

    // The path looks like this: `/2026/world/en/flights/detail:<user>/8.08.2026/12:39`
    const flightId = /\/flights\/detail:([^/]+\/[^/]+\/[^/]+)/u.exec(
        decode(location.pathname),
    )?.[1];
    if (location.origin !== 'https://www.xcontest.org' || flightId === undefined) {
        alert(config.notFlightPage);
        return;
    }

    // Open the tab before loading anything, because browsers only allow this directly after a click
    const openedWindow = window.open(config.addUrl, '_blank');
    if (openedWindow === null) {
        alert(config.popupBlocked);
        return;
    }
    const flugbuech: Window = openedWindow;
    const flugbuechOrigin = new URL(config.addUrl).origin;

    /** Send a request once. Returns `undefined` if it fails or is refused. */
    async function request(url: string, headers = {}): Promise<Response | undefined> {
        try {
            const response = await fetch(url, {
                credentials: 'include',
                headers,
                signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
            });
            return response.ok ? response : undefined;
        } catch {
            return undefined;
        }
    }

    /** Repeat the request with which the page itself has loaded the flight. */
    async function loadFlight(): Promise<unknown> {
        const url = performance
            .getEntriesByType('resource')
            .map((entry) => entry.name)
            .find((name) => {
                const [, query] = name.split('/api/data/?flights/');
                return query !== undefined && decode(query).includes(`:${flightId}`);
            });
        if (url === undefined) {
            return undefined;
        }
        const response = await request(url, {'X-Requested-With': 'XMLHttpRequest'});
        return await response?.json().catch(() => undefined);
    }

    async function loadIgc(flight: unknown): Promise<ArrayBuffer | undefined> {
        const link = Array.from(
            document.querySelectorAll<HTMLAnchorElement>('a[href*="track.php"]'),
        ).find((element) => /igc/iu.test(`${element.title} ${element.textContent}`));
        const apiUrl = (flight as {igc?: {link?: unknown}} | undefined)?.igc?.link;
        const url = typeof apiUrl === 'string' ? apiUrl : link?.href;
        if (url === undefined) {
            return undefined;
        }
        const response = await request(url);
        return await response?.arrayBuffer().catch(() => undefined);
    }

    let flightMessage: FlightMessage | undefined;
    let isFormReady = false;

    function sendFlight(): void {
        if (isFormReady && flightMessage !== undefined) {
            window.removeEventListener('message', onMessage);
            flugbuech.postMessage(flightMessage, flugbuechOrigin);
        }
    }

    function onMessage(event: MessageEvent<Partial<ReadyMessage> | undefined>): void {
        if (
            event.source !== flugbuech ||
            event.origin !== flugbuechOrigin ||
            event.data?.type !== 'flugbuech:ready'
        ) {
            return;
        }
        isFormReady = true;
        const loadingMessage: LoadingMessage = {type: 'flugbuech:loading'};
        flugbuech.postMessage(loadingMessage, flugbuechOrigin);
        sendFlight();
    }

    async function load(): Promise<void> {
        const url = location.href;
        const flight = await loadFlight();
        const igc = await loadIgc(flight);
        flightMessage = {type: 'flugbuech:flight', url, flight, igc};
        sendFlight();
    }

    window.addEventListener('message', onMessage);
    void load();
}

/**
 * Create the URL for the bookmark. In production, the code was already minified by the build.
 */
export function createBookmarkletUrl(config: BookmarkletConfig): string {
    const code = `(${bookmarklet.toString()})(${JSON.stringify(config)})`;
    return `javascript:${encodeURIComponent(code)}`;
}
