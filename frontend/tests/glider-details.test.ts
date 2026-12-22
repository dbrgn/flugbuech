import {expect, test, type Page} from '@playwright/test';

import {expectTableValue, logIn, tableValue} from './helpers';

const GLIDER = {
    id: 1,
    name: 'Advance Alpha 7 (26)',
    manufacturer: 'Advance',
    model: 'Alpha 7',
    serialNumber: 'A7-26-118',
    size: '26',
    color: 'Blue / white',
    certification: 'ltf_1_2',
    weightRange: '75-95 kg',
    yearOfManufacture: 2013,
    priorFlights: 140,
    priorHours: 45,
    stats: {flights: 10, seconds: 5 * 3600 + 30 * 60, secondsComplete: true},
};

async function mockGlider(page: Page, glider: Record<string, unknown> = GLIDER): Promise<void> {
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [glider]}}));
    await page.route('/api/v1/gliders/1/events', (route) => route.fulfill({json: {events: []}}));
    await page.route('/api/v1/gliders/1', (route) => route.fulfill({status: 204}));
    await logIn(page);
}

async function openEdit(page: Page, glider: Record<string, unknown> = GLIDER): Promise<void> {
    await mockGlider(page, glider);
    await page.goto('/gliders/1/edit/');
    await expect(page.locator('#serialNumber')).toBeVisible();
}

test('the glider page shows the details, prior use and total use', async ({page}) => {
    await mockGlider(page);
    await page.goto('/gliders/1/');
    const details = page.locator('.glider-details');
    await expectTableValue(details, 'Size', '26');
    await expectTableValue(details, 'Color', 'Blue / white');
    await expectTableValue(details, 'Certification', 'LTF 1-2');
    await expectTableValue(details, 'Takeoff weight', '75-95 kg');
    await expectTableValue(details, 'Serial number', 'A7-26-118');
    await expectTableValue(details, 'Year of manufacture', '2013');
    await expectTableValue(details, 'Flights', '10');
    await expectTableValue(details, 'Flight hours', '05:30');
    await expectTableValue(details, 'Prior use', '140 flights · 45\u00a0h');
    await expectTableValue(details, 'Total incl. prior use', '150 flights · 50:30\u00a0h');
});

test('the glider page shows a dash for unknown details', async ({page}) => {
    await mockGlider(page, {
        id: 1,
        name: 'Advance Alpha 7',
        manufacturer: 'Advance',
        model: 'Alpha 7',
        weightRange: 'max. 95 kg',
        stats: {flights: 10, seconds: 3600, secondsComplete: true},
    });
    await page.goto('/gliders/1/');
    const details = page.locator('.glider-details');
    await expectTableValue(details, 'Takeoff weight', 'max. 95 kg');
    for (const label of ['Size', 'Color', 'Certification', 'Serial number', 'Prior use']) {
        await expectTableValue(details, label, '-');
    }
    // The total is only shown with prior use, since it would equal the logged use
    await expect(tableValue(details, 'Total incl. prior use')).toHaveCount(0);
});

test('the edit form submits all details', async ({page}) => {
    await openEdit(page);
    await expect(page.locator('#certification')).toHaveValue('ltf_1_2');

    await page.locator('#color').fill('Petrol');
    await page.locator('#certification').selectOption({label: 'EN B'});
    await page.locator('#priorHours').fill('');

    const requestPromise = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/gliders/1'),
    );
    await page.getByRole('button', {name: 'Submit'}).click();
    expect((await requestPromise).postDataJSON()).toMatchObject({
        serialNumber: 'A7-26-118',
        size: '26',
        color: 'Petrol',
        certification: 'en_b',
        weightRange: '75-95 kg',
        yearOfManufacture: 2013,
        priorFlights: 140,
        priorHours: null,
    });
});

test('the certification can be cleared', async ({page}) => {
    await openEdit(page);
    await page.locator('#certification').selectOption({label: 'Not specified'});
    const requestPromise = page.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/gliders/1'),
    );
    await page.getByRole('button', {name: 'Submit'}).click();
    expect((await requestPromise).postDataJSON()).toMatchObject({certification: null});
});

test('invalid details prevent submission with an error', async ({page}) => {
    await openEdit(page);
    let submissions = 0;
    await page.route('/api/v1/gliders/1', (route) => {
        submissions += 1;
        return route.fulfill({status: 204});
    });

    await page.locator('#yearOfManufacture').fill('1850');
    await expect(
        page.getByText('Year of manufacture must be a whole number from 1900 to 2100'),
    ).toBeVisible();

    await page.locator('#priorFlights').fill('-1');
    await expect(page.getByText('Prior flights must be a non-negative whole number')).toBeVisible();

    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page).toHaveURL(/\/gliders\/1\/edit\/$/);
    expect(submissions).toBe(0);
});
