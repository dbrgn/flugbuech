import {initializeI18n} from '#lib/i18n.ts';
import {addFlash, refreshLoginState} from '#lib/stores.ts';

import {goto} from '$app/navigation';
import {resolve} from '$app/paths';

import {apiLogout} from './api';

export async function load({fetch}): Promise<void> {
    await apiLogout(fetch);

    const {i18n} = initializeI18n();

    // Logout successful! Add flash.
    addFlash({
        message: i18n.t('auth.prose--logged-out'),
        severity: 'success',
        icon: 'fa-circle-check',
    });

    // Refresh login state
    refreshLoginState();

    // Redirect to home
    await goto(resolve('/'), {invalidateAll: true, replaceState: true});
}
