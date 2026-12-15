import {expect, test} from '@playwright/test';

import {logIn} from './helpers';

for (const elevation of [-430, 8849]) {
    test(`a location with an elevation of ${elevation} m can be submitted`, async ({page}) => {
        await page.route('/api/v1/locations/', (route) => route.fulfill({status: 201}));
        await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations: []}}));
        await logIn(page);
        await page.goto('/locations/add/');
        await page.locator('#name').fill('Extreme');
        await page.locator('#country').fill('XX');
        await page.locator('#elevation').fill(String(elevation));

        const submitRequest = page.waitForRequest(
            (request) =>
                request.method() === 'POST' && request.url().endsWith('/api/v1/locations/'),
        );
        await page.getByRole('button', {name: 'Submit'}).click();
        expect((await submitRequest).postDataJSON()).toEqual({
            name: 'Extreme',
            countryCode: 'XX',
            elevation,
        });
    });
}

// Note: No combination of the entered coordinates is a valid position, so that no lookup (which
// would fill in the elevation) is started
for (const {description, values, error} of [
    {
        description: 'an elevation above the maximum',
        values: {'#elevation': '9001'},
        error: 'Elevation must be a whole number between -500 and 9000 m',
    },
    {
        description: 'a fractional elevation',
        values: {'#elevation': '1589.5'},
        error: 'Elevation must be a whole number between -500 and 9000 m',
    },
    {
        description: 'a latitude out of range',
        values: {'#elevation': '1000', '#lat': '91', '#lng': '9'},
        error: 'Latitude must be between -90 and 90',
    },
    {
        description: 'a longitude out of range',
        values: {'#elevation': '1000', '#lat': '47', '#lng': '-181'},
        error: 'Longitude must be between -180 and 180',
    },
]) {
    test(`a location with ${description} is not submitted`, async ({page}) => {
        let submitted = false;
        await page.route('/api/v1/locations/', (route) => {
            submitted = true;
            return route.fulfill({status: 201});
        });
        await logIn(page);
        await page.goto('/locations/add/');
        await page.locator('#name').fill('Invalid');
        await page.locator('#country').fill('CH');
        for (const [field, value] of Object.entries(values)) {
            await page.locator(field).fill(value);
        }

        await page.getByRole('button', {name: 'Submit'}).click();
        await expect(page.getByText(`Error: ${error}`)).toBeVisible();
        expect(submitted).toBe(false);
    });
}

for (const {description, field, otherValues, error} of [
    {
        description: 'an unparsable latitude (and no longitude)',
        field: '#lat',
        otherValues: {'#elevation': '1000'},
        error: 'Latitude must be between -90 and 90',
    },
    {
        description: 'an unparsable longitude (and no latitude)',
        field: '#lng',
        otherValues: {'#elevation': '1000'},
        error: 'Longitude must be between -180 and 180',
    },
    {
        description: 'an unparsable elevation',
        field: '#elevation',
        otherValues: {},
        error: 'Elevation must be a whole number between -500 and 9000 m',
    },
]) {
    test(`a location with ${description} is not submitted`, async ({page}) => {
        let submitted = false;
        await page.route('/api/v1/locations/', (route) => {
            submitted = true;
            return route.fulfill({status: 201});
        });
        await logIn(page);
        await page.goto('/locations/add/');
        await page.locator('#name').fill('Invalid');
        await page.locator('#country').fill('CH');
        for (const [otherField, value] of Object.entries(otherValues)) {
            await page.locator(otherField).fill(value);
        }
        // Note: `fill()` rejects text that is not a number for number inputs
        await page.locator(field).pressSequentially('1.e');

        await page.getByRole('button', {name: 'Submit'}).click();
        await expect(page.getByText(`Error: ${error}`)).toBeVisible();
        expect(submitted).toBe(false);
    });
}
