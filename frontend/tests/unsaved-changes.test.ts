import {expect, test, type Dialog, type Locator, type Page} from '@playwright/test';

function homeLink(page: Page): Locator {
    return page
        .getByRole('navigation', {name: 'main navigation'})
        .getByRole('link', {name: 'Home'});
}

async function logIn(page: Page): Promise<void> {
    await page
        .context()
        .addCookies([{name: 'user_name', value: 'Chrigel', domain: 'localhost', path: '/'}]);
}

async function openGliderForm(page: Page): Promise<void> {
    await logIn(page);
    await page.goto('/gliders/add/');
    await expect(page.locator('#manufacturer')).toBeVisible();
}

async function openFlightForm(page: Page): Promise<void> {
    await page.route('/api/v1/flights', (route) =>
        route.fulfill({json: {flights: [], locations: {}}}),
    );
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: []}}));
    await page.route('/api/v1/locations', (route) => route.fulfill({json: {locations: []}}));
    await logIn(page);
    await page.goto('/flights/add/');
    await expect(page.locator('#comment')).toBeVisible();
}

/**
 * Click the link and wait for the confirmation dialog.
 *
 * Note: SvelteKit only starts the navigation (and thus shows the dialog) shortly after the click,
 * so the dialog must be awaited explicitly before continuing.
 */
async function clickAndWaitForDialog(page: Page, link: Locator): Promise<Dialog> {
    const dialogPromise = page.waitForEvent('dialog');
    await link.click();
    return await dialogPromise;
}

test('leaving an unchanged form does not show a dialog', async ({page}) => {
    await openGliderForm(page);
    page.on('dialog', () => {
        throw new Error('Unexpected dialog');
    });
    await homeLink(page).click();
    await expect(page).toHaveURL('/');
});

test('leaving a changed form asks for confirmation', async ({page}) => {
    await openGliderForm(page);
    await page.locator('#manufacturer').fill('Advance');

    // Dismissing the dialog stays on the form, with the entered data intact
    await (await clickAndWaitForDialog(page, homeLink(page))).dismiss();
    await expect(page).toHaveURL('/gliders/add/');
    await expect(page.locator('#manufacturer')).toHaveValue('Advance');

    // Accepting the dialog leaves the form
    await (await clickAndWaitForDialog(page, homeLink(page))).accept();
    await expect(page).toHaveURL('/');
});

test('further changes after confirming are guarded again', async ({page}) => {
    await openFlightForm(page);
    await page.locator('#comment').fill('Nice thermals');

    // Navigating to the current page keeps the form open. Wait until the navigation has reloaded
    // the page data (the locations are loaded last), because SvelteKit doesn't run the
    // `beforeNavigate` callbacks for a navigation started while another one is in progress.
    const submitFlightLink = page
        .getByRole('navigation', {name: 'main navigation'})
        .getByRole('link', {name: 'Submit flight'});
    const dialog = await clickAndWaitForDialog(page, submitFlightLink);
    const pageDataReloaded = page.waitForResponse('/api/v1/locations');
    await dialog.accept();
    await pageDataReloaded;
    await expect(page).toHaveURL('/flights/add/');
    await expect(page.locator('#comment')).toHaveValue('Nice thermals');

    // Further changes must trigger the dialog again
    await page.locator('#comment').fill('Nice thermals, strong wind');
    await (await clickAndWaitForDialog(page, homeLink(page))).dismiss();
    await expect(page).toHaveURL('/flights/add/');
    await expect(page.locator('#comment')).toHaveValue('Nice thermals, strong wind');
});

test('reloading a changed form shows the native dialog', async ({page}) => {
    await openGliderForm(page);
    await page.locator('#manufacturer').fill('Advance');

    const dialogPromise = page.waitForEvent('dialog');
    // Only pages with user interaction may show the beforeunload dialog. When the dialog is
    // dismissed, the reload never completes, so its promise must not be awaited.
    void page.reload().catch(() => undefined);
    const dialog = await dialogPromise;
    expect(dialog.type()).toBe('beforeunload');
    await dialog.dismiss();
    await expect(page.locator('#manufacturer')).toHaveValue('Advance');
});

test('successful submission is not blocked', async ({page}) => {
    await page.route('/api/v1/gliders/', (route) =>
        route.request().method() === 'POST' ? route.fulfill({status: 201}) : route.continue(),
    );
    await openGliderForm(page);
    page.on('dialog', () => {
        throw new Error('Unexpected dialog');
    });
    await page.locator('#manufacturer').fill('Advance');
    await page.locator('#model').fill('Alpha 7');
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page).toHaveURL('/gliders/');
});

test('form is not editable while submitting', async ({page}) => {
    let respond: () => void = () => undefined;
    const responseReleased = new Promise<void>((resolve) => (respond = resolve));
    await page.route('/api/v1/gliders/', async (route) => {
        if (route.request().method() !== 'POST') {
            await route.continue();
            return;
        }
        await responseReleased;
        await route.fulfill({status: 201});
    });
    await openGliderForm(page);
    await page.locator('#manufacturer').fill('Advance');
    await page.locator('#model').fill('Alpha 7');
    await page.getByRole('button', {name: 'Submit'}).click();

    await expect(page.locator('form')).toHaveAttribute('inert');
    respond();
    await expect(page).toHaveURL('/gliders/');
});
