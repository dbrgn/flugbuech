import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';

import {unwrap} from '#lib/assert.ts';

import {beforeNavigate} from '$app/navigation';

import {guardUnsavedChanges} from './unsaved-changes';

vi.mock('$app/navigation', () => ({beforeNavigate: vi.fn()}));

vi.mock('#lib/i18n.ts', async () => {
    const {readable} = await import('svelte/store');
    return {i18n: readable({t: (key: string) => key})};
});

// The navigation object passed to `beforeNavigate` callbacks
type Navigation = Parameters<Parameters<typeof beforeNavigate>[0]>[0];

/**
 * Set up the guard for a form with a single `value` field.
 *
 * Returns the form state, the guard, and a function to simulate a navigation, which returns
 * whether the navigation was cancelled.
 */
function setUpGuard(initialValue: string) {
    const form = {value: initialValue};
    const guard = guardUnsavedChanges(() => [form.value]);

    // Capture the callback registered by the guard
    const callback = unwrap(vi.mocked(beforeNavigate).mock.calls[0])[0];
    function navigate(type: Navigation['type'] = 'link'): boolean {
        let cancelled = false;
        // Note: The guard only uses `type` and `cancel`
        const navigation = {
            type,
            cancel: () => {
                cancelled = true;
            },
        };
        callback(navigation as unknown as Navigation);
        return cancelled;
    }

    return {form, guard, navigate};
}

describe('guardUnsavedChanges', () => {
    const confirm = vi.fn<(message: string) => boolean>();

    beforeEach(() => {
        vi.stubGlobal('confirm', confirm);
    });

    afterEach(() => {
        vi.resetAllMocks();
        vi.unstubAllGlobals();
    });

    it('does not ask when the form is unchanged', () => {
        const {navigate} = setUpGuard('initial');

        expect(navigate()).toBe(false);
        expect(confirm).not.toHaveBeenCalled();
    });

    it('does not ask when a change was reverted', () => {
        const {form, navigate} = setUpGuard('initial');
        form.value = 'changed';
        form.value = 'initial';

        expect(navigate()).toBe(false);
        expect(confirm).not.toHaveBeenCalled();
    });

    it('cancels the navigation when the user does not confirm', () => {
        const {form, navigate} = setUpGuard('initial');
        form.value = 'changed';
        confirm.mockReturnValue(false);

        expect(navigate()).toBe(true);
        expect(confirm).toHaveBeenCalledWith('common.prose--unsaved-changes');
    });

    it('allows the navigation when the user confirms', () => {
        const {form, navigate} = setUpGuard('initial');
        form.value = 'changed';
        confirm.mockReturnValue(true);

        expect(navigate()).toBe(false);
        expect(confirm).toHaveBeenCalledOnce();
    });

    it('guards further changes after the user confirmed leaving', () => {
        const {form, navigate} = setUpGuard('initial');
        form.value = 'changed';
        confirm.mockReturnValue(true);
        navigate();
        confirm.mockClear();

        // The confirmed state doesn't ask again (e.g. if the navigation turns into a full page load)
        expect(navigate()).toBe(false);
        expect(confirm).not.toHaveBeenCalled();

        // If the form stays open, further changes ask again
        form.value = 'changed again';
        confirm.mockReturnValue(false);
        expect(navigate()).toBe(true);
        expect(confirm).toHaveBeenCalledOnce();
    });

    it('uses the native dialog for navigations that unload the page', () => {
        const {form, navigate} = setUpGuard('initial');
        form.value = 'changed';

        // Cancelling a 'leave' navigation triggers the browser's native dialog
        expect(navigate('leave')).toBe(true);
        expect(confirm).not.toHaveBeenCalled();
    });

    it('does not ask after the form was saved, but guards further changes', () => {
        const {form, guard, navigate} = setUpGuard('initial');
        form.value = 'saved';
        guard.markSaved();

        expect(navigate('goto')).toBe(false);
        expect(confirm).not.toHaveBeenCalled();

        form.value = 'changed after saving';
        confirm.mockReturnValue(false);
        expect(navigate()).toBe(true);
    });
});
