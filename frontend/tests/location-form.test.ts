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
