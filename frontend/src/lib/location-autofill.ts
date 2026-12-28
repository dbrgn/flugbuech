import {get} from 'svelte/store';

import {isValidPos, type PartialPosition, type Position} from '#lib/components/map.ts';
import {i18n} from '#lib/i18n.ts';
import {
    lookupLocationDetails,
    type ElevationSource,
    type LocationDetails,
} from '#lib/location-lookup.ts';
import type {i53} from '#lib/number-types.ts';
import {showToast} from '#lib/stores.ts';

const ELEVATION_SOURCE_NAMES: Record<ElevationSource, string> = {
    swisstopo: 'swisstopo',
    mapbox: 'Mapbox',
};

/**
 * The values of the location form that are filled in by a lookup.
 */
export interface LocationFormValues {
    readonly countryCode: string;
    readonly elevation: i53 | null;
}

export interface LocationAutofillOptions {
    /**
     * Return the current country code and elevation of the form, to determine whether a lookup
     * replaces the user's own values.
     */
    readonly getValues: () => LocationFormValues;
    /** Set the looked up details of the latest position in the form. */
    readonly fill: (details: LocationDetails) => void;
    /** Called when a lookup starts (`true`), and when the latest lookup is done (`false`). */
    readonly onPendingChange?: (pending: boolean) => void;
    /** The lookup to use instead of {@link lookupLocationDetails} (for tests). */
    readonly lookup?: typeof lookupLocationDetails;
}

/**
 * Fills in the country code and elevation of the location form when the user changes the position
 * (but not for the initial position of an existing location, since lookups are only started
 * explicitly).
 *
 * - A new lookup cancels a pending lookup for a previous position, so only the latest position's
 *   details are filled in.
 * - A toast is only shown when replacing the user's own values (stored with the location or
 *   entered by hand) with different values, so that repeatedly moving the marker doesn't show a
 *   toast every time. Filling in empty fields or replacing previously looked up values happens
 *   silently.
 * - If the lookup fails (or times out), a warning toast is shown and the values are kept.
 */
export class LocationAutofill {
    private readonly _lookup: typeof lookupLocationDetails;

    // The values last filled in by a lookup. Other values are the user's own values.
    private _autoFilledCountryCode: string | undefined;
    private _autoFilledElevation: i53 | undefined;

    // Aborts the pending lookup (if any)
    private _lookupController: AbortController | undefined;

    // The latest lookup, which never rejects
    private _pendingLookup: Promise<void> = Promise.resolve();
    private _pending = false;

    public constructor(private readonly _options: LocationAutofillOptions) {
        this._lookup = _options.lookup ?? lookupLocationDetails;
    }

    /**
     * Look up and fill in the details of the position.
     *
     * Cancels a pending lookup for a previous position, also if the new position is not valid (e.g.
     * when clearing the coordinates).
     */
    public lookUp(position: PartialPosition): void {
        this._lookupController?.abort();
        if (!isValidPos(position)) {
            this._setPending(false);
            return;
        }
        const controller = new AbortController();
        this._lookupController = controller;
        this._setPending(true);
        this._pendingLookup = this._lookUpAndFill(position, controller.signal).finally(() => {
            // A lookup replaced by a newer one doesn't end the pending state
            if (this._lookupController === controller) {
                this._setPending(false);
            }
        });
    }

    /**
     * Wait for the pending lookup (if any) to be filled in. Never rejects.
     */
    public settled(): Promise<void> {
        return this._pendingLookup;
    }

    /**
     * Cancel the pending lookup (if any).
     */
    public cancel(): void {
        this._lookupController?.abort();
        this._setPending(false);
    }

    private _setPending(pending: boolean): void {
        if (pending !== this._pending) {
            this._pending = pending;
            this._options.onPendingChange?.(pending);
        }
    }

    private async _lookUpAndFill(position: Position, signal: AbortSignal): Promise<void> {
        let details: LocationDetails;
        try {
            details = await this._lookup(position.lng, position.lat, signal);
        } catch (error) {
            if (signal.aborted) {
                return;
            }
            console.error('Could not look up the country code and elevation', error);
            const translator = get(i18n);
            showToast({
                message: translator.t('location.error--lookup-failed'),
                severity: 'warning',
                icon: 'fa-triangle-exclamation',
            });
            return;
        }
        if (signal.aborted) {
            return;
        }

        // Determine whether the user's own values are replaced (with different values)
        const {countryCode, elevation} = this._options.getValues();
        const replacesOwnCountryCode =
            details.countryCode !== undefined &&
            countryCode !== '' &&
            countryCode !== this._autoFilledCountryCode &&
            countryCode !== details.countryCode;
        const replacesOwnElevation =
            elevation !== null &&
            elevation !== this._autoFilledElevation &&
            elevation !== details.elevation;

        // Fill in the values (at sea, there is no country code)
        this._options.fill(details);
        this._autoFilledElevation = details.elevation;
        if (details.countryCode !== undefined) {
            this._autoFilledCountryCode = details.countryCode;
        }

        if (replacesOwnCountryCode || replacesOwnElevation) {
            showReplacedToast(details);
        }
    }
}

/**
 * Show a toast with the looked up details that replaced the user's own values.
 */
function showReplacedToast(details: LocationDetails): void {
    const translator = get(i18n);
    const elevation = `${details.elevation} ${translator.t('common.unit--m-asl')}`;
    const source = ELEVATION_SOURCE_NAMES[details.elevationSource];
    showToast({
        message:
            details.countryCode === undefined
                ? translator.t('location.prose--lookup-success-elevation', {elevation, source})
                : translator.t('location.prose--lookup-success', {
                      countryCode: details.countryCode,
                      elevation,
                      source,
                  }),
        severity: 'success',
        icon: 'fa-wand-magic-sparkles',
    });
}
