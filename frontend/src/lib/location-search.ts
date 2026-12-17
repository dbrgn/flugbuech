/**
 * Searching locations by name and country code.
 */

interface SearchableLocation {
    readonly name: string;
    readonly countryCode: string;
}

/**
 * Normalize text for searching: lowercase, without diacritics (e.g. "ü" matches "u").
 */
function normalize(text: string): string {
    return text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();
}

/**
 * Whether the characters of `needle` occur in `haystack` in the same order, but not necessarily
 * next to each other, e.g. "csgn" in "crap sogn gion".
 */
function isSubsequence(needle: string, haystack: string): boolean {
    // Compare code points, not UTF-16 code units, so that e.g. emoji match too
    const needleChars = [...needle];
    let index = 0;
    for (const char of haystack) {
        if (char === needleChars[index]) {
            index++;
        }
    }
    return index === needleChars.length;
}

/**
 * Return the locations matching the query, preserving their order.
 *
 * Every word of the query must be a subsequence of the location name or be its country code, e.g.
 * "ch csgn" matches "Crap Sogn Gion" in Switzerland. Matching ignores case and diacritics. An empty
 * query matches all locations.
 */
export function filterLocations<T extends SearchableLocation>(
    locations: readonly T[],
    query: string,
): T[] {
    const words = normalize(query)
        .split(/\s+/u)
        .filter((word) => word !== '');
    if (words.length === 0) {
        return [...locations];
    }
    return locations.filter((location) => {
        const name = normalize(location.name);
        const countryCode = location.countryCode.toLowerCase();
        return words.every((word) => isSubsequence(word, name) || word === countryCode);
    });
}
