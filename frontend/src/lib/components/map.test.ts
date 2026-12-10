import {describe, it, expect} from 'vitest';

import {transformMapboxUrl} from './map';

describe('transformMapboxUrl', () => {
    const token = 'pk.test';

    it('leaves non-Mapbox URLs unchanged', () => {
        const url = 'https://wms.geo.admin.ch/?SERVICE=WMS&LAYERS=foo';
        expect(transformMapboxUrl(url, token)).toBe(url);
    });

    it('rewrites style URLs', () => {
        expect(transformMapboxUrl('mapbox://styles/mapbox/outdoors-v11', token)).toBe(
            'https://api.mapbox.com/styles/v1/mapbox/outdoors-v11?access_token=pk.test',
        );
    });

    it('rewrites sprite URLs', () => {
        expect(transformMapboxUrl('mapbox://sprites/mapbox/outdoors-v11.json', token)).toBe(
            'https://api.mapbox.com/styles/v1/mapbox/outdoors-v11/sprite.json?access_token=pk.test',
        );
        expect(transformMapboxUrl('mapbox://sprites/mapbox/light-v10@2x.png', token)).toBe(
            'https://api.mapbox.com/styles/v1/mapbox/light-v10/sprite@2x.png?access_token=pk.test',
        );
    });

    it('rejects unsupported sprite URLs', () => {
        expect(() => transformMapboxUrl('mapbox://sprites/mapbox/outdoors-v11', token)).toThrow();
    });

    it('rewrites glyph URLs', () => {
        expect(
            transformMapboxUrl(
                'mapbox://fonts/mapbox/Open Sans Semibold,Arial Unicode MS Bold/0-255.pbf',
                token,
            ),
        ).toBe(
            'https://api.mapbox.com/fonts/v1/mapbox/Open%20Sans%20Semibold,Arial%20Unicode%20MS%20Bold/0-255.pbf?access_token=pk.test',
        );
    });

    it('rewrites TileJSON source URLs', () => {
        expect(
            transformMapboxUrl('mapbox://mapbox.mapbox-streets-v8,mapbox.mapbox-terrain-v2', token),
        ).toBe(
            'https://api.mapbox.com/v4/mapbox.mapbox-streets-v8,mapbox.mapbox-terrain-v2.json?secure=&access_token=pk.test',
        );
    });
});
