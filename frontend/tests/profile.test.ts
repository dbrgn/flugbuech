import {expect, test, type Locator, type Page} from '@playwright/test';

import {logIn, mockProfile} from './helpers';

async function openProfile(page: Page, profile: object): Promise<void> {
    await logIn(page);
    await mockProfile(page, profile);
    await page.goto('/profile/');
    await expect(page.locator('#defaultCurrency')).toBeVisible();
}

function setMissingButton(page: Page): Locator {
    return page.getByRole('button', {name: 'Use CHF for these costs'});
}

test('selecting a default currency saves it', async ({page}) => {
    await openProfile(page, {defaultCurrency: undefined});
    await expect(page.locator('#defaultCurrency option:checked')).toHaveText('Select currency');
    let update: unknown;
    await page.route('/api/v1/profile/', async (route) => {
        update = route.request().postDataJSON();
        await mockProfile(page, {defaultCurrency: 'CHF'});
        await route.fulfill({status: 204});
    });
    await page.locator('#defaultCurrency').selectOption('CHF');
    await expect.poll(() => update).toEqual({defaultCurrency: 'CHF'});
    await expect(page.locator('#defaultCurrency')).toHaveValue('CHF');
});

test('the default currency can be used for costs without a currency', async ({page}) => {
    await openProfile(page, {costsWithoutCurrency: 7});
    await expect(page.getByText('7 costs have no currency yet.')).toBeVisible();
    let request: unknown;
    await page.route('/api/v1/profile/set-missing-cost-currencies', async (route) => {
        request = route.request().postDataJSON();
        await mockProfile(page, {costsWithoutCurrency: 0});
        await route.fulfill({status: 204});
    });
    await setMissingButton(page).click();
    await expect.poll(() => request).toEqual({currency: 'CHF'});
    await expect(setMissingButton(page)).toHaveCount(0);
    await expect(page.getByText('no currency yet')).toHaveCount(0);
});

test('a single cost without a currency is described in the singular', async ({page}) => {
    await openProfile(page, {costsWithoutCurrency: 1});
    await expect(page.getByText('1 cost has no currency yet.')).toBeVisible();
});

for (const {description, profile} of [
    {
        description: 'without a default currency',
        profile: {defaultCurrency: undefined, costsWithoutCurrency: 7},
    },
    {description: 'if all costs have a currency', profile: {costsWithoutCurrency: 0}},
]) {
    test(`setting missing currencies is not offered ${description}`, async ({page}) => {
        await openProfile(page, profile);
        await expect(page.getByText('no currency yet')).toHaveCount(0);
        await expect(page.getByRole('button', {name: 'for these costs'})).toHaveCount(0);
    });
}

test('a failed change shows an error and restores the saved currency', async ({page}) => {
    await openProfile(page, {});
    await page.route('/api/v1/profile/', (route) => route.fulfill({status: 500}));
    await page.locator('#defaultCurrency').selectOption('EUR');
    await expect(page.locator('.modal.is-active')).toBeVisible();
    await expect(page.locator('#defaultCurrency')).toHaveValue('CHF');
});

test('a failure while setting missing currencies shows an error', async ({page}) => {
    await openProfile(page, {costsWithoutCurrency: 7});
    await page.route('/api/v1/profile/set-missing-cost-currencies', (route) =>
        route.fulfill({status: 500}),
    );
    await setMissingButton(page).click();
    await expect(page.locator('.modal.is-active')).toBeVisible();
    await expect(setMissingButton(page)).toBeEnabled();
});

test('opening the profile without a default currency does not save anything', async ({page}) => {
    let requests = 0;
    await page.route('/api/v1/profile/', (route) => {
        requests += 1;
        return route.fulfill({status: 204});
    });
    await openProfile(page, {defaultCurrency: undefined});
    // Give an (unwanted) request the chance to happen
    await page.waitForTimeout(500);
    expect(requests).toBe(0);
});

test('when selecting several currencies quickly, the last one is saved last', async ({page}) => {
    await openProfile(page, {});
    let respond: () => void = () => undefined;
    const responseReleased = new Promise<void>((resolve) => (respond = resolve));
    const updates: string[] = [];
    await page.route('/api/v1/profile/', async (route) => {
        const {defaultCurrency} = route.request().postDataJSON();
        updates.push(defaultCurrency);
        await responseReleased;
        await mockProfile(page, {defaultCurrency});
        await route.fulfill({status: 204});
    });

    // E.g. when typing or using the arrow keys
    const select = page.locator('#defaultCurrency');
    for (const currency of ['CAD', 'EUR', 'GBP']) {
        await select.selectOption(currency);
    }
    await expect.poll(() => updates).toEqual(['CAD']);
    respond();
    await expect.poll(() => updates).toEqual(['CAD', 'GBP']);
    await expect(select).toHaveValue('GBP');
});
