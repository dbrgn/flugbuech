/**
 * Placeholder origin used to resolve redirect paths. The `.invalid` TLD is reserved and never resolves.
 */
const PLACEHOLDER_ORIGIN = 'https://redirect-check.invalid';

/**
 * When redirecting to a specific {@link redirectPath}, ensure that it's a same-origin path starting with "/", and not
 * a full or protocol-relative URL (e.g. `//evil.example` or `/\evil.example`). Otherwise, or if the redirect path is
 * not defined, return the {@link fallback}.
 *
 * The path is resolved the same way a browser would resolve it, and the normalized path (including query string and
 * fragment) is returned, so that the value being redirected to is exactly the value that was validated.
 */
export function sanitizeRedirectPath(
    redirectPath: string | undefined | null,
    fallback: string,
): string {
    if (!redirectPath?.startsWith('/')) {
        return fallback;
    }

    let url: URL;
    try {
        url = new URL(redirectPath, PLACEHOLDER_ORIGIN);
    } catch {
        return fallback;
    }
    if (url.origin !== PLACEHOLDER_ORIGIN) {
        return fallback;
    }

    // Dot segments can collapse into a protocol-relative path (e.g. `/.//evil.example` -> `//evil.example`)
    if (url.pathname.startsWith('//')) {
        return fallback;
    }

    return `${url.pathname}${url.search}${url.hash}`;
}
