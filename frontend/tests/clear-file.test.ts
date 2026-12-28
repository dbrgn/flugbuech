import {expect, test, type Page} from '@playwright/test';

import {logIn, openFlightForm} from './helpers';

/**
 * Select a file and clear the selection again, e.g. by canceling the file dialog in Chromium.
 */
async function selectAndClearFile(page: Page, name: string): Promise<void> {
    const input = page.locator('input[type=file]');
    const fileName = page.locator('.file-name');
    await expect(fileName).toContainText('No file selected');
    await input.setInputFiles({name, mimeType: 'text/plain', buffer: Buffer.from('content')});
    await expect(fileName).toContainText(name);
    await input.setInputFiles([]);
    await expect(fileName).toContainText('No file selected');
}

test('the selected IGC file can be cleared in the flight form', async ({page}) => {
    await page.route('/api/v1/flights/add/process_igc', (route) =>
        route.fulfill({json: {type: 'success', trackDistance: 0}}),
    );
    await openFlightForm(page);
    await selectAndClearFile(page, 'flight.igc');

    // The cleared file is not submitted
    const requestPromise = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/flights/'),
    );
    await page.route('/api/v1/flights/', (route) => route.fulfill({status: 201}));
    await page.locator('button[type=submit]').click();
    expect((await requestPromise).postDataJSON()).not.toHaveProperty('igcData');
});

test('the selected CSV file can be cleared in the import', async ({page}) => {
    await logIn(page);
    await page.goto('/flights/import/csv/');
    await selectAndClearFile(page, 'flights.csv');
});
