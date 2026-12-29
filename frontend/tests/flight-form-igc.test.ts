import {expect, test} from '@playwright/test';

import {openFlightForm} from './helpers';

test('flight form cannot be submitted while the IGC file is processed', async ({page}) => {
    let respond: () => void = () => undefined;
    const responseReleased = new Promise<void>((resolve) => (respond = resolve));
    await page.route('/api/v1/flights/add/process_igc', async (route) => {
        await responseReleased;
        await route.fulfill({json: {type: 'success', trackDistance: 42}});
    });
    await openFlightForm(page);

    // Note: The IGC processing is mocked, so the file content doesn't matter
    await page.locator('#igcFile').setInputFiles('tests/fixtures/flight.igc');
    const submitButton = page.getByRole('button', {name: 'Submit'});
    await expect(submitButton).toBeDisabled();

    respond();
    await expect(page.locator('#trackDistance')).toHaveValue('42.00');
    await expect(submitButton).toBeEnabled();
});

test('clearing the IGC file selection discards the pending processing', async ({page}) => {
    let respond: () => void = () => undefined;
    const responseReleased = new Promise<void>((resolve) => (respond = resolve));
    await page.route('/api/v1/flights/add/process_igc', async (route) => {
        await responseReleased;
        await route.fulfill({json: {type: 'success', trackDistance: 42}});
    });
    await page.route('/api/v1/flights/', (route) => route.fulfill({status: 201}));
    await openFlightForm(page);

    await page.locator('#igcFile').setInputFiles('tests/fixtures/flight.igc');
    const submitButton = page.getByRole('button', {name: 'Submit'});
    await expect(submitButton).toBeDisabled();

    // Selecting a non-IGC file shows an alert and clears the selection. The alert blocks the page,
    // so it must be handled before `setInputFiles` can complete.
    let alertShown = false;
    page.once('dialog', (dialog) => {
        alertShown = true;
        void dialog.accept();
    });
    await page.locator('#igcFile').setInputFiles('tests/fixtures/notes.txt');
    expect(alertShown).toBe(true);
    await expect(submitButton).toBeEnabled();

    // The late result of the discarded processing is ignored
    const processed = page.waitForResponse('/api/v1/flights/add/process_igc');
    respond();
    await processed;
    await expect(page.locator('#trackDistance')).toHaveValue('');

    // The discarded IGC file is not submitted
    const submitRequest = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/flights/'),
    );
    await submitButton.click();
    const requestBody = (await submitRequest).postDataJSON() as Record<string, unknown>;
    expect(requestBody.igcData).toBeUndefined();
});

test('dropping something other than a file keeps the selected IGC file', async ({page}) => {
    await page.route('/api/v1/flights/add/process_igc', (route) =>
        route.fulfill({json: {type: 'success', trackDistance: 42}}),
    );
    await openFlightForm(page);
    await page.locator('#igcFile').setInputFiles('tests/fixtures/flight.igc');
    await expect(page.locator('.file-name')).toContainText('flight.igc');

    const drop = async (fileName?: string): Promise<void> => {
        const dataTransfer = await page.evaluateHandle((name) => {
            const transfer = new DataTransfer();
            if (name === undefined) {
                transfer.setData('text/plain', 'Some text');
            } else {
                transfer.items.add(new File(['content'], name));
            }
            return transfer;
        }, fileName);
        await page.dispatchEvent('body', 'drop', {dataTransfer});
    };

    await drop();
    await expect(page.locator('.file-name')).toContainText('flight.igc');

    // Dropping a file still replaces the selected one
    await drop('other.igc');
    await expect(page.locator('.file-name')).toContainText('other.igc');
});

test('launch and landing time of the IGC file are rounded to minutes', async ({page}) => {
    const position = {pos: {lng: 7.65, lat: 46.65}, alt: 2000};
    await page.route('/api/v1/flights/add/process_igc', (route) =>
        route.fulfill({
            json: {
                type: 'success',
                trackDistance: 42,
                launch: {...position, timeHms: [14, 5, 40]},
                landing: {...position, timeHms: [23, 59, 55]},
            },
        }),
    );
    await openFlightForm(page);

    await page.locator('#igcFile').setInputFiles('tests/fixtures/flight.igc');
    await expect(page.locator('#launchTime')).toHaveValue('14:06');
    await expect(page.locator('#landingTime')).toHaveValue('23:59');
});
