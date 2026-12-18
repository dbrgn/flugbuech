/**
 * Generates the Nginx locations for routes that aren't prerendered (e.g. `/flights/[id]/edit`).
 *
 * Nginx must serve the SPA fallback page for these routes with status 200. All other unknown URLs
 * get the fallback page with status 404 (see `nginx.conf`).
 *
 * The routes are provided by SvelteKit's adapter API during `vite build` (see `vite.config.ts`),
 * which writes `nginx-dynamic-routes.conf`. CI ensures that the committed file is up to date.
 */
import {writeFileSync} from 'node:fs';
import {join} from 'node:path';

import type {RouteDefinition} from '@sveltejs/kit';

export const NGINX_ROUTES_PATH = join(import.meta.dirname, '../../nginx-dynamic-routes.conf');

type Route = Pick<RouteDefinition, 'id' | 'segments' | 'prerender'>;

/**
 * Convert a route to an Nginx location regex.
 *
 * Only plain parameters (e.g. `[id]`) that span a whole segment are supported. Throw for other
 * parameter types, so that they can't be forgotten. Matchers (e.g. `[id=integer]`) are rejected as
 * well, since they would need to be translated to an equivalent regex.
 */
export function routeToRegex(route: Route): string {
    const parts = route.segments.map(({content, dynamic}) => {
        if (dynamic && /^\[\w+\]$/u.test(content)) {
            return '[^/]+';
        }
        if (dynamic || !/^[\w-]+$/u.test(content)) {
            throw new Error(`Unsupported segment "${content}" in route "${route.id}"`);
        }
        return content;
    });

    // Capture the path without the optional trailing slash (SvelteKit adds it when the app loads)
    return `^(/${parts.join('/')})/?$`;
}

/**
 * Generate the Nginx config with the locations for all routes that aren't prerendered.
 */
export function generateConfig(routes: Route[]): string {
    const regexes = routes
        .filter((route) => route.prerender !== true)
        .map(routeToRegex)
        .sort();
    return [
        '# Generated from the SvelteKit routes by `npm run build` in `frontend/`, do not edit.',
        '#',
        '# Routes that are not prerendered: Serve fallback.html with status 200. Prefer prerendered',
        '# pages, since parameters also match static segments (e.g. `/flights/add/`).',
        ...regexes.flatMap((regex) => [
            '',
            `location ~ ${regex} {`,
            '    root /flugbuech/static;',
            '    add_header Cache-Control "no-cache";',
            '    try_files $1/index.html /fallback.html =404;',
            '}',
        ]),
        '',
    ].join('\n');
}

/**
 * Write the Nginx config for the given routes to `nginx-dynamic-routes.conf`.
 */
export function writeConfig(routes: Route[]): void {
    writeFileSync(NGINX_ROUTES_PATH, generateConfig(routes));
}
