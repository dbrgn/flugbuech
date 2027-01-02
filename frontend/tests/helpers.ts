import {expect, type BrowserContext, type Locator, type Page} from '@playwright/test';

/**
 * The value cell of the table row with the given header, e.g. on the flight or glider page.
 */
export function tableValue(table: Locator, header: string): Locator {
    const escaped = header.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&');
    return table
        .locator('tr')
        .filter({
            has: table.page().locator('th', {hasText: new RegExp(`^\\s*${escaped}\\s*$`, 'u')}),
        })
        .locator('td');
}

/**
 * Expect the table row with the given header to have the exact value, including non-breaking
 * spaces.
 */
export async function expectTableValue(
    table: Locator,
    header: string,
    value: string,
): Promise<void> {
    const cell = tableValue(table, header);
    await expect(cell).toHaveCount(1);
    expect(await cell.evaluate((node) => node.textContent?.trim())).toBe(value);
}

/**
 * Log in by setting the user name cookie.
 */
export async function logIn(page: Page): Promise<void> {
    await page
        .context()
        .addCookies([{name: 'user_name', value: 'Chrigel', domain: 'localhost', path: '/'}]);
}

/**
 * Log in, and mock the API responses for the page data of the form for adding a flight.
 *
 * The locations are passed as returned by the locations API.
 */
export async function mockFlightFormApi(
    context: BrowserContext,
    {locations = []}: {locations?: readonly object[]} = {},
): Promise<void> {
    await context.route('/api/v1/flights', (route) =>
        route.fulfill({json: {flights: [], locations: {}}}),
    );
    await context.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: []}}));
    await context.route('/api/v1/locations', (route) => route.fulfill({json: {locations}}));
    await context.addCookies([
        {name: 'user_name', value: 'Chrigel', domain: 'localhost', path: '/'},
    ]);
}

/**
 * Open the form for adding a flight, with mocked API responses for the page data.
 *
 * The locations are passed as returned by the locations API.
 */
export async function openFlightForm(
    page: Page,
    options: {locations?: readonly object[]} = {},
): Promise<void> {
    await mockFlightFormApi(page.context(), options);
    await page.goto('/flights/add/');
    await expect(page.locator('#comment')).toBeVisible();
}

/**
 * Mock the profile API response, by default with CHF as default currency.
 */
export async function mockProfile(page: Page, profile: object = {}): Promise<void> {
    await page.route('/api/v1/profile', (route) =>
        route.fulfill({
            json: {
                username: 'Chrigel',
                email: 'chrigel@example.com',
                newsOptIn: false,
                defaultCurrency: 'CHF',
                costsWithoutCurrency: 0,
                ...profile,
            },
        }),
    );
}
