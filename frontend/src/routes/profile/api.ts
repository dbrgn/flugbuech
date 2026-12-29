import {error} from '@sveltejs/kit';
import {z} from 'zod';

import type {SvelteKitFetch} from '#lib';
import {apiPost, extractResponseError, type ApiSuccessOrError, extractApiError} from '#lib/api.ts';
import {AuthenticationError, ensureClientOrServerErrorCode} from '#lib/errors.ts';
import {numeric} from '#lib/zod-helpers.ts';

const SCHEMA_API_PROFILE = z.object({
    username: z.string(),
    email: z.string(),
    signedUp: z
        .string()
        .transform((datestring) => new Date(datestring))
        .optional(),
    newsOptIn: z.boolean(),
    /** Currency to preselect when entering costs (ISO 4217 code) */
    defaultCurrency: z.string().optional(),
    /** Number of glider and event costs with an unknown currency */
    costsWithoutCurrency: numeric.u53(),
});

export type Profile = z.infer<typeof SCHEMA_API_PROFILE>;

/**
 * Load profile from API.
 *
 * If the user is not logged in, redirect to the login page, which returns to {@link redirectPath}.
 */
export async function loadApiProfile(
    fetch: SvelteKitFetch,
    redirectPath = '/profile/',
): Promise<Profile> {
    const res = await fetch('/api/v1/profile');
    switch (res.status) {
        case 200:
            return SCHEMA_API_PROFILE.parse(await res.json());
        case 401:
            throw AuthenticationError.redirectToLogin(redirectPath);
        case 403:
            return error(403, `This is not your location, viewing not allowed`);
        default:
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not fetch profile from API: ${await extractResponseError(res)}`,
            );
    }
}

export interface ProfileUpdate {
    readonly newsOptIn?: boolean;
    readonly defaultCurrency?: string;
}

async function postProfileChange(
    url: string,
    data: Record<string, unknown>,
): Promise<ApiSuccessOrError> {
    const res = await apiPost(url, data);
    switch (res.status) {
        case 204:
            return {success: true};
        case 422: {
            try {
                const apiError = await extractApiError(res);
                return {
                    success: false,
                    errorReason: apiError.error.reason,
                    errorDescription: apiError.error.description,
                };
            } catch {
                throw error(
                    ensureClientOrServerErrorCode(res.status),
                    `Could not update profile: Unknown error response`,
                );
            }
        }
        default:
            throw error(
                ensureClientOrServerErrorCode(res.status),
                `Could not update profile: ${await extractResponseError(res)}`,
            );
    }
}

/**
 * Change profile.
 */
export async function apiUpdateProfile(changes: ProfileUpdate): Promise<ApiSuccessOrError> {
    return await postProfileChange('/api/v1/profile/', {...changes});
}

/**
 * Set the currency of all glider and event costs that don't have one yet.
 */
export async function apiSetMissingCostCurrencies(currency: string): Promise<ApiSuccessOrError> {
    return await postProfileChange('/api/v1/profile/set-missing-cost-currencies', {currency});
}
