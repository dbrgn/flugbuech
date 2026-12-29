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

for (const {item, data, url} of [
    {item: 'glider', data: {gliders: [GLIDER]}, url: '/api/v1/gliders/1'},
    {
        item: 'flight',
        data: {flights: [{id: 1, number: 1, hikeandfly: false, hasIgc: false}], locations: {}},
        url: '/api/v1/flights/1/',
    },
    {
        item: 'location',
        data: {
            locations: [
                {id: 1, name: 'Brunni', countryCode: 'CH', elevation: 1600, flightCount: 0},
            ],
        },
        url: '/api/v1/locations/1',
    },
]) {
    test(`deleting a ${item} can be retried after a network error`, async ({page}) => {
        const pageErrors: Error[] = [];
        page.on('pageerror', (error) => pageErrors.push(error));
        await page.route(`/api/v1/${item}s`, (route) => route.fulfill({json: data}));
        const retry = Promise.withResolvers<void>();
        await page.route(url, async (route) => {
            await retry.promise;
            await route.fulfill({status: 204});
        });
        await page.route(url, (route) => route.abort(), {times: 1});
        await logIn(page);
        await page.goto(`/${item}s/`);

        const remove = page.getByRole('button', {name: `Delete ${item}`});
        const dialog = page.locator('.modal.is-active');
        const confirm = dialog.getByRole('button', {name: 'Yes, delete'});
        await remove.click();
        await confirm.click();
        await expect(dialog).toContainText(`The ${item} could not be deleted`);
        await dialog.getByRole('button', {name: 'close'}).click();

        await remove.click();
        const cancel = dialog.getByRole('button', {name: 'No, cancel'});
        await expect(cancel).toBeEnabled();
        await expect(confirm).toBeEnabled();
        await confirm.click();
        try {
            await expect(cancel).toBeDisabled();
        } finally {
            retry.resolve();
        }
        await expect(page.getByText('successfully deleted')).toBeVisible();
        expect(pageErrors).toEqual([]);
    });
}
