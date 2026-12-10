// Mapbox access token
//
// Please be fair and don't mis-use. I know that I can move this out of the source, but it's a
// free account anyways, so all you can do is annoy me if the account is banned.
export const MAPBOX_ACCESS_TOKEN =
    'pk.eyJ1IjoiZGFuaWxvIiwiYSI6ImNrMHk4bHcyaTA0OGMzcHA2aXloems2MnQifQ.YovfgNgeajD4aORTUE5aFw';

// Mapbox styles
export const MAPBOX_STYLE_DEFAULT = 'outdoors-v11';
export const MAPBOX_STYLE_SATELLITE = 'satellite-v9';
export const MAPBOX_STYLE_LIGHT = 'light-v10';

const MAPBOX_URL_PREFIX = 'mapbox://';
const MAPBOX_API_BASE_URL = 'https://api.mapbox.com';

/**
 * Rewrite a `mapbox://` URL (as used in Mapbox styles) to a Mapbox API URL.
 *
 * MapLibre does not resolve `mapbox://` URLs by itself, so this needs to be applied to all
 * requests through the map's `transformRequest` option. Other URLs are returned unchanged.
 *
 * Supported URL types:
 *
 * - Styles: `mapbox://styles/{user}/{style}`
 * - Sprites: `mapbox://sprites/{user}/{style}[@2x].{json|png}`
 * - Glyphs: `mapbox://fonts/{user}/{fontstack}/{range}.pbf`
 * - TileJSON sources: `mapbox://{tileset}[,{tileset}...]`
 */
export function transformMapboxUrl(url: string, accessToken: string): string {
    if (!url.startsWith(MAPBOX_URL_PREFIX)) {
        return url;
    }
    const path = url.slice(MAPBOX_URL_PREFIX.length);

    let apiUrl: URL;
    if (path.startsWith('styles/')) {
        apiUrl = new URL(`${MAPBOX_API_BASE_URL}/styles/v1/${path.slice('styles/'.length)}`);
    } else if (path.startsWith('sprites/')) {
        const match = /^sprites\/([^/]+)\/([^/]+?)(@2x)?\.(json|png)$/u.exec(path);
        if (match === null) {
            throw new Error(`Unsupported Mapbox sprite URL: ${url}`);
        }
        const [, user, style, ratio = '', extension] = match;
        apiUrl = new URL(
            `${MAPBOX_API_BASE_URL}/styles/v1/${user}/${style}/sprite${ratio}.${extension}`,
        );
    } else if (path.startsWith('fonts/')) {
        apiUrl = new URL(`${MAPBOX_API_BASE_URL}/fonts/v1/${path.slice('fonts/'.length)}`);
    } else {
        apiUrl = new URL(`${MAPBOX_API_BASE_URL}/v4/${path}.json`);
        apiUrl.searchParams.set('secure', '');
    }
    apiUrl.searchParams.set('access_token', accessToken);
    return apiUrl.toString();
}

// Swisstopo WMS base URL (without LAYERS)
export const SWISSTOPO_WMS_BASE_URL =
    'https://wms.geo.admin.ch/?SERVICE=WMS' +
    '&REQUEST=GetMap' +
    '&VERSION=1.3.0' +
    '&STYLES=default' +
    '&CRS=EPSG:3857' +
    '&BBOX={bbox-epsg-3857}' +
    '&WIDTH=256' +
    '&HEIGHT=256' +
    '&FORMAT=image/png';

// The default centerpoint of the map
export const DEFAULT_MAP_CENTER = {lng: 10, lat: 47};

export const MARKER_COLOR = '#1496ED'; // Primary color blue

export interface Coordinates {
    readonly lon: number;
    readonly lat: number;
}

export interface NamedCoordinates extends Coordinates {
    readonly name: string;
}

// Helper function to validate a coordinate pair
export function isValidPos(pos: {
    lng: number | null;
    lat: number | null;
}): pos is {lng: number; lat: number} {
    const {lng, lat} = pos;
    if (lng === null || lat === null) {
        return false;
    }
    if (isNaN(lng) || isNaN(lat)) {
        return false;
    }
    if (lng < -180 || lng > 180) {
        return false;
    }
    if (lat < -90 || lat > 90) {
        return false;
    }
    return true;
}
