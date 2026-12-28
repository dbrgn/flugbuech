import js from '@eslint/js';
import tsPlugin from '@typescript-eslint/eslint-plugin';
import tsParser from '@typescript-eslint/parser';
import prettier from 'eslint-config-prettier/flat';
import importPlugin from 'eslint-plugin-import';
import svelte from 'eslint-plugin-svelte';
import globals from 'globals';

export default [
    {
        ignores: [
            'build/',
            '.svelte-kit/',
            'package/',
            'static/js/elements.flagmeister.min.js',
            'static/js/maplibre-gl.js',
            'static/js/*.component.js',
        ],
    },
    js.configs.recommended,
    ...tsPlugin.configs['flat/recommended'],
    ...svelte.configs.recommended,
    importPlugin.flatConfigs.recommended,
    importPlugin.flatConfigs.typescript,
    prettier,
    {
        languageOptions: {
            ecmaVersion: 2020,
            sourceType: 'module',
            globals: {
                ...globals.browser,
                ...globals.es2017,
                ...globals.node,
            },
            parserOptions: {
                extraFileExtensions: ['.svelte'],
                // Type information lets `svelte/no-navigation-without-resolve` accept values
                // typed as `ResolvedPathname` (e.g. from `getLoginUrl()`)
                projectService: {
                    // Files not covered by tsconfig.json
                    allowDefaultProject: ['*.js', 'static/js/*.js'],
                },
                tsconfigRootDir: import.meta.dirname,
            },
        },
        settings: {
            'import/parsers': {
                '@typescript-eslint/parser': ['.ts'],
            },
            // Imported as a URL (`?worker&url`), not as a module, so there's nothing to analyze
            'import/ignore': ['maplibre-gl-worker\\.mjs$'],
            'import/resolver': {
                typescript: {
                    alwaysTryTypes: true,
                },
            },
        },
        rules: {
            'import/no-unresolved': 'off', // Cannot handle $app correctly
            '@typescript-eslint/consistent-type-imports': 'error',
            '@typescript-eslint/no-import-type-side-effects': 'error',
            '@typescript-eslint/no-shadow': 'error',
            '@typescript-eslint/require-array-sort-compare': 'error',
            '@typescript-eslint/switch-exhaustiveness-check': [
                'error',
                {
                    allowDefaultCaseForExhaustiveSwitch: true,
                    considerDefaultExhaustiveForUnions: true,
                },
            ],
            'no-restricted-syntax': [
                'error',
                {
                    // Still allowed as index, e.g. in `(typeof LIST)[number]`
                    selector: ':not(TSIndexedAccessType) > TSNumberKeyword',
                    message: 'Use u8, u53, i53 or f64 from `#lib/number-types.ts` instead.',
                },
            ],
            'import/order': [
                'error',
                {
                    'newlines-between': 'always',
                    'alphabetize': {
                        order: 'asc',
                        orderImportKind: 'asc',
                        caseInsensitive: false,
                    },
                    'groups': [
                        'builtin',
                        'external',
                        'internal',
                        'unknown', // $app
                        'parent',
                        'sibling',
                        'index',
                        'object',
                    ],
                    // Keep all `$app/*` imports in one group. Some of them (e.g. `$app/types`)
                    // resolve to node_modules and would otherwise be classified as external.
                    'pathGroups': [{pattern: '$app/**', group: 'unknown'}],
                    'pathGroupsExcludedImportTypes': ['builtin'],
                },
            ],
        },
    },
    {
        files: ['**/*.svelte'],
        languageOptions: {
            parserOptions: {
                parser: tsParser,
            },
        },
    },
];
