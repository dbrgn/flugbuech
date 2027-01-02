import {readFile} from 'node:fs/promises';

import {expect, test, type BrowserContext, type Page} from '@playwright/test';

import type {u53} from '#lib/number-types.ts';

import {logIn, mockFlightFormApi} from './helpers';

const FLIGHT_URL = 'https://www.xcontest.org/2026/world/en/flights/detail:foo/8.08.2026/12:39';

const LOCALES = ['en', 'de', 'eo', 'es', 'fr', 'it'];

/**
 * Read the bookmarklet from the installation page.
 */
async function getBookmarkletUrl(page: Page): Promise<string> {
    await logIn(page);
    await page.goto('/flights/import/xcontest/');
    const href = await page.getByTestId('xcontest-bookmarklet').getAttribute('href');
    expect(href).toMatch(/^javascript:/u);
    return href ?? '';
}

/**
 * Mock XContest. The flight page loads the flight data from the API, like the real one.
 *
 * Returns the requests that were made by the bookmarklet.
 */
async function mockXContest(
    context: BrowserContext,
    {
        apiStatus = 200,
        igcStatus = 200,
        igcLink = 'https://www.xcontest.org/track.php?t=1.igc',
        flightIds = ['foo/8.08.2026/12:39'],
    }: {
        apiStatus?: u53;
        igcStatus?: u53;
        igcLink?: string;
        /** The flights that the page loads, as part of the URL. */
        flightIds?: string[];
    } = {},
): Promise<{api: u53; igc: u53}> {
    const requests = {api: 0, igc: 0};
    const igc = await readFile('tests/fixtures/flight.igc');
    await context.route('https://www.xcontest.org/**', (route) => {
        const url = route.request().url();
        if (url.includes('/api/data/')) {
            const isBookmarklet = route.request().headers()['x-requested-with'] !== undefined;
            if (!isBookmarklet) {
                return route.fulfill({json: {}});
            }
            requests.api++;
            return apiStatus === 200
                ? route.fulfill({
                      json: {
                          comment: url.includes('/1.01.2026/')
                              ? '<p>Other flight</p>'
                              : '<p>Nice flight</p>',
                          igc: {name: 'imported.igc', link: igcLink},
                          league: {route: {type: 'FAI_TRIANGLE', distance: 32.316}},
                      },
                  })
                : route.fulfill({status: apiStatus, json: {error: 'Forbidden'}});
        }
        if (url.includes('/track.php')) {
            requests.igc++;
            return igcStatus === 200
                ? route.fulfill({contentType: 'application/x-igc', body: igc})
                : route.fulfill({status: igcStatus, body: ''});
        }
        return route.fulfill({
            contentType: 'text/html',
            body: `
                <a href="/track.php?t=1.igc" title="download tracklog in IGC format">IGC file</a>
                <script>
                    const base = '/api/data/?flights';
                    for (const id of ${JSON.stringify(flightIds)}) {
                        void fetch(base + '/world/2026:' + id + '&lng=en&key=K&');
                    }
                    void fetch(base + '_/world/2026:123&lng=en&key=K');
                </script>`,
        });
    });
    await context.route('/api/v1/flights/add/process_igc', (route) =>
        route.fulfill({json: {type: 'success', trackDistance: 42}}),
    );
    return requests;
}

/**
 * Click the bookmarklet on the current page.
 */
async function clickBookmarklet(page: Page, bookmarkletUrl: string): Promise<void> {
    await page.evaluate((href) => {
        const link = document.createElement('a');
        link.href = href;
        link.id = 'bookmarklet';
        link.textContent = 'Bookmarklet';
        document.body.prepend(link);
    }, bookmarkletUrl);
    await page.click('#bookmarklet');
}

/**
 * Click the bookmarklet on the flight page, and return the opened flight form.
 */
async function importFlight(page: Page, flightUrl = FLIGHT_URL): Promise<Page> {
    const bookmarkletUrl = await getBookmarkletUrl(page);
    await page.goto(flightUrl, {waitUntil: 'networkidle'});
    const [form] = await Promise.all([
        page.context().waitForEvent('page'),
        clickBookmarklet(page, bookmarkletUrl),
    ]);
    return form;
}

test('the bookmarklet imports a flight with a single request each', async ({page}) => {
    const requests = await mockXContest(page.context());
    await mockFlightFormApi(page.context());
    const form = await importFlight(page);

    await expect(form.getByTestId('xcontest-import-notice')).toContainText('was imported');
    await expect(form.locator('#xcontestUrl')).toHaveValue(FLIGHT_URL);
    await expect(form.locator('#xcontestTracktype')).toHaveValue('fai_triangle');
    await expect(form.locator('#xcontestDistance')).toHaveValue('32.32');
    await expect(form.locator('#comment')).toHaveValue('Nice flight');
    await expect(form.locator('.file-name')).toContainText('imported.igc');
    await expect(form.locator('#trackDistance')).toHaveValue('42.00');
    expect(requests).toEqual({api: 1, igc: 1});
});

test('the flight is imported after logging in to Flugbuech', async ({page}) => {
    const context = page.context();
    await mockXContest(context);
    await mockFlightFormApi(context);
    let loggedIn = false;
    await context.route('/api/v1/flights', (route) =>
        loggedIn
            ? route.fulfill({json: {flights: [], locations: {}}})
            : route.fulfill({status: 401}),
    );
    await context.route('/api/v1/auth/login', async (route) => {
        loggedIn = true;
        await logIn(page);
        await route.fulfill({status: 204});
    });
    const bookmarkletUrl = await getBookmarkletUrl(page);
    await context.clearCookies();
    await page.goto(FLIGHT_URL, {waitUntil: 'networkidle'});
    const [form] = await Promise.all([
        context.waitForEvent('page'),
        clickBookmarklet(page, bookmarkletUrl),
    ]);

    await form.locator('#username').fill('Chrigel');
    await form.locator('#password').fill('secret');
    await form.locator('button[type=submit]').click();
    await expect(form.locator('#comment')).toHaveValue('Nice flight');
    await expect(form.locator('.file-name')).toContainText('imported.igc');
});

test('if the XContest API refuses the request, the IGC file is still imported', async ({page}) => {
    const requests = await mockXContest(page.context(), {apiStatus: 403});
    await mockFlightFormApi(page.context());
    const form = await importFlight(page);

    await expect(form.getByTestId('xcontest-import-notice')).toContainText('Not everything');
    await expect(form.locator('#xcontestUrl')).toHaveValue(FLIGHT_URL);
    await expect(form.locator('.file-name')).toContainText('xcontest.igc');
    expect(requests).toEqual({api: 1, igc: 1});
});

test('if XContest refuses the IGC file, the other data is still imported', async ({page}) => {
    const requests = await mockXContest(page.context(), {igcStatus: 401});
    await mockFlightFormApi(page.context());
    const form = await importFlight(page);

    await expect(form.getByTestId('xcontest-import-notice')).toContainText('Not everything');
    await expect(form.locator('#comment')).toHaveValue('Nice flight');
    expect(requests).toEqual({api: 1, igc: 1});
});

test('only the flight of the current page is imported', async ({page}) => {
    await mockXContest(page.context(), {flightIds: ['foo/1.01.2026/10:00', 'foo/8.08.2026/12:39']});
    await mockFlightFormApi(page.context());
    const form = await importFlight(page);
    await expect(form.locator('#comment')).toHaveValue('Nice flight');
});

test('user names may be encoded differently in the API request', async ({page}) => {
    await mockXContest(page.context(), {flightIds: ['a%40b/8.08.2026/12:39']});
    await mockFlightFormApi(page.context());
    const form = await importFlight(page, FLIGHT_URL.replace(':foo/', ':a@b/'));
    await expect(form.locator('#comment')).toHaveValue('Nice flight');
});

test('the IGC file is loaded from the link on the page, not from the API', async ({page}) => {
    const context = page.context();
    const requests = await mockXContest(context, {igcLink: 'https://www.xcontest.org/other.igc'});
    const otherRequests: string[] = [];
    await context.route('https://www.xcontest.org/other.igc', (route) => {
        otherRequests.push(route.request().url());
        return route.fulfill({status: 404});
    });
    await mockFlightFormApi(context);
    const form = await importFlight(page);
    await expect(form.locator('.file-name')).toContainText('imported.igc');
    expect(requests).toEqual({api: 1, igc: 1});
    expect(otherRequests).toEqual([]);
});

test('if XContest refuses everything, the import has failed', async ({page}) => {
    await mockXContest(page.context(), {apiStatus: 403, igcStatus: 401});
    await mockFlightFormApi(page.context());
    const form = await importFlight(page);

    await expect(form.getByTestId('xcontest-import-notice')).toContainText("didn't provide");
    await expect(form.locator('#xcontestUrl')).toHaveValue(FLIGHT_URL);
});

for (const url of ['https://www.xcontest.org/world/en/', '/flights/import/xcontest/']) {
    test(`the bookmarklet only shows a hint on ${url}`, async ({page}) => {
        const requests = await mockXContest(page.context());
        const bookmarkletUrl = await getBookmarkletUrl(page);
        await page.goto(url);

        const messages: string[] = [];
        page.on('dialog', (dialog) => {
            messages.push(dialog.message());
            void dialog.accept();
        });
        await clickBookmarklet(page, bookmarkletUrl);
        await expect.poll(() => messages).toEqual([expect.stringContaining('open one of your')]);
        expect(page.context().pages()).toHaveLength(1);
        expect(requests).toEqual({api: 0, igc: 0});
    });
}

test('a hint is shown if the browser blocks the new tab', async ({page}) => {
    const requests = await mockXContest(page.context());
    const bookmarkletUrl = await getBookmarkletUrl(page);
    await page.goto(FLIGHT_URL, {waitUntil: 'networkidle'});
    await page.evaluate(() => {
        window.open = () => null;
    });
    const messages: string[] = [];
    page.on('dialog', (dialog) => {
        messages.push(dialog.message());
        void dialog.accept();
    });
    await clickBookmarklet(page, bookmarkletUrl);
    await expect.poll(() => messages).toEqual([expect.stringContaining('allow pop-ups')]);
    expect(requests).toEqual({api: 0, igc: 0});
});

test('clicking the bookmarklet on the installation page explains how to install it', async ({
    page,
}) => {
    await getBookmarkletUrl(page);
    let dialogShown = false;
    page.on('dialog', (dialog) => {
        dialogShown = true;
        void dialog.accept();
    });
    const hint = page.getByText('drag it to your bookmarks bar');
    await expect(hint).toHaveCount(0);
    await page.getByTestId('xcontest-bookmarklet').click();
    await expect(hint).toBeVisible();
    expect(dialogShown).toBe(false);
});

test('the bookmarklet is short enough in all languages', async ({page}) => {
    await logIn(page);
    await page.goto('/flights/import/xcontest/');
    for (const locale of LOCALES) {
        const translation = JSON.parse(
            await readFile(`src/translations/${locale}/translation.json`, 'utf-8'),
        ) as {'xcontest-import': {'bookmark--not-flight-page': string}};
        await page.evaluate((lang) => localStorage.setItem('language', lang), locale);
        await page.reload();

        const bookmarklet = page.getByTestId('xcontest-bookmarklet');
        const hint = translation['xcontest-import']['bookmark--not-flight-page'];
        await expect
            .poll(async () => decodeURIComponent((await bookmarklet.getAttribute('href')) ?? ''))
            .toContain(hint);
        // Firefox limits bookmarks to about 65'500 characters
        const bookmarkletUrl = (await bookmarklet.getAttribute('href')) ?? '';
        expect(bookmarkletUrl.length).toBeLessThanOrEqual(10_000);
    }
});
