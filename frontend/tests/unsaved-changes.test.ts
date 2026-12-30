import {expect, test, type Dialog, type Locator, type Page} from '@playwright/test';

import {logIn, mockProfile} from './helpers';

function homeLink(page: Page): Locator {
    return page
        .getByRole('navigation', {name: 'main navigation'})
        .getByRole('link', {name: 'Home'});
}

async function openGliderForm(page: Page): Promise<void> {
    await logIn(page);
    await mockProfile(page);
    await page.goto('/gliders/add/');
    await expect(page.locator('#manufacturer')).toBeVisible();
}

/**
 * Click the link, wait for the confirmation dialog and respond to it.
 *
 * Note: SvelteKit only starts the navigation (and thus shows the dialog) shortly after the click,
 * so the dialog must be awaited explicitly. The click itself must only be awaited after responding
 * to the dialog: After clicking, Playwright waits for the scheduled navigation, which is blocked
 * by the open dialog.
 */
async function clickAndRespondToDialog(
    page: Page,
    link: Locator,
    response: 'accept' | 'dismiss',
): Promise<Dialog> {
    const dialogPromise = page.waitForEvent('dialog');
    const clickPromise = link.click();
    const dialog = await dialogPromise;
    await (response === 'accept' ? dialog.accept() : dialog.dismiss());
    await clickPromise;
    return dialog;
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
    const dismissedDialog = await clickAndRespondToDialog(page, homeLink(page), 'dismiss');
    expect(dismissedDialog.type()).toBe('confirm');
    await expect(page).toHaveURL('/gliders/add/');
    await expect(page.locator('#manufacturer')).toHaveValue('Advance');

    // Accepting the dialog leaves the form
    await clickAndRespondToDialog(page, homeLink(page), 'accept');
    await expect(page).toHaveURL('/');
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
