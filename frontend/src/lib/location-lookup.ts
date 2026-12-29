import {z} from 'zod';

import {assert} from '#lib/assert.ts';
import {MAPBOX_ACCESS_TOKEN} from '#lib/components/map.ts';
import type {f64, i53, u53, u8} from '#lib/number-types.ts';

/**
 * Countries covered by the swisstopo elevation model (swissALTI3D).
 */
const SWISSTOPO_COUNTRY_CODES = ['CH', 'LI'];

/**
 * The Mapbox worldview for disputed areas. This is the default worldview of the Mapbox styles.
 */
const MAPBOX_WORLDVIEW = 'US';

/**
 * Zoom level of the Mapbox terrain tiles used for elevation lookups (the maximum zoom level of
 * the tileset, with a resolution of roughly 10 m per pixel in central Europe).
 */
const MAPBOX_TERRAIN_ZOOM = 14;

/**
 * Maximum absolute latitude of Web Mercator tiles, which is also the limit of the Mapbox APIs.
 */
const MAX_LATITUDE = 85.051129;

/**
 * Timeout for looking up the details of a position, so that a stalled request doesn't block
 * submitting the location form (which waits for a pending lookup).
 */
const LOOKUP_TIMEOUT_MS = 8000;

export type ElevationSource = 'swisstopo' | 'mapbox';

export interface LocationDetails {
    /** The ISO 3166-1 alpha-2 country code, if the position is within a country. */
    readonly countryCode: string | undefined;
    /** The elevation in meters above sea level. */
    readonly elevation: i53;
    /** The source of the elevation. */
    readonly elevationSource: ElevationSource;
}

/**
 * Normalize a longitude to the range [-180, 180), e.g. 180 to -180 (the same meridian).
 */
export function normalizeLongitude(lng: f64): f64 {
    // Return longitudes within the range unchanged, avoiding floating point errors
    if (lng >= -180 && lng < 180) {
        return lng;
    }
    return ((((lng + 180) % 360) + 360) % 360) - 180;
}

/**
 * Look up the country code and elevation of a position.
 *
 * The country code is looked up with Mapbox. The elevation is looked up with swisstopo in
 * Switzerland and Liechtenstein (more precise), and with Mapbox elsewhere.
 *
 * Positions close to the poles (beyond the latitude range of Web Mercator tiles) are not supported.
 * Fails if the lookup takes longer than {@link LOOKUP_TIMEOUT_MS}.
 */
export async function lookupLocationDetails(
    lng: f64,
    lat: f64,
    signal: AbortSignal,
): Promise<LocationDetails> {
    // Validate parameters
    if (Math.abs(lat) > MAX_LATITUDE) {
        throw new Error(`Latitude ${lat} is outside of the supported range of ±${MAX_LATITUDE}`);
    }

    // Normalize longitude (since it is circular: 190° is the same as -170°)
    const normalizedLng = normalizeLongitude(lng);

    // Abort the requests on timeout
    const requestSignal = AbortSignal.any([signal, AbortSignal.timeout(LOOKUP_TIMEOUT_MS)]);

    // Determine country
    const countryCode = await lookupCountryCode(normalizedLng, lat, requestSignal);

    // Determine elevation
    let elevationDetails: Pick<LocationDetails, 'elevation' | 'elevationSource'>;
    if (countryCode !== undefined && SWISSTOPO_COUNTRY_CODES.includes(countryCode)) {
        elevationDetails = {
            elevation: await lookupSwisstopoElevation(normalizedLng, lat, requestSignal),
            elevationSource: 'swisstopo',
        };
    } else {
        elevationDetails = {
            elevation: await lookupMapboxElevation(normalizedLng, lat, requestSignal),
            elevationSource: 'mapbox',
        };
    }

    return {
        countryCode,
        ...elevationDetails,
    };
}

/**
 * Throw if the response status is not successful (2xx).
 *
 * The error message omits the query string of the URL, since it may contain the Mapbox access
 * token.
 */
function ensureOk(response: Response, url: URL): void {
    if (!response.ok) {
        throw new Error(`Request to ${url.origin}${url.pathname} failed: HTTP ${response.status}`);
    }
}

/**
 * Fetch the URL and return the response.
 *
 * Throws if the request fails or if the response status is not successful (see {@link ensureOk}).
 */
async function fetchOk(url: URL, signal: AbortSignal): Promise<Response> {
    const response = await fetch(url, {signal});
    ensureOk(response, url);
    return response;
}

const SCHEMA_MAPBOX_COUNTRY_RESPONSE = z.object({
    features: z.array(
        z.object({
            properties: z.object({
                iso_3166_1: z.string(),
                worldview: z.string(),
                disputed: z.enum(['true', 'false']),
            }),
        }),
    ),
});

/**
 * Select the country code from the features of a Mapbox country boundaries tilequery response.
 *
 * In disputed areas, there is one feature per worldview. The worldview is either `all` or a
 * comma-separated list of worldviews (e.g. `CN,IN,US`). Some disputed areas additionally have an
 * overlay feature marked as disputed, with a pseudo country code (e.g. `D0CNIN2` for Aksai Chin),
 * which is ignored.
 */
export function selectCountryCode(
    features: z.infer<typeof SCHEMA_MAPBOX_COUNTRY_RESPONSE>['features'],
): string | undefined {
    const feature = features.find(
        ({properties: {worldview, disputed}}) =>
            disputed === 'false' &&
            (worldview === 'all' || worldview.split(',').includes(MAPBOX_WORLDVIEW)),
    );
    return feature?.properties.iso_3166_1;
}

/**
 * Look up the ISO 3166-1 alpha-2 country code of a position with the Mapbox tilequery API.
 *
 * Returns `undefined` if the position is not within a country (e.g. at sea).
 */
async function lookupCountryCode(
    lng: f64,
    lat: f64,
    signal: AbortSignal,
): Promise<string | undefined> {
    const url = new URL(
        `https://api.mapbox.com/v4/mapbox.country-boundaries-v1/tilequery/${lng},${lat}.json`,
    );
    url.searchParams.set('access_token', MAPBOX_ACCESS_TOKEN);
    const response = await fetchOk(url, signal);
    const {features} = SCHEMA_MAPBOX_COUNTRY_RESPONSE.parse(await response.json());
    return selectCountryCode(features);
}

/**
 * Convert WGS 84 coordinates to Swiss LV95 coordinates (EPSG:2056).
 *
 * Uses the approximate formulas by swisstopo, which are accurate to about 1 m:
 * https://www.swisstopo.admin.ch/en/transformation-calculation-services
 */
export function wgs84ToLv95(lng: f64, lat: f64): {easting: f64; northing: f64} {
    // Auxiliary values: Differences to Bern in the unit 10000"
    const phi = (lat * 3600 - 169028.66) / 10000;
    const lambda = (lng * 3600 - 26782.5) / 10000;
    return {
        easting:
            2600072.37 +
            211455.93 * lambda -
            10938.51 * lambda * phi -
            0.36 * lambda * phi ** 2 -
            44.54 * lambda ** 3,
        northing:
            1200147.07 +
            308807.95 * phi +
            3745.25 * lambda ** 2 +
            76.63 * phi ** 2 -
            194.56 * lambda ** 2 * phi +
            119.79 * phi ** 3,
    };
}

const SCHEMA_SWISSTOPO_HEIGHT_RESPONSE = z.object({
    height: z.coerce.number(),
});

/**
 * Look up the elevation (in meters, rounded) of a position with the swisstopo height service.
 *
 * Only covers Switzerland and Liechtenstein (see {@link SWISSTOPO_COUNTRY_CODES}).
 */
async function lookupSwisstopoElevation(lng: f64, lat: f64, signal: AbortSignal): Promise<i53> {
    const {easting, northing} = wgs84ToLv95(lng, lat);
    const url = new URL('https://api3.geo.admin.ch/rest/services/height');
    url.searchParams.set('easting', easting.toFixed(1));
    url.searchParams.set('northing', northing.toFixed(1));
    url.searchParams.set('sr', '2056');
    const response = await fetchOk(url, signal);
    const {height} = SCHEMA_SWISSTOPO_HEIGHT_RESPONSE.parse(await response.json());
    return Math.round(height);
}

/**
 * Return the Web Mercator tile containing the position, and the pixel within that tile.
 */
export function tilePixel(
    lng: f64,
    lat: f64,
    zoom: u53,
    tileSize: u53,
): {tileX: u53; tileY: u53; pixelX: u53; pixelY: u53} {
    const tileCount = 2 ** zoom;
    const latRad = (lat * Math.PI) / 180;
    const x = ((lng + 180) / 360) * tileCount;
    const y = ((1 - Math.asinh(Math.tan(latRad)) / Math.PI) / 2) * tileCount;
    const tileX = Math.floor(x);
    const tileY = Math.floor(y);
    return {
        tileX,
        tileY,
        pixelX: Math.floor((x - tileX) * tileSize),
        pixelY: Math.floor((y - tileY) * tileSize),
    };
}

/**
 * Decode the elevation (in meters) of a Mapbox Terrain-RGB pixel.
 */
export function decodeTerrainRgb(red: u8, green: u8, blue: u8): f64 {
    return -10000 + (red * 256 * 256 + green * 256 + blue) * 0.1;
}

/**
 * Look up the elevation (in meters, rounded) of a position with Mapbox.
 *
 * Fetches the Mapbox Terrain-DEM tile containing the position and decodes the elevation from the
 * pixel at the position. Returns 0 (sea level) for the open sea, where there are no tiles.
 */
async function lookupMapboxElevation(lng: f64, lat: f64, signal: AbortSignal): Promise<i53> {
    const tileSize = 256;
    const {tileX, tileY, pixelX, pixelY} = tilePixel(lng, lat, MAPBOX_TERRAIN_ZOOM, tileSize);
    const url = new URL(
        `https://api.mapbox.com/v4/mapbox.mapbox-terrain-dem-v1/${MAPBOX_TERRAIN_ZOOM}/${tileX}/${tileY}.pngraw`,
    );
    url.searchParams.set('access_token', MAPBOX_ACCESS_TOKEN);
    const response = await fetch(url, {signal});

    // Mapbox has no terrain tiles for the open sea (at any zoom level). Like the sea in the existing
    // tiles (e.g. along coasts), it's at sea level.
    if (response.status === 404) {
        return 0;
    }
    ensureOk(response, url);

    // Read the pixel without color space conversion, since the colors encode the elevation
    const image = await createImageBitmap(await response.blob(), {
        colorSpaceConversion: 'none',
        premultiplyAlpha: 'none',
    });
    const canvas = new OffscreenCanvas(image.width, image.height);
    const context = canvas.getContext('2d');
    if (context === null) {
        throw new Error('Could not create a 2D canvas context');
    }
    context.drawImage(image, 0, 0);
    const scale = image.width / tileSize;
    const [red, green, blue] = context.getImageData(pixelX * scale, pixelY * scale, 1, 1).data;
    assert(
        red !== undefined && green !== undefined && blue !== undefined,
        'Image data must contain a pixel',
    );
    return Math.round(decodeTerrainRgb(red, green, blue));
}
