import {readFile} from 'node:fs/promises';

import {expect, test, type Page} from '@playwright/test';

import type {u53} from '#lib/number-types.ts';

import {mockFlightFormApi} from './helpers';

const FLIGHT_URL = 'https://www.xcontest.org/2026/world/en/flights/detail:foo/8.8.2026/12:39';

const FLIGHT = {
    comment: '<p>A &amp; B 🙂</p><p>C<br>D</p>',
    igc: {name: 'imported.igc'},
    league: {route: {type: 'FREE_FLIGHT', distance: 32.316}},
};

const LOADING = {type: 'flugbuech:loading'};

/**
 * Send a message to the flight form, as the bookmarklet would do it. An IGC file is passed as text,
 * and sent as binary data.
 */
async function send(opener: Page, message: {igc?: string}): Promise<void> {
    await opener.evaluate((data) => {
        const igc = data.igc === undefined ? undefined : new TextEncoder().encode(data.igc).buffer;
        (window as unknown as {form: Window}).form.postMessage({...data, igc}, '*');
    }, message);
}

/**
 * Open the flight form from a page on the given origin, and wait until it is ready.
 */
async function openFormFrom(
    page: Page,
    origin = 'https://www.xcontest.org',
): Promise<{opener: Page; form: Page; processedIgcFiles: {count: u53}}> {
    const context = page.context();
    const processedIgcFiles = {count: 0};
    await mockFlightFormApi(context);
    await context.route('/api/v1/flights/add/process_igc', (route) => {
        processedIgcFiles.count++;
        return route.fulfill({json: {type: 'success', trackDistance: 42}});
    });
    await context.route(`${origin}/**`, (route) =>
        route.fulfill({contentType: 'text/html', body: '<button>Open</button>'}),
    );
    await page.goto(`${origin}/`);
    await page.evaluate(
        (url) => {
            document.querySelector('button')?.addEventListener('click', () => {
                Object.assign(window, {form: window.open(url, '_blank')});
            });
        },
        new URL('/flights/add/', test.info().project.use.baseURL ?? 'http://localhost:4173').href,
    );
    const [form] = await Promise.all([context.waitForEvent('page'), page.click('button')]);
    await expect(form.locator('#comment')).toBeVisible();
    return {opener: page, form, processedIgcFiles};
}

test('a flight from XContest is filled in and can be saved', async ({page}) => {
    const {opener, form, processedIgcFiles} = await openFormFrom(page);
    const igc = await readFile('tests/fixtures/flight.igc', 'utf-8');
    await send(opener, {type: 'flugbuech:flight', url: FLIGHT_URL, flight: FLIGHT, igc} as object);

    await expect(form.locator('#xcontestUrl')).toHaveValue(FLIGHT_URL);
    await expect(form.locator('#xcontestTracktype')).toHaveValue('free_flight');
    await expect(form.locator('#xcontestDistance')).toHaveValue('32.32');
    await expect(form.locator('#comment')).toHaveValue('A & B 🙂\n\nC\nD');
    await expect(form.locator('.file-name')).toContainText('imported.igc');
    await expect(form.locator('#trackDistance')).toHaveValue('42.00');
    await expect(form.getByTestId('xcontest-import-notice')).toContainText('was imported');
    expect(processedIgcFiles.count).toBe(1);

    await form.route('/api/v1/flights/', (route) => route.fulfill({status: 201}));
    const submitRequest = form.waitForRequest(
        (request) => request.method() === 'POST' && request.url().endsWith('/api/v1/flights/'),
    );
    await form.getByRole('button', {name: 'Submit'}).click();
    const body = (await submitRequest).postDataJSON() as {igcData: string};
    expect(Buffer.from(body.igcData, 'base64url').toString('utf-8')).toBe(igc);
});

test('HTML in a comment from XContest is not rendered', async ({page}) => {
    const {opener, form} = await openFormFrom(page);
    const comment = '<p>Hi<img src="x" onerror="window.hacked = true"></p>';
    await send(opener, {type: 'flugbuech:flight', flight: {...FLIGHT, comment}} as object);
    await expect(form.locator('#comment')).toHaveValue('Hi');
    await form.waitForTimeout(200);
    expect(await form.evaluate(() => 'hacked' in window)).toBe(false);
});

test('values entered while loading are kept', async ({page}) => {
    const {opener, form, processedIgcFiles} = await openFormFrom(page);
    const notice = form.getByTestId('xcontest-import-notice');
    await expect(notice).toHaveCount(0);
    await send(opener, LOADING as object);
    await expect(notice).toContainText('Loading your flight');

    await form.locator('#comment').fill('My comment');
    await form.locator('#igcFile').setInputFiles('tests/fixtures/flight.igc');
    await expect(form.locator('#trackDistance')).toHaveValue('42.00');
    await send(opener, {
        type: 'flugbuech:flight',
        url: FLIGHT_URL,
        flight: FLIGHT,
        igc: 'AXCT',
    } as object);

    await expect(form.locator('#xcontestDistance')).toHaveValue('32.32');
    await expect(notice).toContainText('was imported');
    await expect(form.locator('#comment')).toHaveValue('My comment');
    await expect(form.locator('.file-name')).toContainText('flight.igc');
    expect(processedIgcFiles.count).toBe(1);
});

test('without the IGC file, the other values are filled in', async ({page}) => {
    const {opener, form, processedIgcFiles} = await openFormFrom(page);
    await send(opener, {type: 'flugbuech:flight', url: FLIGHT_URL, flight: FLIGHT} as object);

    await expect(form.locator('#xcontestDistance')).toHaveValue('32.32');
    const notice = form.getByTestId('xcontest-import-notice');
    await expect(notice).toContainText('Not everything could be loaded');
    await expect(notice.getByRole('link')).toHaveAttribute('href', '/flights/import/xcontest/');
    expect(processedIgcFiles.count).toBe(0);
});

test('if XContest refuses everything, only the URL is filled in', async ({page}) => {
    const {opener, form} = await openFormFrom(page);
    await send(opener, {type: 'flugbuech:flight', url: FLIGHT_URL} as object);

    await expect(form.locator('#xcontestUrl')).toHaveValue(FLIGHT_URL);
    await expect(form.locator('#comment')).toHaveValue('');
    const notice = form.getByTestId('xcontest-import-notice');
    await expect(notice).toContainText("didn't provide the flight data");
    await expect(notice.getByRole('link')).toHaveAttribute('href', '/flights/import/xcontest/');
});

test('a flight from another website is ignored', async ({page}) => {
    const {opener, form} = await openFormFrom(page, 'https://evil.example');
    await send(opener, {type: 'flugbuech:flight', url: FLIGHT_URL, flight: FLIGHT} as object);
    await form.waitForTimeout(500);
    await expect(form.locator('#xcontestUrl')).toHaveValue('');
    await expect(form.locator('#comment')).toHaveValue('');
});

test('a flight that arrives during a failed submission is filled in afterwards', async ({page}) => {
    const {opener, form} = await openFormFrom(page);
    let respond: () => void = () => undefined;
    const responseReleased = new Promise<void>((resolve) => (respond = resolve));
    await form.route('/api/v1/flights/', async (route) => {
        await responseReleased;
        await route.fulfill({
            status: 500,
            json: {error: {code: 500, reason: 'x', description: 'x'}},
        });
    });
    await send(opener, LOADING as object);
    const notice = form.getByTestId('xcontest-import-notice');
    await expect(notice).toContainText('Loading your flight');

    const submitRequest = form.waitForRequest('/api/v1/flights/');
    await form.getByRole('button', {name: 'Submit'}).click();
    await submitRequest;
    await send(opener, {type: 'flugbuech:flight', url: FLIGHT_URL, flight: FLIGHT} as object);
    await form.waitForTimeout(200);
    await expect(form.locator('#comment')).toHaveValue('');

    respond();
    await expect(form.locator('#xcontestDistance')).toHaveValue('32.32');
    await expect(notice).toContainText('Not everything');
});
