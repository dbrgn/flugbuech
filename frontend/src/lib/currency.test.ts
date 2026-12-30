import {describe, expect, it} from 'vitest';

import {currencyOptions, initialCostCurrency, isCostCurrencyMissing} from './currency';

describe('currencyOptions', () => {
    it('labels the currencies with code and name', () => {
        expect(currencyOptions('en')).toContainEqual({code: 'CHF', label: 'CHF – Swiss Franc'});
        expect(currencyOptions('de')).toContainEqual({
            code: 'CHF',
            label: 'CHF – Schweizer Franken',
        });
    });

    it('is sorted by code', () => {
        const codes = currencyOptions('en').map(({code}) => code);
        expect(codes).toEqual([...codes].sort());
    });

    it('includes a selected currency that the browser does not know', () => {
        const options = currencyOptions('en', 'XQZ');
        expect(options).toContainEqual({code: 'XQZ', label: 'XQZ'});
        const codes = options.map(({code}) => code);
        expect(codes).toEqual([...codes].sort());
    });

    it('does not duplicate a known selected currency', () => {
        expect(currencyOptions('en', 'CHF')).toEqual(currencyOptions('en'));
    });
});

describe('initialCostCurrency', () => {
    it('preselects the default currency if there is no cost yet', () => {
        expect(initialCostCurrency(undefined, 'CHF')).toBe('CHF');
        expect(initialCostCurrency({}, 'CHF')).toBe('CHF');
        expect(initialCostCurrency(undefined, undefined)).toBe(undefined);
    });

    it('keeps the currency of an existing cost, even if it is unknown', () => {
        expect(initialCostCurrency({cost: 5, costCurrency: 'EUR'}, 'CHF')).toBe('EUR');
        expect(initialCostCurrency({cost: 5}, 'CHF')).toBe(undefined);
    });
});

describe('isCostCurrencyMissing', () => {
    const testCases = [
        {cost: null, currency: undefined, saved: undefined, missing: false},
        {cost: 5, currency: 'CHF', saved: undefined, missing: false},
        {cost: 5, currency: undefined, saved: undefined, missing: true},
        // Unchanged cost with an unknown currency
        {cost: 5, currency: undefined, saved: {cost: 5}, missing: false},
        {cost: 6, currency: undefined, saved: {cost: 5}, missing: true},
        {cost: 5, currency: undefined, saved: {cost: 5, costCurrency: 'EUR'}, missing: true},
    ];

    for (const {cost, currency, saved, missing} of testCases) {
        it(`is ${missing} for ${cost} ${currency}, saved as ${JSON.stringify(saved)}`, () => {
            expect(isCostCurrencyMissing(cost, currency, saved)).toBe(missing);
        });
    }
});
