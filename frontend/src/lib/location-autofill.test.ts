import {get} from 'svelte/store';
import {beforeEach, describe, expect, it, vi} from 'vitest';

import {unwrap} from '#lib/assert.ts';
import type {f64} from '#lib/number-types.ts';

import {LocationAutofill, type LocationFormValues} from './location-autofill';
import type {LocationDetails} from './location-lookup';
import {toasts} from './stores';

vi.mock('#lib/i18n.ts', async () => {
    const {readable} = await import('svelte/store');
    return {
        i18n: readable({
            t: (key: string, params?: object) =>
                params === undefined ? key : `${key} ${JSON.stringify(params)}`,
        }),
    };
});

const SWISS_DETAILS: LocationDetails = {
    countryCode: 'CH',
    elevation: 1589,
    elevationSource: 'swisstopo',
};
const POSITION = {lng: 9.4116, lat: 47.2846};

/**
 * A fake lookup, whose calls are resolved or rejected explicitly. Like the real lookup, it rejects
 * when aborted.
 */
function fakeLookup() {
    const calls: {
        resolve: (details: LocationDetails) => void;
        reject: (error: Error) => void;
    }[] = [];
    const lookup = vi.fn(
        (lng: f64, lat: f64, signal: AbortSignal) =>
            new Promise<LocationDetails>((resolve, reject) => {
                signal.addEventListener('abort', () => reject(new Error('Aborted')));
                calls.push({resolve, reject});
            }),
    );
    return {lookup, calls};
}

/**
 * Set up the auto-fill for a form with the given initial values.
 */
function setUp(initialValues: LocationFormValues = {countryCode: '', elevation: null}) {
    const form = {...initialValues};
    const {lookup, calls} = fakeLookup();
    const pendingChanges: boolean[] = [];
    const autofill = new LocationAutofill({
        getValues: () => form,
        fill: (details) => {
            form.elevation = details.elevation;
            if (details.countryCode !== undefined) {
                form.countryCode = details.countryCode;
            }
        },
        onPendingChange: (pending) => pendingChanges.push(pending),
        lookup,
    });

    /**
     * Look up the position and resolve the lookup with the given details.
     */
    async function lookUp(details: LocationDetails, position = POSITION): Promise<void> {
        autofill.lookUp(position);
        calls.at(-1)?.resolve(details);
        await autofill.settled();
    }

    return {form, autofill, lookup, calls, pendingChanges, lookUp};
}

function toastMessages(): string[] {
    return get(toasts).map((toast) => toast.message);
}

describe('LocationAutofill', () => {
    beforeEach(() => {
        toasts.set([]);
        vi.spyOn(console, 'error').mockImplementation(() => undefined);
    });

    it('fills in empty fields without a toast', async () => {
        const {form, lookup, lookUp} = setUp();
        await lookUp(SWISS_DETAILS);

        expect(lookup).toHaveBeenCalledWith(POSITION.lng, POSITION.lat, expect.any(AbortSignal));
        expect(form).toEqual({countryCode: 'CH', elevation: 1589});
        expect(toastMessages()).toEqual([]);
    });

    it('does not look up invalid positions', () => {
        const {autofill, lookup} = setUp();
        autofill.lookUp({lng: null, lat: 47});
        autofill.lookUp({lng: 9, lat: 91});
        expect(lookup).not.toHaveBeenCalled();
    });

    it('cancels a pending lookup when the position changes', async () => {
        const {form, autofill, calls} = setUp();
        autofill.lookUp(POSITION);
        autofill.lookUp({lng: 6.8694, lat: 45.9237});
        unwrap(calls[1]).resolve({countryCode: 'FR', elevation: 1044, elevationSource: 'mapbox'});
        await autofill.settled();

        // The first (cancelled) lookup is not filled in, even if it resolves
        unwrap(calls[0]).resolve(SWISS_DETAILS);
        await Promise.resolve();
        expect(form).toEqual({countryCode: 'FR', elevation: 1044});
        expect(toastMessages()).toEqual([]);
    });

    it('cancels a pending lookup when the position becomes invalid', async () => {
        const {form, autofill, calls} = setUp();
        autofill.lookUp(POSITION);
        const pending = autofill.settled();
        autofill.lookUp({lng: null, lat: null});
        unwrap(calls[0]).resolve(SWISS_DETAILS);
        await pending;

        expect(form).toEqual({countryCode: '', elevation: null});
    });

    it('cancels a pending lookup on cancel()', async () => {
        const {form, autofill, calls} = setUp();
        autofill.lookUp(POSITION);
        autofill.cancel();
        unwrap(calls[0]).resolve(SWISS_DETAILS);
        await autofill.settled();

        expect(form).toEqual({countryCode: '', elevation: null});
        expect(toastMessages()).toEqual([]);
    });

    it('shows a toast once per manual edit when replacing entered values', async () => {
        const {form, lookUp} = setUp({countryCode: 'DE', elevation: 42});

        // Replacing entered values shows a toast
        await lookUp(SWISS_DETAILS);
        expect(toastMessages()).toEqual([
            'location.prose--lookup-success {"countryCode":"CH","elevation":"1589 common.unit--m-asl","source":"swisstopo"}',
        ]);

        // Replacing looked up values doesn't
        await lookUp({...SWISS_DETAILS, elevation: 1600});
        expect(form.elevation).toBe(1600);
        expect(toastMessages()).toHaveLength(1);

        // After another manual edit, a toast is shown again
        form.elevation = 1234;
        await lookUp({...SWISS_DETAILS, elevation: 1700});
        expect(toastMessages()).toHaveLength(2);
    });

    it('does not show a toast if the values do not change', async () => {
        const {lookUp} = setUp({countryCode: 'CH', elevation: 1589});
        await lookUp(SWISS_DETAILS);
        expect(toastMessages()).toEqual([]);
    });

    it('keeps the country code at sea', async () => {
        const {form, lookUp} = setUp({countryCode: 'FR', elevation: 42});
        await lookUp({countryCode: undefined, elevation: 0, elevationSource: 'mapbox'});

        expect(form).toEqual({countryCode: 'FR', elevation: 0});
        expect(toastMessages()).toEqual([
            'location.prose--lookup-success-elevation {"elevation":"0 common.unit--m-asl","source":"Mapbox"}',
        ]);
    });

    it('shows a warning and keeps the values if the lookup fails', async () => {
        const {form, autofill, calls} = setUp({countryCode: 'DE', elevation: 42});
        autofill.lookUp(POSITION);
        unwrap(calls[0]).reject(new Error('HTTP 500'));

        // Waiting for the lookup doesn't reject
        await autofill.settled();
        expect(form).toEqual({countryCode: 'DE', elevation: 42});
        expect(get(toasts)).toEqual([
            expect.objectContaining({
                message: 'location.error--lookup-failed',
                severity: 'warning',
            }),
        ]);
    });

    describe('pending state', () => {
        it('is pending until the lookup is filled in', async () => {
            const {autofill, calls, pendingChanges} = setUp();
            autofill.lookUp(POSITION);
            expect(pendingChanges).toEqual([true]);

            unwrap(calls[0]).resolve(SWISS_DETAILS);
            await autofill.settled();
            expect(pendingChanges).toEqual([true, false]);
        });

        it('stays pending when a lookup is replaced by a newer one', async () => {
            const {autofill, calls, pendingChanges} = setUp();
            autofill.lookUp(POSITION);
            autofill.lookUp({lng: 6.8694, lat: 45.9237});
            // Let the replaced (aborted) lookup finish
            await new Promise((resolve) => setTimeout(resolve, 0));
            expect(pendingChanges).toEqual([true]);

            unwrap(calls[1]).resolve(SWISS_DETAILS);
            await autofill.settled();
            expect(pendingChanges).toEqual([true, false]);
        });

        it('ends when the lookup fails', async () => {
            const {autofill, calls, pendingChanges} = setUp();
            autofill.lookUp(POSITION);
            unwrap(calls[0]).reject(new Error('HTTP 500'));
            await autofill.settled();
            expect(pendingChanges).toEqual([true, false]);
        });

        it('ends when the position becomes invalid or the lookup is cancelled', async () => {
            const {autofill, pendingChanges} = setUp();
            autofill.lookUp(POSITION);
            autofill.lookUp({lng: null, lat: null});
            expect(pendingChanges).toEqual([true, false]);

            autofill.lookUp(POSITION);
            autofill.cancel();
            await autofill.settled();
            expect(pendingChanges).toEqual([true, false, true, false]);
        });
    });
});
