import {expect, test, type Page} from '@playwright/test';

import type {u53} from '#lib/number-types.ts';

import {logIn} from './helpers';

const GLIDER = {
    id: 1,
    name: 'Advance Xi (23)',
    manufacturer: 'Advance',
    model: 'Xi',
    stats: {flights: 0, seconds: 0, secondsComplete: true},
};

/**
 * Open the glider list and confirm deleting the glider, which the API answers with an error.
 */
async function deleteGliderWithError(page: Page, status: u53, reason: string): Promise<void> {
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [GLIDER]}}));
    await page.route('/api/v1/gliders/1', (route) =>
        route.fulfill({
            status,
            json: {error: {code: status, reason, description: 'Something went wrong'}},
        }),
    );
    await logIn(page);
    await page.goto('/gliders/');
    await page.getByRole('button', {name: 'Delete glider'}).click();
    await page.getByRole('button', {name: 'Yes, delete'}).click();
}

test('an expired session while deleting shows the login dialog', async ({page}) => {
    await deleteGliderWithError(page, 401, 'Unauthorized');

    const dialog = page.locator('.modal.is-active');
    await expect(dialog.getByRole('link', {name: 'Login'})).toBeVisible();
});

test('an API error while deleting can be closed', async ({page}) => {
    const pageErrors: Error[] = [];
    page.on('pageerror', (error) => pageErrors.push(error));
    await deleteGliderWithError(page, 500, 'InternalServerError');

    const dialog = page.locator('.modal.is-active');
    await expect(dialog).toContainText('Something went wrong');
    await dialog.getByRole('button', {name: 'close'}).click();
    await expect(dialog).toHaveCount(0);

    // The confirmation can be opened again
    await page.getByRole('button', {name: 'Delete glider'}).click();
    await expect(dialog.getByRole('button', {name: 'Yes, delete'})).toBeVisible();
    expect(pageErrors).toEqual([]);
});
