import {expect, test, type Page} from '@playwright/test';

import {unwrap} from '#lib/assert.ts';

import {logIn, openFlightForm} from './helpers';

const LOCATIONS = [
    {id: 1, name: 'Chamonix', countryCode: 'FR', elevation: 2300, flightCount: 0},
    {id: 2, name: 'Grüsch-Danusa', countryCode: 'CH', elevation: 1630, flightCount: 0},
    {id: 3, name: 'Niesen', countryCode: 'CH', elevation: 2336, flightCount: 0},
];

/**
 * Submit the form and return the IDs of the submitted launch and landing sites.
 */
async function submitSites(page: Page): Promise<{launchSite: unknown; landingSite: unknown}> {
    await page.route('/api/v1/flights/', (route) => route.fulfill({status: 201}));
    const submitRequest = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/flights/'),
    );
    await page.getByRole('button', {name: 'Submit'}).click();
    const body = (await submitRequest).postDataJSON() as Record<string, unknown>;
    return {launchSite: body.launchSite, landingSite: body.landingSite};
}

test('locations can be searched and selected', async ({page}) => {
    await openFlightForm(page, {locations: LOCATIONS});
    const launchSite = page.locator('#launchSite');
    const landingSite = page.locator('#landingSite');

    // Typing filters by name, ignoring case and diacritics
    await launchSite.fill('grusch');
    const options = page.getByRole('listbox').getByRole('option');
    await expect(options).toHaveText([/Grüsch-Danusa/]);
    await options.first().click();
    await expect(launchSite).toHaveValue('Grüsch-Danusa');
    // The elevation of the selected location is shown next to its name
    await expect(page.getByText('1630 m')).toBeVisible();

    // Selecting with the keyboard, filtered by country code and name
    await landingSite.fill('ch nie');
    await expect(options).toHaveText([/Niesen/]);
    await landingSite.press('Enter');
    await expect(landingSite).toHaveValue('Niesen');

    expect(await submitSites(page)).toEqual({launchSite: 2, landingSite: 3});
});

test('typed text without a selection is discarded', async ({page}) => {
    await openFlightForm(page, {locations: LOCATIONS});
    const launchSite = page.locator('#launchSite');

    await launchSite.fill('Niesen');
    await page
        .getByRole('listbox')
        .getByRole('option', {name: /Niesen/})
        .click();

    // Text that doesn't match any location shows a hint and is reverted on leaving the field
    await launchSite.fill('unknown');
    await expect(page.getByText('No matching location')).toBeVisible();
    await launchSite.press('Escape');
    await expect(launchSite).toHaveValue('Niesen');

    expect((await submitSites(page)).launchSite).toBe(3);
});

test('clearing the text deselects the location', async ({page}) => {
    await openFlightForm(page, {locations: LOCATIONS});
    const launchSite = page.locator('#launchSite');

    await launchSite.fill('Chamonix');
    await page
        .getByRole('listbox')
        .getByRole('option', {name: /Chamonix/})
        .click();
    await launchSite.fill('');
    await page.locator('#comment').click();
    await expect(launchSite).toHaveValue('');

    expect((await submitSites(page)).launchSite).toBeUndefined();
});

test('the toggle button shows all locations', async ({page}) => {
    await openFlightForm(page, {locations: LOCATIONS});

    await page.getByRole('button', {name: 'Show locations'}).first().click();
    await expect(page.getByRole('listbox').getByRole('option')).toHaveText([
        /Chamonix/,
        /Grüsch-Danusa/,
        /Niesen/,
    ]);
});

test('locations detected in the IGC file are filled in', async ({page}) => {
    const position = {pos: {lng: 7.65, lat: 46.65}, alt: 2300, timeHms: [12, 0, 0]};
    await page.route('/api/v1/flights/add/process_igc', (route) =>
        route.fulfill({
            json: {
                type: 'success',
                trackDistance: 12,
                launch: {...position, locationId: 3},
                landing: {...position, locationId: 1},
            },
        }),
    );
    await openFlightForm(page, {locations: LOCATIONS});

    // Note: The IGC processing is mocked, so the file content doesn't matter
    await page.locator('#igcFile').setInputFiles('tests/fixtures/flight.igc');
    await expect(page.locator('#launchSite')).toHaveValue('Niesen');
    await expect(page.locator('#landingSite')).toHaveValue('Chamonix');
});

test('selecting the selected location again keeps it', async ({page}) => {
    await openFlightForm(page, {locations: LOCATIONS});
    const launchSite = page.locator('#launchSite');
    const option = page.getByRole('listbox').getByRole('option', {name: /Niesen/});

    await launchSite.fill('Niesen');
    await option.click();
    await page.getByRole('button', {name: 'Show locations'}).first().click();
    await option.click();
    await expect(launchSite).toHaveValue('Niesen');

    expect((await submitSites(page)).launchSite).toBe(3);
});

test('typed text is discarded when the focus leaves without a click or key press', async ({
    page,
}) => {
    await openFlightForm(page, {locations: LOCATIONS});
    const launchSite = page.locator('#launchSite');

    await launchSite.fill('Niesen');
    await page
        .getByRole('listbox')
        .getByRole('option', {name: /Niesen/})
        .click();

    // E.g. hiding the keyboard on iOS blurs the input without any other event
    await launchSite.fill('unknown');
    await launchSite.evaluate((input) => input.blur());
    await expect(launchSite).toHaveValue('Niesen');
    await expect(page.getByRole('listbox')).toBeHidden();
});

test('editing a flight shows its locations', async ({page}) => {
    const flightLocation = ({id, name, countryCode, elevation}: (typeof LOCATIONS)[number]) => ({
        id,
        name,
        countryCode,
        elevation,
    });
    await page.route('/api/v1/flights', (route) =>
        route.fulfill({json: {flights: [], locations: {}}}),
    );
    await page.route('/api/v1/flights/42', (route) =>
        route.request().method() === 'POST'
            ? route.fulfill({status: 204})
            : route.fulfill({
                  json: {
                      id: 42,
                      hikeandfly: false,
                      hasIgc: false,
                      launchAt: flightLocation(unwrap(LOCATIONS[2])),
                      landingAt: flightLocation(unwrap(LOCATIONS[0])),
                  },
              }),
    );
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: []}}));
    await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations: LOCATIONS}}));
    await logIn(page);
    await page.goto('/flights/42/edit/');

    await expect(page.locator('#launchSite')).toHaveValue('Niesen');
    await expect(page.locator('#landingSite')).toHaveValue('Chamonix');

    // Submitting without changes keeps the locations
    const submitRequest = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/flights/42'),
    );
    await page.getByRole('button', {name: 'Submit'}).click();
    const body = (await submitRequest).postDataJSON() as Record<string, unknown>;
    expect({launchSite: body.launchSite, landingSite: body.landingSite}).toEqual({
        launchSite: 3,
        landingSite: 1,
    });
});

test('selecting the selected location after clearing the text keeps it', async ({page}) => {
    await openFlightForm(page, {locations: LOCATIONS});
    const launchSite = page.locator('#launchSite');
    const option = page.getByRole('listbox').getByRole('option', {name: /Niesen/});

    await launchSite.fill('Niesen');
    await option.click();
    await launchSite.fill('');
    await option.click();
    await expect(launchSite).toHaveValue('Niesen');

    expect((await submitSites(page)).launchSite).toBe(3);
});

test('the keyboard highlight stays visible in a long list', async ({page}) => {
    const manyLocations = Array.from({length: 30}, (_, index) => ({
        id: index + 1,
        name: `Location ${String(index + 1).padStart(2, '0')}`,
        countryCode: 'CH',
        elevation: 1000,
        flightCount: 0,
    }));
    await openFlightForm(page, {locations: manyLocations});
    const launchSite = page.locator('#launchSite');

    await launchSite.fill('loc');
    for (let i = 0; i < 25; i++) {
        await launchSite.press('ArrowDown');
    }
    const highlighted = page.getByRole('listbox').locator('[data-highlighted]');
    await expect(highlighted).toHaveText(/Location 26/);
    await expect(highlighted).toBeInViewport();
});
