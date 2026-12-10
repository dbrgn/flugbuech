import {describe, it, expect} from 'vitest';

import {transformMapboxUrl} from './map';

describe('transformMapboxUrl', () => {
    const token = 'pk.test';

    it('leaves non-Mapbox URLs unchanged', () => {
        const url = 'https://wms.geo.admin.ch/?SERVICE=WMS&LAYERS=foo';
        expect(transformMapboxUrl(url, token, 1)).toBe(url);
    });

    it('rewrites style URLs', () => {
        expect(transformMapboxUrl('mapbox://styles/mapbox/outdoors-v11', token, 1)).toBe(
            'https://api.mapbox.com/styles/v1/mapbox/outdoors-v11?access_token=pk.test',
        );
    });

    it('rewrites sprite URLs', () => {
        expect(transformMapboxUrl('mapbox://sprites/mapbox/outdoors-v11.json', token, 1)).toBe(
            'https://api.mapbox.com/styles/v1/mapbox/outdoors-v11/sprite.json?access_token=pk.test',
        );
        expect(transformMapboxUrl('mapbox://sprites/mapbox/light-v10@2x.png', token, 1)).toBe(
            'https://api.mapbox.com/styles/v1/mapbox/light-v10/sprite@2x.png?access_token=pk.test',
        );
    });

    it('rejects unsupported sprite URLs', () => {
        expect(() =>
            transformMapboxUrl('mapbox://sprites/mapbox/outdoors-v11', token, 1),
        ).toThrow();
    });

    it('rewrites glyph URLs', () => {
        expect(
            transformMapboxUrl(
                'mapbox://fonts/mapbox/Open Sans Semibold,Arial Unicode MS Bold/0-255.pbf',
                token,
                1,
            ),
        ).toBe(
            'https://api.mapbox.com/fonts/v1/mapbox/Open%20Sans%20Semibold,Arial%20Unicode%20MS%20Bold/0-255.pbf?access_token=pk.test',
        );
    });

    it('rewrites TileJSON source URLs', () => {
        expect(
            transformMapboxUrl(
                'mapbox://mapbox.mapbox-streets-v8,mapbox.mapbox-terrain-v2',
                token,
                1,
            ),
        ).toBe(
            'https://api.mapbox.com/v4/mapbox.mapbox-streets-v8,mapbox.mapbox-terrain-v2.json?secure=&access_token=pk.test',
        );
    });

    describe('raster tile URLs', () => {
        const rasterTileUrl =
            'https://a.tiles.mapbox.com/v4/mapbox.satellite/8/134/90.png?access_token=pk.test';

        it('leaves raster tile URLs unchanged on standard displays', () => {
            expect(transformMapboxUrl(rasterTileUrl, token, 1)).toBe(rasterTileUrl);
            expect(transformMapboxUrl(rasterTileUrl, token, 1.5)).toBe(rasterTileUrl);
        });

        it('requests high-resolution raster tiles on high-DPI displays', () => {
            expect(transformMapboxUrl(rasterTileUrl, token, 2)).toBe(
                'https://a.tiles.mapbox.com/v4/mapbox.satellite/8/134/90@2x.png?access_token=pk.test',
            );
            expect(
                transformMapboxUrl(
                    'https://api.mapbox.com/v4/mapbox.satellite/8/134/90.jpg70',
                    token,
                    3,
                ),
            ).toBe('https://api.mapbox.com/v4/mapbox.satellite/8/134/90@2x.jpg70');
        });

        it('does not request high-resolution tiles twice', () => {
            const url =
                'https://a.tiles.mapbox.com/v4/mapbox.satellite/8/134/90@2x.png?access_token=pk.test';
            expect(transformMapboxUrl(url, token, 2)).toBe(url);
        });

        it('leaves other tile URLs unchanged on high-DPI displays', () => {
            const vectorTileUrl =
                'https://a.tiles.mapbox.com/v4/mapbox.mapbox-streets-v8/8/134/90.vector.pbf?access_token=pk.test';
            expect(transformMapboxUrl(vectorTileUrl, token, 2)).toBe(vectorTileUrl);
            const wmsUrl = 'https://wms.geo.admin.ch/?SERVICE=WMS&FORMAT=image/png';
            expect(transformMapboxUrl(wmsUrl, token, 2)).toBe(wmsUrl);
        });
    });
});
