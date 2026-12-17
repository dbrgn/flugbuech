import {describe, it, expect} from 'vitest';

import {filterLocations} from '#lib/location-search.ts';

describe('filterLocations', () => {
    const locations = [
        {name: 'Niesen', countryCode: 'CH'},
        {name: 'Grüsch-Danusa', countryCode: 'CH'},
        {name: 'Monte Grappa', countryCode: 'IT'},
        {name: 'Chamonix', countryCode: 'FR'},
        {name: 'Crap Sogn Gion', countryCode: 'CH'},
    ];
    const names = (query: string): string[] =>
        filterLocations(locations, query).map((location) => location.name);

    it('returns all locations for an empty query', () => {
        expect(names('')).toEqual([
            'Niesen',
            'Grüsch-Danusa',
            'Monte Grappa',
            'Chamonix',
            'Crap Sogn Gion',
        ]);
        expect(names('   ')).toEqual([
            'Niesen',
            'Grüsch-Danusa',
            'Monte Grappa',
            'Chamonix',
            'Crap Sogn Gion',
        ]);
    });

    it('matches parts of the name, ignoring case', () => {
        expect(names('nies')).toEqual(['Niesen']);
        expect(names('GRAPPA')).toEqual(['Monte Grappa']);
        expect(names('gr')).toEqual(['Grüsch-Danusa', 'Monte Grappa']);
    });

    it('matches characters that are not next to each other, in order', () => {
        expect(names('csgn')).toEqual(['Crap Sogn Gion']);
        expect(names('mgrappa')).toEqual(['Monte Grappa']);
        expect(names('ngcsg')).toEqual([]);
    });

    it('matches characters outside the Basic Multilingual Plane', () => {
        const emojiLocations = [{name: '🪂 Landing', countryCode: 'CH'}];
        expect(filterLocations(emojiLocations, '🪂')).toEqual(emojiLocations);
        expect(filterLocations(emojiLocations, '🪂l')).toEqual(emojiLocations);
    });

    it('ignores diacritics', () => {
        expect(names('grusch')).toEqual(['Grüsch-Danusa']);
        expect(names('grüsch')).toEqual(['Grüsch-Danusa']);
    });

    it('matches the country code', () => {
        expect(names('it')).toEqual(['Monte Grappa']);
        expect(names('ch')).toEqual(['Niesen', 'Grüsch-Danusa', 'Chamonix', 'Crap Sogn Gion']);
    });

    it('requires every word to match', () => {
        expect(names('ch nie')).toEqual(['Niesen']);
        expect(names('monte grappa')).toEqual(['Monte Grappa']);
        expect(names('fr nie')).toEqual([]);
    });
});
