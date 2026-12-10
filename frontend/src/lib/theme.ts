import {writable, type Readable} from 'svelte/store';

// Note: The key and the attribute handling are duplicated in the inline script in `app.html`,
// which applies the theme before the first paint to avoid a flash of the wrong theme.
const LOCALSTORAGE_KEY_THEME = 'theme';

export const THEME_PREFERENCES = ['light', 'dark', 'system'] as const;

/**
 * The user's theme preference. With "system", the theme follows the OS / browser setting.
 */
export type ThemePreference = (typeof THEME_PREFERENCES)[number];

export function isThemePreference(value: unknown): value is ThemePreference {
    return (THEME_PREFERENCES as readonly unknown[]).includes(value);
}

/**
 * Parse a stored theme preference, falling back to "system" for missing or invalid values.
 */
export function parseThemePreference(value: string | null): ThemePreference {
    return isThemePreference(value) ? value : 'system';
}

const themePreferenceStore = writable<ThemePreference>('system');

/**
 * Store containing the current theme preference.
 */
export const themePreference: Readable<ThemePreference> = themePreferenceStore;

/**
 * Apply the theme preference to the document.
 *
 * Bulma uses the `data-theme` attribute on the root element if present, and otherwise falls back
 * to the `prefers-color-scheme` media query.
 */
function applyThemePreference(preference: ThemePreference): void {
    if (preference === 'system') {
        delete document.documentElement.dataset.theme;
    } else {
        document.documentElement.dataset.theme = preference;
    }
}

/**
 * Load the stored theme preference, or `null` if local storage is unavailable (e.g. blocked by
 * privacy settings).
 */
function loadStoredPreference(): string | null {
    try {
        return localStorage.getItem(LOCALSTORAGE_KEY_THEME);
    } catch (error) {
        console.warn('Could not load theme preference from local storage', error);
        return null;
    }
}

/**
 * Store the theme preference. If local storage is unavailable, the preference only applies until
 * the next page load.
 */
function storePreference(preference: ThemePreference): void {
    try {
        localStorage.setItem(LOCALSTORAGE_KEY_THEME, preference);
    } catch (error) {
        console.warn('Could not store theme preference in local storage', error);
    }
}

/**
 * Load the theme preference from local storage and apply it.
 */
export function initializeTheme(): void {
    const preference = parseThemePreference(loadStoredPreference());
    applyThemePreference(preference);
    themePreferenceStore.set(preference);
}

/**
 * Change the theme preference, apply it and persist it in local storage.
 */
export function changeThemePreference(preference: ThemePreference): void {
    applyThemePreference(preference);
    themePreferenceStore.set(preference);
    storePreference(preference);
}
