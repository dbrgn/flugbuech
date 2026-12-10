import {describe, expect, test} from 'vitest';

import {parseThemePreference} from './theme';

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
