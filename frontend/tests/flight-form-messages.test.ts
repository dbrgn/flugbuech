import {expect, test, type Page} from '@playwright/test';

import type {i53} from '#lib/number-types.ts';

import {logIn} from './helpers';

/**
 * Open the form for editing the flight with ID 42 (and the specified number), with mocked API
 * responses for the page data and for submitting the form.
 */
async function openFlightEditForm(page: Page, flightNumber: i53 | undefined): Promise<void> {
    await page.route('/api/v1/flights', (route) =>
        route.fulfill({json: {flights: [], locations: {}}}),
    );
    await page.route('/api/v1/flights/42', (route) =>
        route.request().method() === 'POST'
            ? route.fulfill({status: 204})
            : route.fulfill({
                  json: {id: 42, number: flightNumber, hikeandfly: false, hasIgc: false},
              }),
    );
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: []}}));
    await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations: []}}));
    await logIn(page);
    await page.goto('/flights/42/edit/');
    await expect(page.locator('#number')).toHaveValue(flightNumber?.toString() ?? '');
}

test('updating a flight shows its number', async ({page}) => {
    await openFlightEditForm(page, 7);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('Flight 7 successfully updated')).toBeVisible();
});

test('updating a flight shows the submitted number', async ({page}) => {
    await openFlightEditForm(page, 7);
    await page.locator('#number').fill('8');
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('Flight 8 successfully updated')).toBeVisible();
});

test('updating a flight without number shows its ID', async ({page}) => {
    await openFlightEditForm(page, undefined);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('Flight with ID 42 successfully updated')).toBeVisible();
});
