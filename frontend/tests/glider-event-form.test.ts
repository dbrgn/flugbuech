import {expect, test, type Page} from '@playwright/test';

import {logIn} from './helpers';

const GLIDER = {
    id: 1,
    manufacturer: 'Ozone',
    model: 'Enzo 2',
    stats: {flights: 42, seconds: 453_600, secondsComplete: true},
};

const GLIDER_FLIGHT = {id: 42, number: 7, launchDate: '2025-12-31'};
const FLIGHT_WITHOUT_NUMBER = {id: 43};
const EDIT_EVENT = {
    id: 9,
    gliderId: 1,
    eventType: 'professional_inspection',
    eventDate: '2025-02-15',
    countsForNextInspection: true,
    nextInspectionMonths: 18,
    nextInspectionHours: 150,
    performedBy: 'Flight School',
    cost: 175,
    notes: 'Professional notes',
    flight: GLIDER_FLIGHT,
};
const UNMARKED_EVENT = {
    ...EDIT_EVENT,
    id: 10,
    countsForNextInspection: false,
    nextInspectionMonths: undefined,
    nextInspectionHours: undefined,
};
// Linked to a flight that was moved to another glider since
const MOVED_FLIGHT_EVENT = {
    id: 11,
    gliderId: 1,
    eventType: 'tree_landing',
    eventDate: '2025-06-01',
    countsForNextInspection: false,
    flight: {id: 99, number: 88, launchDate: '2025-05-31'},
};

async function mockEventPage(page: Page): Promise<void> {
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [GLIDER]}}));
    await page.route('/api/v1/gliders/1/flights', (route) =>
        route.fulfill({json: {flights: [GLIDER_FLIGHT, FLIGHT_WITHOUT_NUMBER]}}),
    );
    await page.route('/api/v1/gliders/1/events', (route) =>
        route.fulfill({json: {events: [MOVED_FLIGHT_EVENT, EDIT_EVENT, UNMARKED_EVENT]}}),
    );
    await page.route('/api/v1/gliders/1/events/9', (route) => route.fulfill({status: 204}));
    await page.route('/api/v1/gliders/1/events/11', (route) => route.fulfill({status: 204}));
    await page.route('/api/v1/gliders/1/events/', (route) => route.fulfill({status: 201}));
    await logIn(page);
}

/**
 * Count event submissions. Must be called after the page mocks are set up, because Playwright
 * runs the most recently registered matching route first.
 */
async function recordSubmissions(page: Page): Promise<() => number> {
    let count = 0;
    await page.route('/api/v1/gliders/1/events/', (route) => {
        count += 1;
        return route.fulfill({status: 201});
    });
    return () => count;
}

async function openAdd(page: Page): Promise<void> {
    await mockEventPage(page);
    await page.goto('/gliders/1/events/add/');
    await expect(page.locator('#eventDate')).toBeVisible();
}

async function openEdit(page: Page, eventId = 9): Promise<void> {
    await mockEventPage(page);
    await page.goto(`/gliders/1/events/${eventId}/edit/`);
    await expect(page.locator('#eventDate')).toBeVisible();
}

async function submitAndGetJson(page: Page, url: RegExp): Promise<Record<string, unknown>> {
    const requestPromise = page.waitForRequest(
        (request) => request.method() === 'POST' && url.test(request.url()),
    );
    await page.getByRole('button', {name: 'Submit'}).click();
    return (await requestPromise).postDataJSON();
}

test('an official inspection submits all shared and threshold fields', async ({page}) => {
    await openAdd(page);
    await page.locator('#eventDate').fill('2024-02-29');
    await page.locator('#nextInspectionMonths').fill('24');
    await page.locator('#nextInspectionHours').fill('150');
    await page.locator('#performedBy').fill('Check Center');
    await page.locator('#cost').fill('250');
    await page.locator('#notes').fill('All good');
    await page.locator('#flightId').selectOption('42');

    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'official_inspection',
        eventDate: '2024-02-29',
        performedBy: 'Check Center',
        cost: 250,
        notes: 'All good',
        flightId: 42,
        countsForNextInspection: false,
        nextInspectionMonths: 24,
        nextInspectionHours: 150,
    });
});

test('thresholds are optional and there is no two-year default', async ({page}) => {
    await openAdd(page);
    await expect(page.locator('#nextInspectionMonths')).toHaveValue('');
    await expect(page.locator('#nextInspectionHours')).toHaveValue('');
    await page.locator('#eventDate').fill('2024-02-29');

    const payload = await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/);
    expect(payload).toEqual({
        eventType: 'official_inspection',
        eventDate: '2024-02-29',
        countsForNextInspection: false,
    });
});

test('professional eligibility reveals thresholds and clearing the checkbox clears them', async ({
    page,
}) => {
    await openAdd(page);
    await page.locator('#nextInspectionMonths').fill('24');
    await page.locator('#nextInspectionHours').fill('150');
    await page.locator('#eventType').selectOption('professional_inspection');
    await expect(page.locator('#countsForNextInspection')).not.toBeChecked();
    await expect(page.locator('#nextInspectionMonths')).not.toBeVisible();
    await expect(page.locator('#nextInspectionHours')).not.toBeVisible();

    await page.locator('#countsForNextInspection').check();
    await expect(page.locator('#nextInspectionMonths')).toBeVisible();
    await expect(page.locator('#nextInspectionHours')).toBeVisible();
    await expect(page.locator('#nextInspectionMonths')).toHaveValue('');
    await expect(page.locator('#nextInspectionHours')).toHaveValue('');
    await page.locator('#nextInspectionMonths').fill('18');
    await page.locator('#nextInspectionHours').fill('180');
    await page.locator('#countsForNextInspection').uncheck();
    await expect(page.locator('#nextInspectionMonths')).not.toBeVisible();
    await page.locator('#countsForNextInspection').check();
    await expect(page.locator('#nextInspectionMonths')).toHaveValue('');
    await expect(page.locator('#nextInspectionHours')).toHaveValue('');
    await page.locator('#nextInspectionMonths').fill('12');
    await page.locator('#nextInspectionHours').fill('120');
    await page.locator('#eventDate').fill('2025-04-01');

    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'professional_inspection',
        eventDate: '2025-04-01',
        countsForNextInspection: true,
        nextInspectionMonths: 12,
        nextInspectionHours: 120,
    });
});

test('self-inspections show neither eligibility nor thresholds', async ({page}) => {
    await openAdd(page);
    await page.locator('#eventType').selectOption('self_inspection');
    await expect(page.locator('#countsForNextInspection')).not.toBeVisible();
    await expect(page.locator('#nextInspectionMonths')).not.toBeVisible();
    await expect(page.locator('#nextInspectionHours')).not.toBeVisible();
});

test('unchecking a marked professional omits thresholds from the submission', async ({page}) => {
    await openEdit(page);
    await page.locator('#countsForNextInspection').uncheck();
    await page.locator('#eventType').selectOption('other');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/9$/)).toEqual({
        eventType: 'other',
        eventDate: '2025-02-15',
        performedBy: 'Flight School',
        cost: 175,
        notes: 'Professional notes',
        flightId: 42,
        countsForNextInspection: false,
    });
});

for (const {field, value, error} of [
    {
        field: '#nextInspectionMonths',
        value: '0',
        error: 'Months until next inspection must be a whole number from 1 to 120',
    },
    {
        field: '#nextInspectionMonths',
        value: '-1',
        error: 'Months until next inspection must be a whole number from 1 to 120',
    },
    {
        field: '#nextInspectionMonths',
        value: '1.5',
        error: 'Months until next inspection must be a whole number from 1 to 120',
    },
    {
        field: '#nextInspectionMonths',
        value: '121',
        error: 'Months until next inspection must be a whole number from 1 to 120',
    },
    {
        field: '#nextInspectionHours',
        value: '0',
        error: 'Next inspection due at total flight hours must be a positive whole number',
    },
    {
        field: '#nextInspectionHours',
        value: '-1',
        error: 'Next inspection due at total flight hours must be a positive whole number',
    },
    {
        field: '#nextInspectionHours',
        value: '1.5',
        error: 'Next inspection due at total flight hours must be a positive whole number',
    },
    {field: '#cost', value: '-1', error: 'Cost must be a non-negative whole number'},
]) {
    test(`invalid ${field} value ${value} prevents submission`, async ({page}) => {
        await openAdd(page);
        const submissions = await recordSubmissions(page);
        await page.locator('#eventDate').fill('2024-02-29');
        await page.locator(field).fill(value);
        await page.getByRole('button', {name: 'Submit'}).click();
        await expect(page.getByText(`Error: ${error}`)).toBeVisible();
        expect(submissions()).toBe(0);
    });
}

test('a missing date prevents submission with an error', async ({page}) => {
    await openAdd(page);
    const submissions = await recordSubmissions(page);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('Error: Date must not be empty')).toBeVisible();
    expect(submissions()).toBe(0);
});

test('the submission spy detects a valid submission', async ({page}) => {
    await openAdd(page);
    const submissions = await recordSubmissions(page);
    await page.locator('#eventDate').fill('2024-02-29');
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect.poll(submissions).toBe(1);
});

test('editing a marked professional allows clearing all optional fields', async ({page}) => {
    await openEdit(page);
    await expect(page.locator('#countsForNextInspection')).toBeChecked();
    await expect(page.locator('#eventDate')).toHaveValue('2025-02-15');
    await expect(page.locator('#nextInspectionMonths')).toHaveValue('18');
    await expect(page.locator('#nextInspectionHours')).toHaveValue('150');
    await expect(page.locator('#performedBy')).toHaveValue('Flight School');
    await expect(page.locator('#cost')).toHaveValue('175');
    await expect(page.locator('#notes')).toHaveValue('Professional notes');
    await expect(page.locator('#flightId')).toHaveValue('42');

    await page.locator('#countsForNextInspection').uncheck();
    for (const field of ['#performedBy', '#cost', '#notes']) {
        await page.locator(field).fill('');
    }
    await page.locator('#flightId').selectOption('');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/9$/)).toEqual({
        eventType: 'professional_inspection',
        eventDate: '2025-02-15',
        countsForNextInspection: false,
    });
});

test('unmarked professionals stay unmarked when editing', async ({page}) => {
    await openEdit(page, 10);
    await expect(page.locator('#eventType')).toHaveValue('professional_inspection');
    await expect(page.locator('#countsForNextInspection')).not.toBeChecked();
    await expect(page.locator('#nextInspectionMonths')).not.toBeVisible();
});

test('the flight selector offers the flights of this glider', async ({page}) => {
    await openAdd(page);
    await expect(page.locator('#flightId option')).toHaveText([
        'No linked flight',
        'Flight 7 · 2025-12-31',
        'Flight with ID 43',
    ]);
});

test('a link to a flight moved to another glider is kept when editing', async ({page}) => {
    await openEdit(page, 11);
    await expect(page.locator('#flightId')).toHaveValue('99');
    await expect(page.locator('#flightId option')).toHaveText([
        'No linked flight',
        'Flight 88 · 2025-05-31',
        'Flight 7 · 2025-12-31',
        'Flight with ID 43',
    ]);
    await page.locator('#notes').fill('Edited');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/11$/)).toEqual({
        eventType: 'tree_landing',
        eventDate: '2025-06-01',
        notes: 'Edited',
        flightId: 99,
        countsForNextInspection: false,
    });
});
