import {describe, it, expect} from 'vitest';

import {sanitizeRedirectPath} from './urls';

describe('sanitizeRedirectPath', () => {
    const fallback = '/fallback';

    it('returns the fallback for missing values', () => {
        expect(sanitizeRedirectPath(undefined, fallback)).toBe(fallback);
        expect(sanitizeRedirectPath(null, fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('', fallback)).toBe(fallback);
    });

    it('accepts same-origin paths', () => {
        expect(sanitizeRedirectPath('/', fallback)).toBe('/');
        expect(sanitizeRedirectPath('/flights/', fallback)).toBe('/flights/');
        expect(sanitizeRedirectPath('/flights/42/edit', fallback)).toBe('/flights/42/edit');
    });

    it('preserves query string and fragment', () => {
        expect(sanitizeRedirectPath('/flights/?page=2#top', fallback)).toBe('/flights/?page=2#top');
    });

    it('rejects relative paths', () => {
        expect(sanitizeRedirectPath('flights/', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('./flights/', fallback)).toBe(fallback);
    });

    it('rejects absolute URLs', () => {
        expect(sanitizeRedirectPath('https://evil.example/', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('javascript:alert(1)', fallback)).toBe(fallback);
    });

    it('rejects protocol-relative URLs', () => {
        expect(sanitizeRedirectPath('//evil.example', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('//evil.example/path', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('///evil.example', fallback)).toBe(fallback);
    });

    it('rejects backslash variants of protocol-relative URLs', () => {
        expect(sanitizeRedirectPath('/\\evil.example', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('\\\\evil.example', fallback)).toBe(fallback);
    });

    it('rejects paths that normalize to protocol-relative URLs', () => {
        expect(sanitizeRedirectPath('/.//evil.example', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('/a/..//evil.example', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('/%2e//evil.example', fallback)).toBe(fallback);
    });

    it('rejects protocol-relative URLs hidden by tabs or newlines', () => {
        expect(sanitizeRedirectPath('/\t/evil.example', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('/\n/evil.example', fallback)).toBe(fallback);
        expect(sanitizeRedirectPath('/\r\\evil.example', fallback)).toBe(fallback);
    });
});
