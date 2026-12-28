import {expect, test, type Page} from '@playwright/test';

import type {u53} from '#lib/number-types.ts';

import {logIn} from './helpers';

const MAPBOX_COUNTRY_URL = 'https://api.mapbox.com/v4/mapbox.country-boundaries-v1/tilequery/**';
const SWISSTOPO_HEIGHT_URL = 'https://api3.geo.admin.ch/rest/services/height?**';

/**
 * Mock the country and elevation lookups for a position in Switzerland, and count the lookups.
 *
 * The elevation lookups return the given heights in order (repeating the last one).
 */
async function mockSwissLookups(page: Page, heights = ['1589.3']): Promise<{count: u53}> {
    const lookups = {count: 0};
    await page.route(MAPBOX_COUNTRY_URL, (route) => {
        lookups.count++;
        return route.fulfill({
            json: {
                features: [{properties: {iso_3166_1: 'CH', worldview: 'all', disputed: 'false'}}],
            },
        });
    });
    let heightIndex = 0;
    await page.route(SWISSTOPO_HEIGHT_URL, (route) =>
        route.fulfill({json: {height: heights[Math.min(heightIndex++, heights.length - 1)]}}),
    );
    return lookups;
}

async function enterCoordinates(page: Page, lat: string, lng: string): Promise<void> {
    await page.locator('#lat').fill(lat);
    await enterLongitude(page, lng);
}

/**
 * Change only the longitude, which results in a single lookup (changing both coordinates of a valid
 * position results in a lookup per coordinate).
 */
async function enterLongitude(page: Page, lng: string): Promise<void> {
    await page.locator('#lng').fill(lng);
    await page.locator('#lng').press('Tab');
}

test('entering coordinates fills in the country code and elevation', async ({page}) => {
    await mockSwissLookups(page);
    await logIn(page);
    await page.goto('/locations/add/');
    await page.locator('#country').fill('DE');
    await page.locator('#elevation').fill('42');

    await enterCoordinates(page, '47.2846', '9.4116');

    await expect(page.locator('#country')).toHaveValue('CH');
    await expect(page.locator('#elevation')).toHaveValue('1589');
    await expect(page.getByRole('status')).toContainText(
        'Set from the marker position: country code CH, elevation 1589 m ASL (source: swisstopo)',
    );
});

test('filling in empty fields does not show a toast', async ({page}) => {
    await mockSwissLookups(page);
    await logIn(page);
    await page.goto('/locations/add/');

    await enterCoordinates(page, '47.2846', '9.4116');

    await expect(page.locator('#country')).toHaveValue('CH');
    await expect(page.locator('#elevation')).toHaveValue('1589');
    await expect(page.locator('.toasts .notification')).toHaveCount(0);
});

test('replacing entered values shows a toast once per manual edit', async ({page}) => {
    await mockSwissLookups(page, ['1589.3', '1600.4', '1700.2', '1800.1', '1900']);
    await logIn(page);
    await page.goto('/locations/add/');
    const toasts = page.locator('.toasts .notification');

    // Values filled in by a lookup are replaced without a toast
    await enterCoordinates(page, '47.2846', '9.4116');
    await expect(page.locator('#elevation')).toHaveValue('1589');
    await enterLongitude(page, '9.42');
    await expect(page.locator('#elevation')).toHaveValue('1600');
    await expect(toasts).toHaveCount(0);

    // Replacing a value entered by hand shows a toast
    await page.locator('#elevation').fill('42');
    await enterLongitude(page, '9.43');
    await expect(page.locator('#elevation')).toHaveValue('1700');
    await expect(toasts).toHaveCount(1);
    await toasts.getByRole('button', {name: 'Close'}).click();

    // ...but only once
    await enterLongitude(page, '9.44');
    await expect(page.locator('#elevation')).toHaveValue('1800');
    await expect(toasts).toHaveCount(0);

    // After another manual edit, a toast is shown again
    await page.locator('#country').fill('DE');
    await enterLongitude(page, '9.45');
    await expect(page.locator('#elevation')).toHaveValue('1900');
    await expect(toasts).toHaveCount(1);
});

test('replacing the stored values of a location shows a toast once', async ({page}) => {
    await mockSwissLookups(page, ['1589.3', '1600.4']);
    await page.route('/api/v1/locations/1', (route) =>
        route.fulfill({
            json: {
                id: 1,
                name: 'Ebenalp',
                countryCode: 'AT',
                elevation: 1600,
                coordinates: {lon: 9.4116, lat: 47.2846},
                flightCount: 0,
            },
        }),
    );
    await logIn(page);
    await page.goto('/locations/1/edit/');
    const toasts = page.locator('.toasts .notification');

    await enterLongitude(page, '9.42');
    await expect(page.locator('#country')).toHaveValue('CH');
    await expect(toasts).toHaveCount(1);
    await toasts.getByRole('button', {name: 'Close'}).click();

    await enterLongitude(page, '9.43');
    await expect(page.locator('#elevation')).toHaveValue('1600');
    await expect(toasts).toHaveCount(0);
});

test('loading an existing location does not look up its details', async ({page}) => {
    const lookups = await mockSwissLookups(page);
    await page.route('/api/v1/locations/1', (route) =>
        route.fulfill({
            json: {
                id: 1,
                name: 'Ebenalp',
                countryCode: 'AT',
                elevation: 1600,
                coordinates: {lon: 9.4116, lat: 47.2846},
                flightCount: 0,
            },
        }),
    );
    await logIn(page);
    await page.goto('/locations/1/edit/');
    await expect(page.locator('#lat')).toHaveValue('47.2846');

    // Give a (wrong) lookup the chance to happen
    await page.waitForTimeout(1000);
    expect(lookups.count).toBe(0);
    await expect(page.locator('#country')).toHaveValue('AT');
    await expect(page.locator('#elevation')).toHaveValue('1600');
});

test('a failed lookup shows a warning and keeps the values', async ({page}) => {
    await page.route(MAPBOX_COUNTRY_URL, (route) => route.fulfill({status: 500}));
    await logIn(page);
    await page.goto('/locations/add/');
    await page.locator('#country').fill('DE');
    await page.locator('#elevation').fill('42');

    await enterCoordinates(page, '47.2846', '9.4116');

    await expect(page.getByRole('status')).toContainText(
        'Could not determine the country code and elevation of the marker position',
    );
    await expect(page.locator('#country')).toHaveValue('DE');
    await expect(page.locator('#elevation')).toHaveValue('42');
});

/**
 * Mock the lookups for a position in Switzerland, with the country lookup delayed until the
 * returned function is called.
 */
async function mockDelayedSwissLookups(page: Page): Promise<() => void> {
    let respond: () => void = () => undefined;
    const responseReleased = new Promise<void>((resolve) => (respond = resolve));
    await page.route(MAPBOX_COUNTRY_URL, async (route) => {
        await responseReleased;
        await route.fulfill({
            json: {
                features: [{properties: {iso_3166_1: 'CH', worldview: 'all', disputed: 'false'}}],
            },
        });
    });
    await page.route(SWISSTOPO_HEIGHT_URL, (route) => route.fulfill({json: {height: '1589.3'}}));
    return respond;
}

test('submitting during a lookup submits the looked up values', async ({page}) => {
    const respond = await mockDelayedSwissLookups(page);
    await page.route('/api/v1/locations/', (route) => route.fulfill({status: 201}));
    await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations: []}}));
    await logIn(page);
    await page.goto('/locations/add/');
    await page.locator('#name').fill('Ebenalp');
    await page.locator('#country').fill('DE');
    await page.locator('#elevation').fill('42');
    await enterCoordinates(page, '47.2846', '9.4116');

    const submitRequest = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/locations/'),
    );
    await page.getByRole('button', {name: 'Submit'}).click();

    // While waiting for the lookup, the form is inert (so that the position can't change)
    await expect(page.locator('form')).toHaveAttribute('inert');
    respond();
    expect((await submitRequest).postDataJSON()).toEqual({
        name: 'Ebenalp',
        countryCode: 'CH',
        elevation: 1589,
        coordinates: {lat: 47.2846, lon: 9.4116},
    });
});

test('submitting during a lookup with empty fields submits with a single click', async ({page}) => {
    const respond = await mockDelayedSwissLookups(page);
    await page.route('/api/v1/locations/', (route) => route.fulfill({status: 201}));
    await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations: []}}));
    await logIn(page);
    await page.goto('/locations/add/');
    await page.locator('#name').fill('Ebenalp');
    await enterCoordinates(page, '47.2846', '9.4116');

    // The required country code and elevation are still empty while the lookup is pending
    const submitRequest = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/locations/'),
    );
    await page.getByRole('button', {name: 'Submit'}).click();
    respond();
    expect((await submitRequest).postDataJSON()).toEqual({
        name: 'Ebenalp',
        countryCode: 'CH',
        elevation: 1589,
        coordinates: {lat: 47.2846, lon: 9.4116},
    });
});

test('the country code and elevation show a spinner during a lookup', async ({page}) => {
    const respond = await mockDelayedSwissLookups(page);
    await logIn(page);
    await page.goto('/locations/add/');
    const loadingFields = page.locator('.control.is-loading');
    await expect(page.locator('#country')).toBeVisible();
    await expect(loadingFields).toHaveCount(0);

    await enterCoordinates(page, '47.2846', '9.4116');
    await expect(loadingFields.locator('#country')).toBeVisible();
    await expect(loadingFields.locator('#elevation')).toBeVisible();

    respond();
    await expect(page.locator('#country')).toHaveValue('CH');
    await expect(loadingFields).toHaveCount(0);
});

test('leaving the form during a lookup does not submit it', async ({page}) => {
    const respond = await mockDelayedSwissLookups(page);
    let submitted = false;
    await page.route('/api/v1/locations/', (route) => {
        submitted = true;
        return route.fulfill({status: 201});
    });
    await logIn(page);
    await page.goto('/locations/add/');
    await page.locator('#name').fill('Ebenalp');
    await page.locator('#country').fill('CH');
    await page.locator('#elevation').fill('1600');
    await enterCoordinates(page, '47.2846', '9.4116');
    await page.getByRole('button', {name: 'Submit'}).click();

    // Leave the form while waiting for the lookup (confirming that the changes are discarded)
    page.on('dialog', (dialog) => void dialog.accept());
    await page
        .getByRole('navigation', {name: 'main navigation'})
        .getByRole('link', {name: 'Home'})
        .click();
    await expect(page).toHaveURL('/');
    respond();

    // Give the (discarded) submission the chance to happen
    await page.waitForTimeout(1000);
    expect(submitted).toBe(false);
    await expect(page).toHaveURL('/');
});

test('clearing the coordinates during a lookup discards its result', async ({page}) => {
    const respond = await mockDelayedSwissLookups(page);
    await logIn(page);
    await page.goto('/locations/add/');
    await page.locator('#country').fill('DE');
    await page.locator('#elevation').fill('42');
    const lookupRequest = page.waitForRequest(MAPBOX_COUNTRY_URL);
    await enterCoordinates(page, '47.2846', '9.4116');
    await lookupRequest;

    await enterCoordinates(page, '', '');
    respond();

    // Give the discarded result the chance to be applied
    await page.waitForTimeout(1000);
    await expect(page.locator('#country')).toHaveValue('DE');
    await expect(page.locator('#elevation')).toHaveValue('42');
});

test('submitting during a stalled lookup submits after a timeout', async ({page}) => {
    // The country lookup never responds
    await page.route(MAPBOX_COUNTRY_URL, () => undefined);
    await page.route('/api/v1/locations/', (route) => route.fulfill({status: 201}));
    await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations: []}}));
    await logIn(page);
    await page.goto('/locations/add/');
    await page.locator('#name').fill('Ebenalp');
    await page.locator('#country').fill('CH');
    await page.locator('#elevation').fill('1600');
    await enterCoordinates(page, '47.2846', '9.4116');

    const submitRequest = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/locations/'),
    );
    await page.getByRole('button', {name: 'Submit'}).click();

    // After the lookup timeout, the warning is shown and the entered values are submitted
    await expect(page.getByRole('status')).toContainText(
        'Could not determine the country code and elevation of the marker position',
        {timeout: 15_000},
    );
    expect((await submitRequest).postDataJSON()).toEqual({
        name: 'Ebenalp',
        countryCode: 'CH',
        elevation: 1600,
        coordinates: {lat: 47.2846, lon: 9.4116},
    });
});
