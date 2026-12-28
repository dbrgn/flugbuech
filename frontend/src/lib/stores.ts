import {writable} from 'svelte/store';

import type {u53} from '#lib/number-types.ts';

import {getCookiesMap} from './cookies';

// Flashes

export interface Flash {
    readonly message: string;
    readonly severity: 'info' | 'success' | 'warning' | 'error';
    readonly icon?: `fa-${string}`;
}

export const flashes = writable<Flash[]>([]);

export function addFlash(flash: Flash): void {
    flashes.update((f) => [...f, flash]);
}

// Toasts: Short-lived messages shown on top of the current page

const TOAST_DURATION_MS = 6000;

export interface Toast extends Flash {
    readonly id: u53;
}

export const toasts = writable<Toast[]>([]);

let nextToastId = 0;

/**
 * Show a toast, which is dismissed automatically after a few seconds.
 */
export function showToast(toast: Flash): void {
    const id = nextToastId++;
    toasts.update((t) => [...t, {...toast, id}]);
    setTimeout(() => dismissToast(id), TOAST_DURATION_MS);
}

export function dismissToast(id: u53): void {
    toasts.update((t) => t.filter((toast) => toast.id !== id));
}

// Login state

export interface LoginState {
    /**
     * The username indicates (with some certainty) whether or not we are logged in.
     */
    readonly username: string | undefined;
}

/**
 * Store containing global user login state
 */
export const loginState = writable<LoginState | undefined>();

/**
 * Refresh the login state based on cookies.
 */
export function refreshLoginState() {
    const cookies = getCookiesMap(document.cookie);
    loginState.set({username: cookies['user_name']});
}
