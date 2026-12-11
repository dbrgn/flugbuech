import {expect, test, type Page} from '@playwright/test';

import {logIn} from './helpers';

const MAPBOX_COUNTRY_URL = 'https://api.mapbox.com/v4/mapbox.country-boundaries-v1/tilequery/**';
const SWISSTOPO_HEIGHT_URL = 'https://api3.geo.admin.ch/rest/services/height?**';

/**
 * Mock the country and elevation lookups for a position in Switzerland, and count the lookups.
 */
async function mockSwissLookups(page: Page): Promise<{count: number}> {
    const lookups = {count: 0};
    await page.route(MAPBOX_COUNTRY_URL, (route) => {
        lookups.count++;
        return route.fulfill({
            json: {features: [{properties: {iso_3166_1: 'CH', worldview: 'all'}}]},
        });
    });
    await page.route(SWISSTOPO_HEIGHT_URL, (route) => route.fulfill({json: {height: '1589.3'}}));
    return lookups;
}

async function enterCoordinates(page: Page, lat: string, lng: string): Promise<void> {
    await page.locator('#lat').fill(lat);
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
            json: {features: [{properties: {iso_3166_1: 'CH', worldview: 'all'}}]},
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
    respond();
    expect((await submitRequest).postDataJSON()).toEqual({
        name: 'Ebenalp',
        countryCode: 'CH',
        elevation: 1589,
        coordinates: {lat: 47.2846, lon: 9.4116},
    });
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
