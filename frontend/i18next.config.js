import {defineConfig} from 'i18next-cli';
import I18nextSveltePlugin from 'i18next-cli-plugin-svelte';

// Note: Keep the locales in sync with `src/lib/i18n.ts`.
export default defineConfig({
    locales: ['en', 'de', 'eo', 'es', 'fr', 'it'],
    extract: {
        input: ['src/**/*.{ts,svelte}'],
        output: 'src/translations/{{language}}/{{namespace}}.json',
        functions: ['t', '*.t'],
        sort: true,
        indentation: 2,
        defaultValue: '',
        removeUnusedKeys: true,
        // Plurals are handled through ICU message format
        disablePlurals: true,
    },
    plugins: [new I18nextSveltePlugin()],
});
