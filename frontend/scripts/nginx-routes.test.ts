import {describe, expect, test} from 'vitest';

import {generateConfig, routeToRegex} from './nginx-routes.ts';

/**
 * Create a route like SvelteKit's adapter API does (route groups are not part of the segments).
 */
function route(id: string, prerender: boolean = false) {
    const segments = id
        .split('/')
        .filter((segment) => segment !== '' && !/^\(.+\)$/u.test(segment))
        .map((content) => ({
            content,
            dynamic: content.includes('['),
            rest: content.includes('[...'),
        }));
    return {id, segments, prerender};
}

describe('routeToRegex', () => {
    test('converts parameters', () => {
        expect(routeToRegex(route('/flights/[id]/edit'))).toBe('^(/flights/[^/]+/edit)/?$');
        expect(routeToRegex(route('/(app)/flights/[id]'))).toBe('^(/flights/[^/]+)/?$');
    });

    test('rejects unsupported segments', () => {
        expect(() => routeToRegex(route('/flights/[id=integer]'))).toThrow('Unsupported segment');
        expect(() => routeToRegex(route('/files/[...path]'))).toThrow('Unsupported segment');
        expect(() => routeToRegex(route('/[[lang]]/flights/[id]'))).toThrow('Unsupported segment');
        expect(() => routeToRegex(route('/flights/flight-[id]'))).toThrow('Unsupported segment');
        expect(() => routeToRegex(route('/sitemap.xml'))).toThrow('Unsupported segment');
    });

    test('matches the expected paths', () => {
        const regex = new RegExp(routeToRegex(route('/flights/[id]/edit')), 'u');
        expect(regex.exec('/flights/42/edit/')?.[1]).toBe('/flights/42/edit');
        expect(regex.exec('/flights/42/edit')?.[1]).toBe('/flights/42/edit');
        expect(regex.test('/flights/42/')).toBe(false);
        expect(regex.test('/flights/42/edit/foo/')).toBe(false);
    });
});

describe('generateConfig', () => {
    test('generates sorted locations for routes that are not prerendered', () => {
        const config = generateConfig([
            route('/', true),
            route('/gliders/[id]/edit'),
            route('/flights/add', true),
            route('/flights/[id]'),
        ]);
        const locations = config.split('\n').filter((line) => line.startsWith('location'));
        expect(locations).toEqual([
            'location ~ ^(/flights/[^/]+)/?$ {',
            'location ~ ^(/gliders/[^/]+/edit)/?$ {',
        ]);
    });
});
