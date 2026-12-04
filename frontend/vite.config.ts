import adapter from '@sveltejs/adapter-static';
import {vitePreprocess} from '@sveltejs/vite-plugin-svelte';
import {sveltekit} from '@sveltejs/kit/vite';
import {defineConfig} from 'vitest/config';

export default defineConfig({
    plugins: [
        sveltekit({
            // Consult https://kit.svelte.dev/docs/integrations#preprocessors
            // for more information about preprocessors
            preprocess: vitePreprocess(),

            adapter: adapter({
                pages: 'build',
                assets: 'build',
                fallback: 'fallback.html',
                precompress: false,
                strict: true,
            }),

            // Disable polling for new app versions (enabled by default in SvelteKit 3).
            // See https://github.com/dbrgn/flugbuech/issues/274
            version: {
                pollInterval: 0,
            },

            // TODO: CSP rules
        }),
    ],
    test: {
        include: ['src/**/*.{test,spec}.{js,ts}'],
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
