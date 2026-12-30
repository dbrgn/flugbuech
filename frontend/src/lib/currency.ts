import type {f64, u53} from '#lib/number-types.ts';

/** A cost as stored. If there is a cost without a currency, its currency is unknown. */
export interface CostWithCurrency {
    readonly cost?: u53;
    /** ISO 4217 code */
    readonly costCurrency?: string;
}

export interface CurrencyOption {
    /** ISO 4217 code */
    readonly code: string;
    readonly label: string;
}

/**
 * All currencies known to the browser, sorted by code and labelled in the given locale, e.g.
 * "CHF – Swiss Franc".
 *
 * The selected currency is always included, since it may be missing from the browser's list.
 */
export function currencyOptions(locale: string, selected?: string): CurrencyOption[] {
    const names = new Intl.DisplayNames(locale, {type: 'currency'});
    const codes = new Set(Intl.supportedValuesOf('currency'));
    if (selected !== undefined) {
        codes.add(selected);
    }
    return [...codes].sort().map((code) => {
        // Falls back to the code if there is no name
        const name = names.of(code);
        return {code, label: name === undefined || name === code ? code : `${code} – ${name}`};
    });
}

/**
 * The currency to select initially when editing a cost.
 *
 * The default currency is only used if there is no cost yet. An existing cost with an unknown
 * currency must not be labelled without the user noticing.
 */
export function initialCostCurrency(
    saved: CostWithCurrency | undefined,
    defaultCurrency: string | undefined,
): string | undefined {
    return saved?.cost === undefined ? defaultCurrency : saved.costCurrency;
}

/**
 * Whether the user has to select a currency before saving the cost.
 *
 * An unchanged cost with an unknown currency can be saved as is, so that other fields can be
 * edited without finding out the currency.
 */
export function isCostCurrencyMissing(
    cost: f64 | null,
    currency: string | undefined,
    saved: CostWithCurrency | undefined,
): boolean {
    if (cost === null || currency !== undefined) {
        return false;
    }
    const unchanged = saved?.cost === cost && saved.costCurrency === undefined;
    return !unchanged;
}
