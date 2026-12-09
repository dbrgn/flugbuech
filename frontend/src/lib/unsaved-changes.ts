import {get} from 'svelte/store';

import {i18n} from '#lib/i18n.ts';

import {beforeNavigate} from '$app/navigation';

/**
 * Warn the user before leaving a form with unsaved changes.
 *
 * The form is considered dirty if the value returned by `getState` differs (by JSON comparison)
 * from the last clean state. The state should therefore only contain JSON-serializable values.
 * The clean state is initially the state when this function is called, and is updated when the
 * form is saved or when the user agrees to discard the changes.
 *
 * - Navigations started within the app (links, back/forward, `goto`) show a confirmation dialog.
 *   This includes links that cause a full page load (e.g. with `data-sveltekit-reload`).
 * - Navigations that unload the page outside of the app's control (reload, closing the tab,
 *   entering a URL) trigger the browser's native "leave site?" dialog.
 *
 * Must be called during component initialization, after the form values have been initialized.
 * Call `markSaved` after a successful submission, so that the subsequent `goto` is not blocked.
 * The form must not be editable while it is being submitted, otherwise edits made during the
 * submission would be considered saved.
 */
export function guardUnsavedChanges(getState: () => unknown): {markSaved: () => void} {
    let cleanState = JSON.stringify(getState());

    beforeNavigate((navigation) => {
        const state = JSON.stringify(getState());
        if (state === cleanState) {
            return;
        }

        // For 'leave' navigations, cancelling triggers the browser's native dialog. A custom
        // `confirm()` is not allowed while the page is unloading.
        if (navigation.type === 'leave') {
            navigation.cancel();
            return;
        }

        const translator = get(i18n);
        if (!confirm(translator.t('common.prose--unsaved-changes'))) {
            navigation.cancel();
            return;
        }

        // The user agreed to discard the current changes. Don't ask again if the navigation turns
        // into a full page load (e.g. after a new deployment was detected), but do ask again if
        // the form stays open and is edited further.
        cleanState = state;
    });

    return {
        markSaved: () => {
            cleanState = JSON.stringify(getState());
        },
    };
}
