import {expect, type Page} from '@playwright/test';

/**
 * Log in by setting the user name cookie.
 */
export async function logIn(page: Page): Promise<void> {
    await page
        .context()
        .addCookies([{name: 'user_name', value: 'Chrigel', domain: 'localhost', path: '/'}]);
}

/**
 * Open the form for adding a flight, with mocked API responses for the page data.
 *
 * The locations are passed as returned by the locations API.
 */
export async function openFlightForm(
    page: Page,
    {locations = []}: {locations?: readonly object[]} = {},
): Promise<void> {
    await page.route('/api/v1/flights', (route) =>
        route.fulfill({json: {flights: [], locations: {}}}),
    );
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: []}}));
    await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations}}));
    await logIn(page);
    await page.goto('/flights/add/');
    await expect(page.locator('#comment')).toBeVisible();
}
