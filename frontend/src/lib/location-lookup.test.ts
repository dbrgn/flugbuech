import {afterEach, describe, it, expect, vi} from 'vitest';

import type {u53} from '#lib/number-types.ts';

import {
    decodeTerrainRgb,
    lookupLocationDetails,
    normalizeLongitude,
    selectCountryCode,
    tilePixel,
    wgs84ToLv95,
} from './location-lookup';

describe('normalizeLongitude', () => {
    it('keeps longitudes within [-180, 180)', () => {
        expect(normalizeLongitude(0)).toBe(0);
        expect(normalizeLongitude(9.4116)).toBe(9.4116);
        expect(normalizeLongitude(-180)).toBe(-180);
        expect(normalizeLongitude(179.5)).toBe(179.5);
    });

    it('wraps other longitudes into [-180, 180)', () => {
        expect(normalizeLongitude(180)).toBe(-180);
        expect(normalizeLongitude(190)).toBeCloseTo(-170);
        expect(normalizeLongitude(-190)).toBeCloseTo(170);
    });

    it('results in a valid tile at the antimeridian', () => {
        expect(tilePixel(normalizeLongitude(180), 0, 14, 256).tileX).toBe(0);
    });
});

describe('wgs84ToLv95', () => {
    it('converts the swisstopo reference point', () => {
        // Example from the swisstopo documentation of the approximate formulas
        // (46° 2' 38.87" N, 8° 43' 49.79" E)
        const {easting, northing} = wgs84ToLv95(
            8 + 43 / 60 + 49.79 / 3600,
            46 + 2 / 60 + 38.87 / 3600,
        );
        expect(easting).toBeCloseTo(2_699_999.76, 1);
        expect(northing).toBeCloseTo(1_099_999.97, 1);
    });
});

describe('tilePixel', () => {
    it('returns the tile and pixel of a position', () => {
        expect(tilePixel(0, 0, 1, 256)).toEqual({tileX: 1, tileY: 1, pixelX: 0, pixelY: 0});
        expect(tilePixel(-180, 85, 0, 256)).toEqual({tileX: 0, tileY: 0, pixelX: 0, pixelY: 0});
        expect(tilePixel(9.4116, 47.2846, 14, 256)).toEqual({
            tileX: 8620,
            tileY: 5743,
            pixelX: 85,
            pixelY: 163,
        });
    });
});

describe('decodeTerrainRgb', () => {
    it('decodes the elevation of a pixel', () => {
        expect(decodeTerrainRgb(1, 134, 160)).toBeCloseTo(0);
        expect(decodeTerrainRgb(1, 196, 178)).toBeCloseTo(1589);
    });
});

describe('selectCountryCode', () => {
    const feature = (iso_3166_1: string, worldview: string, disputed = false) => ({
        properties: {iso_3166_1, worldview, disputed: disputed ? 'true' : 'false'} as const,
    });

    it('returns undefined without features (e.g. at sea)', () => {
        expect(selectCountryCode([])).toBeUndefined();
    });

    it('returns the country of undisputed areas', () => {
        expect(selectCountryCode([feature('CH', 'all')])).toBe('CH');
    });

    it('ignores disputed overlay features', () => {
        // Aksai Chin
        expect(
            selectCountryCode([
                feature('IN', 'IN'),
                feature('D0CNIN2', 'AR,JP,MA,RS,RU,TR,US', true),
                feature('CN', 'CN'),
                feature('CN', 'AR,JP,MA,RS,RU,TR,US'),
            ]),
        ).toBe('CN');
    });

    it('returns the country of the US worldview in disputed areas', () => {
        expect(
            selectCountryCode([feature('RU', 'RU'), feature('UA', 'AR,CN,IN,JP,MA,RS,TR,US')]),
        ).toBe('UA');
    });
});

describe('lookupLocationDetails', () => {
    /**
     * Stub `fetch`: The country lookup finds no country (e.g. at sea), and the terrain tile request
     * responds with the given status.
     */
    function stubFetch(terrainTileStatus: u53) {
        const fetch = vi.fn((url: URL) =>
            Promise.resolve(
                url.pathname.includes('/tilequery/')
                    ? Response.json({features: []})
                    : new Response(null, {status: terrainTileStatus}),
            ),
        );
        vi.stubGlobal('fetch', fetch);
        return fetch;
    }

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('returns sea level for the open sea, where there are no terrain tiles', async () => {
        const fetch = stubFetch(404);
        await expect(
            lookupLocationDetails(-6.5, 47.3, new AbortController().signal),
        ).resolves.toEqual({countryCode: undefined, elevation: 0, elevationSource: 'mapbox'});
        expect(fetch).toHaveBeenCalledTimes(2);
    });

    it('fails for other errors of the terrain tile request (without the access token)', async () => {
        stubFetch(500);
        const lookup = lookupLocationDetails(-6.5, 47.3, new AbortController().signal);
        await expect(lookup).rejects.toThrow(
            /^Request to https:\/\/api\.mapbox\.com\/v4\/mapbox\.mapbox-terrain-dem-v1\/14\/\d+\/\d+\.pngraw failed: HTTP 500$/u,
        );
    });
});
