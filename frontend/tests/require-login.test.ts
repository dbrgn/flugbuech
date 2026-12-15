import {expect, test} from '@playwright/test';

import {logIn} from './helpers';

test('opening a page that requires a login does not redirect when logged in', async ({page}) => {
    await logIn(page);
    const initialHistoryLength = await page.evaluate(() => history.length);
    await page.goto('/gliders/add/');
    await expect(page.locator('#manufacturer')).toBeVisible();

    // Give a (wrong) redirect to the login page and back the chance to happen. It wouldn't change
    // the final URL, but it would add a history entry.
    await page.waitForTimeout(1000);
    expect(new URL(page.url()).pathname).toBe('/gliders/add/');
    expect(await page.evaluate(() => history.length)).toBe(initialHistoryLength + 1);
});

test('opening a page that requires a login redirects when logged out', async ({page}) => {
    await page.goto('/gliders/add/');
    await expect(page).toHaveURL('/auth/login/?redirect=/gliders/add/');
});
