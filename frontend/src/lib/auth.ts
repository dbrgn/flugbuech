import {goto} from '$app/navigation';
import {resolve} from '$app/paths';
import type {ResolvedPathname} from '$app/types';

import type {LoginState} from './stores';

export function getLoginUrl(redirectUrl?: string): ResolvedPathname {
    return redirectUrl !== undefined
        ? resolve(`/auth/login/?redirect=${encodeURI(redirectUrl)}`)
        : resolve('/auth/login/');
}

export function requireLogin(loginState: LoginState | undefined, redirectUrl: string): void {
    if (loginState?.username === undefined) {
        // Not logged in
        goto(getLoginUrl(redirectUrl));
    }
}
