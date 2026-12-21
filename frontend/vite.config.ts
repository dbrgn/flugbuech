import adapter from '@sveltejs/adapter-static';
import {sveltekit} from '@sveltejs/kit/vite';
import {vitePreprocess} from '@sveltejs/vite-plugin-svelte';
import {defineConfig} from 'vitest/config';

import packageJson from './package.json' with {type: 'json'};
import {writeConfig as writeNginxRoutes} from './scripts/nginx-routes.ts';

// Git commit of builds that are not releases (e.g. from the main branch), appended to the version
// as semver build metadata (e.g. `1.0.0+a345d3c`). Empty for release builds.
// Accepts full or abbreviated SHA-1 (40 hex digits) and SHA-256 (64 hex digits) hashes.
const gitCommit = process.env.GIT_COMMIT?.trim() ?? '';
if (gitCommit !== '' && !/^[0-9a-f]{7,64}$/u.test(gitCommit)) {
    throw new Error(`Invalid GIT_COMMIT environment variable: "${gitCommit}"`);
}

const staticAdapter = adapter({
    pages: 'build',
    assets: 'build',
    fallback: 'fallback.html',
    precompress: false,
    strict: true,
});

export default defineConfig({
    plugins: [
        sveltekit({
            // Consult https://kit.svelte.dev/docs/integrations#preprocessors
            // for more information about preprocessors
            preprocess: vitePreprocess(),

            // Additionally generate the Nginx locations for routes that aren't prerendered
            adapter: {
                ...staticAdapter,
                async adapt(builder) {
                    await staticAdapter.adapt(builder);
                    writeNginxRoutes(builder.routes);
                },
            },

            // Poll for new app versions, so that long-lived tabs notice a new deployment.
            // SvelteKit additionally checks when the tab regains focus or becomes visible.
            // See https://github.com/dbrgn/flugbuech/issues/274
            version: {
                pollInterval: 5 * 60 * 1000,
            },

            // TODO: CSP rules
        }),
    ],
    define: {
        // Single app version (shared by backend and frontend), see README.md
        __APP_VERSION__: JSON.stringify(packageJson.version),
        __APP_COMMIT__: JSON.stringify(gitCommit.slice(0, 7)),
    },
    test: {
        include: ['{src,scripts}/**/*.{test,spec}.{js,ts}'],
    },
    server: {
        fs: {
            allow: ['..'],
        },
        // To avoid CORS-requests, proxy requests to the API (running on a different port). In
        // production, a reverse proxy will ensure that both the frontend and the API will run on
        // the same domain/port.
        proxy: {
            '/api/v1': {
                target: 'http://127.0.0.1:8000',
            },
        },
    },
});
