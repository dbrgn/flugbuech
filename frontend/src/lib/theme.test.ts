import {get} from 'svelte/store';
import {afterEach, beforeEach, describe, expect, test, vi} from 'vitest';

import {
    changeThemePreference,
    initializeTheme,
    parseThemePreference,
    themePreference,
} from './theme';

describe('parseThemePreference', () => {
    test('accepts valid preferences', () => {
        expect(parseThemePreference('light')).toBe('light');
        expect(parseThemePreference('dark')).toBe('dark');
        expect(parseThemePreference('system')).toBe('system');
    });

    test('falls back to system for missing or invalid values', () => {
        expect(parseThemePreference(null)).toBe('system');
        expect(parseThemePreference('')).toBe('system');
        expect(parseThemePreference('blue')).toBe('system');
    });
});

describe('theme preference', () => {
    let dataset: DOMStringMap;

    beforeEach(() => {
        dataset = {};
        vi.stubGlobal('document', {documentElement: {dataset}});
        vi.spyOn(console, 'warn').mockImplementation(() => {});
    });

    afterEach(() => {
        vi.unstubAllGlobals();
        vi.restoreAllMocks();
    });

    function stubLocalStorage(items: Record<string, string> = {}): void {
        vi.stubGlobal('localStorage', {
            getItem: (key: string) => items[key] ?? null,
            setItem: (key: string, value: string) => {
                items[key] = value;
            },
        });
    }

    function stubFailingLocalStorage(): void {
        const fail = (): never => {
            throw new DOMException('Access denied', 'SecurityError');
        };
        vi.stubGlobal('localStorage', {getItem: fail, setItem: fail});
    }

    test('initializes from local storage', () => {
        stubLocalStorage({theme: 'dark'});
        initializeTheme();
        expect(get(themePreference)).toBe('dark');
        expect(dataset.theme).toBe('dark');
    });

    test('changes and persists the preference', () => {
        const items: Record<string, string> = {};
        stubLocalStorage(items);
        changeThemePreference('light');
        expect(get(themePreference)).toBe('light');
        expect(dataset.theme).toBe('light');
        expect(items.theme).toBe('light');

        changeThemePreference('system');
        expect(get(themePreference)).toBe('system');
        expect(dataset.theme).toBeUndefined();
        expect(items.theme).toBe('system');
    });

    test('falls back to system if local storage is unavailable', () => {
        stubFailingLocalStorage();
        dataset.theme = 'dark';
        expect(() => initializeTheme()).not.toThrow();
        expect(get(themePreference)).toBe('system');
        expect(dataset.theme).toBeUndefined();
    });

    test('applies the preference even if it cannot be persisted', () => {
        stubFailingLocalStorage();
        expect(() => changeThemePreference('dark')).not.toThrow();
        expect(get(themePreference)).toBe('dark');
        expect(dataset.theme).toBe('dark');
    });
});
