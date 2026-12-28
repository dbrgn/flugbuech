import {expect, test} from '@playwright/test';

import {logIn} from './helpers';

for (const path of [
    '/flights/abc/',
    '/gliders/0/',
    '/gliders/1/events/x/edit/',
    '/locations/-1/',
]) {
    test(`an invalid ID in the URL shows a "not found" error: ${path}`, async ({page}) => {
        await logIn(page);
        await page.goto(path);
        await expect(page.getByText('404')).toBeVisible();
        await expect(page.getByText('Invalid ID')).toBeVisible();
    });
}
