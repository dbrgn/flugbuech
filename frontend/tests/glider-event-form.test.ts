import {expect, test, type Locator, type Page} from '@playwright/test';

import type {u53} from '#lib/number-types.ts';

import {logIn, mockProfile} from './helpers';

const GLIDER = {
    id: 1,
    name: 'Ozone Enzo 2',
    manufacturer: 'Ozone',
    model: 'Enzo 2',
    stats: {flights: 42, seconds: 453_600, secondsComplete: true},
};

const GLIDER_FLIGHT = {
    id: 42,
    number: 7,
    launchDate: '2025-12-31',
    launchAt: 'Niesen',
    landingAt: 'Mülenen',
};
const FLIGHT_WITHOUT_NUMBER = {id: 43};
const EDIT_EVENT = {
    id: 9,
    gliderId: 1,
    documents: [],
    eventType: 'professional_inspection',
    eventDate: '2025-02-15',
    countsForNextInspection: true,
    nextInspectionMonths: 18,
    nextInspectionHours: 150,
    performedBy: 'Flight School',
    cost: 175,
    notes: 'Professional notes',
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
    documents: [],
    eventType: 'tree_landing',
    eventDate: '2025-06-01',
    countsForNextInspection: false,
    flight: {id: 99, number: 88, launchDate: '2025-05-31'},
};

function documentJson(id: u53, filename: string): Record<string, unknown> {
    return {
        id,
        filename,
        contentType: 'application/pdf',
        sizeBytes: 1_258_291,
        uploadedAt: '2026-12-21T10:00:00Z',
    };
}

// An event with the maximum number of documents
const FULL_EVENT = {
    id: 13,
    gliderId: 1,
    documents: [1, 2, 3, 4, 5].map((id) => documentJson(id, `doc-${id}.pdf`)),
    eventType: 'repair',
    eventDate: '2025-07-01',
    countsForNextInspection: false,
};

// The currency is well-formed, but unknown to the browser
const XQZ_EVENT = {...UNMARKED_EVENT, id: 14, cost: 60, costCurrency: 'XQZ'};

async function mockEventPage(page: Page): Promise<void> {
    await mockProfile(page);
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [GLIDER]}}));
    await page.route('/api/v1/gliders/1/flights', (route) =>
        route.fulfill({json: {flights: [GLIDER_FLIGHT, FLIGHT_WITHOUT_NUMBER]}}),
    );
    await page.route('/api/v1/gliders/1/events', (route) =>
        route.fulfill({
            json: {
                events: [MOVED_FLIGHT_EVENT, EDIT_EVENT, UNMARKED_EVENT, FULL_EVENT, XQZ_EVENT],
            },
        }),
    );
    await page.route('/api/v1/gliders/1/events/9', (route) => route.fulfill({status: 204}));
    await page.route('/api/v1/gliders/1/events/10', (route) => route.fulfill({status: 204}));
    await page.route('/api/v1/gliders/1/events/11', (route) => route.fulfill({status: 204}));
    await page.route('/api/v1/gliders/1/events/14', (route) => route.fulfill({status: 204}));
    await page.route('/api/v1/gliders/1/events/13', (route) => route.fulfill({status: 204}));
    await page.route('/api/v1/gliders/1/events/', (route) =>
        route.fulfill({status: 201, json: {id: 12}}),
    );
    await logIn(page);
}

/**
 * Count event submissions. Must be called after the page mocks are set up, because Playwright
 * runs the most recently registered matching route first.
 */
async function recordSubmissions(page: Page): Promise<() => u53> {
    let count = 0;
    await page.route('/api/v1/gliders/1/events/', (route) => {
        count += 1;
        return route.fulfill({status: 201, json: {id: 12}});
    });
    return () => count;
}

async function openAdd(page: Page, profile: object = {}): Promise<void> {
    await mockEventPage(page);
    await mockProfile(page, profile);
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

    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'official_inspection',
        eventDate: '2024-02-29',
        performedBy: 'Check Center',
        cost: 250,
        costCurrency: 'CHF',
        notes: 'All good',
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

    // Hidden values are kept while editing
    await page.locator('#countsForNextInspection').check();
    await expect(page.locator('#nextInspectionMonths')).toBeVisible();
    await expect(page.locator('#nextInspectionHours')).toBeVisible();
    await expect(page.locator('#nextInspectionMonths')).toHaveValue('24');
    await expect(page.locator('#nextInspectionHours')).toHaveValue('150');
    await page.locator('#nextInspectionMonths').fill('18');
    await page.locator('#nextInspectionHours').fill('180');
    await page.locator('#countsForNextInspection').uncheck();
    await expect(page.locator('#nextInspectionMonths')).not.toBeVisible();
    await page.locator('#countsForNextInspection').check();
    await expect(page.locator('#nextInspectionMonths')).toHaveValue('18');
    await expect(page.locator('#nextInspectionHours')).toHaveValue('180');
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

for (const {eventType, performerAndCost, flight} of [
    {eventType: 'official_inspection', performerAndCost: true, flight: false},
    {eventType: 'professional_inspection', performerAndCost: true, flight: false},
    {eventType: 'self_inspection', performerAndCost: false, flight: false},
    {eventType: 'repair', performerAndCost: true, flight: false},
    {eventType: 'tree_landing', performerAndCost: false, flight: true},
    {eventType: 'other_incident', performerAndCost: false, flight: true},
    {eventType: 'other', performerAndCost: true, flight: false},
]) {
    test(`${eventType} shows only its fields`, async ({page}) => {
        await openAdd(page);
        await page.locator('#eventType').selectOption(eventType);
        await expect(page.locator('#performedBy')).toBeVisible({visible: performerAndCost});
        await expect(page.locator('#cost')).toBeVisible({visible: performerAndCost});
        await expect(page.locator('#flightId')).toBeVisible({visible: flight});
        await expect(page.locator('#notes')).toBeVisible();
    });
}

test('a linked flight is not saved for a check or repair', async ({page}) => {
    await openAdd(page);
    await page.locator('#eventType').selectOption('tree_landing');
    await page.locator('#flightId').selectOption('42');
    await page.locator('#eventType').selectOption('repair');
    await page.locator('#eventDate').fill('2025-04-01');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'repair',
        eventDate: '2025-04-01',
        countsForNextInspection: false,
    });
});

test('tree landings have neither performer nor cost', async ({page}) => {
    await openAdd(page);
    await page.locator('#performedBy').fill('Rescue team');
    await page.locator('#cost').fill('500');
    await page.locator('#eventType').selectOption('tree_landing');
    await expect(page.locator('#performedBy')).not.toBeVisible();
    await expect(page.locator('#cost')).not.toBeVisible();

    // Hidden values are kept while editing, but not saved
    await page.locator('#eventType').selectOption('repair');
    await expect(page.locator('#performedBy')).toHaveValue('Rescue team');
    await expect(page.locator('#cost')).toHaveValue('500');
    await page.locator('#eventType').selectOption('tree_landing');

    await page.locator('#eventDate').fill('2025-04-01');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'tree_landing',
        eventDate: '2025-04-01',
        countsForNextInspection: false,
    });
});

test('invalid hidden values do not prevent submission', async ({page}) => {
    await openAdd(page);
    await page.locator('#nextInspectionMonths').fill('0');
    await page.locator('#cost').fill('-1');
    await page.locator('#eventType').selectOption('tree_landing');
    await page.locator('#eventDate').fill('2025-04-01');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'tree_landing',
        eventDate: '2025-04-01',
        countsForNextInspection: false,
    });
});

test('the professional mark is not saved for other types', async ({page}) => {
    await openAdd(page);
    await page.locator('#eventType').selectOption('professional_inspection');
    await page.locator('#countsForNextInspection').check();
    await page.locator('#eventType').selectOption('repair');
    await page.locator('#eventDate').fill('2025-04-01');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'repair',
        eventDate: '2025-04-01',
        countsForNextInspection: false,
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
    await page.locator('#eventType').selectOption('repair');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/9$/)).toEqual({
        eventType: 'repair',
        eventDate: '2025-02-15',
        performedBy: 'Flight School',
        cost: 175,
        notes: 'Professional notes',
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
        error: 'Flight hours until next inspection must be a positive whole number',
    },
    {
        field: '#nextInspectionHours',
        value: '-1',
        error: 'Flight hours until next inspection must be a positive whole number',
    },
    {
        field: '#nextInspectionHours',
        value: '1.5',
        error: 'Flight hours until next inspection must be a positive whole number',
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

    await page.locator('#countsForNextInspection').uncheck();
    for (const field of ['#performedBy', '#cost', '#notes']) {
        await page.locator(field).fill('');
    }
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
    await page.locator('#eventType').selectOption('tree_landing');
    await expect(page.locator('#flightId option')).toHaveText([
        'No linked flight',
        'Flight 7 from Niesen to Mülenen · 2025-12-31',
        'Flight with ID 43',
    ]);
});

test('a link to a flight moved to another glider is kept when editing', async ({page}) => {
    await openEdit(page, 11);
    await expect(page.locator('#flightId')).toHaveValue('99');
    await expect(page.locator('#flightId option')).toHaveText([
        'No linked flight',
        'Flight 88 · 2025-05-31',
        'Flight 7 from Niesen to Mülenen · 2025-12-31',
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

test('a network failure while saving shows an error', async ({page}) => {
    await openAdd(page);
    await page.route('/api/v1/gliders/1/events/', (route) => route.abort('internetdisconnected'));
    await page.locator('#eventDate').fill('2025-04-01');
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('The event could not be added')).toBeVisible();
    await expect(page.getByRole('button', {name: 'Submit'})).toBeEnabled();
});

function pdfFile(name: string, size = 100): {name: string; mimeType: string; buffer: Buffer} {
    return {name, mimeType: 'application/pdf', buffer: Buffer.alloc(size, 'a')};
}

/**
 * Mock the document API and record the document requests as "<method> <path and query>".
 *
 * Uploads of files whose name is in {@link failingUploads} fail with HTTP 500.
 */
async function mockDocuments(page: Page, failingUploads = new Set<string>()): Promise<string[]> {
    const requests: string[] = [];
    let nextId = 100;
    await page.route(/\/api\/v1\/gliders\/1\/events\/\d+\/documents/, (route) => {
        const request = route.request();
        const url = new URL(request.url());
        requests.push(`${request.method()} ${url.pathname}${url.search}`);
        if (request.method() === 'DELETE') {
            return route.fulfill({status: 204});
        }
        const filename = url.searchParams.get('filename') ?? '';
        if (failingUploads.has(filename)) {
            return route.fulfill({status: 500});
        }
        nextId += 1;
        return route.fulfill({status: 201, json: documentJson(nextId, filename)});
    });
    return requests;
}

function documentsField(page: Page): Locator {
    return page.locator('.documents-field');
}

test('add event with documents', async ({page}) => {
    await openAdd(page);
    const requests = await mockDocuments(page);
    await page.locator('#eventDate').fill('2025-04-01');
    await page.setInputFiles('#documents', [pdfFile('check 2026.pdf'), pdfFile('invoice.pdf')]);
    await expect(documentsField(page).getByText('check 2026.pdf')).toBeVisible();
    await expect(documentsField(page).getByText('invoice.pdf')).toBeVisible();

    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page).toHaveURL('/gliders/1/');
    expect(requests).toEqual([
        'POST /api/v1/gliders/1/events/12/documents?filename=check%202026.pdf',
        'POST /api/v1/gliders/1/events/12/documents?filename=invoice.pdf',
    ]);
});

test('rejects invalid files inline', async ({page}) => {
    await openAdd(page);
    const requests = await mockDocuments(page);
    await page.locator('#eventDate').fill('2025-04-01');
    await page.setInputFiles('#documents', [
        pdfFile('huge.pdf', 9 * 1024 * 1024),
        {name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('notes')},
        pdfFile('empty.pdf', 0),
    ]);
    const field = documentsField(page);
    await expect(field.locator('li', {hasText: 'huge.pdf'})).toContainText(
        'must not be larger than 8 MiB',
    );
    await expect(field.locator('li', {hasText: 'notes.txt'})).toContainText(
        'File must be a PDF, PNG or JPEG',
    );
    await expect(field.locator('li', {hasText: 'empty.pdf'})).toContainText(
        'File must not be empty',
    );

    // Rejections are cleared on the next pick
    await page.setInputFiles('#documents', [pdfFile('valid.pdf')]);
    await expect(field.getByText('huge.pdf')).not.toBeVisible();
    await expect(field.getByText('valid.pdf')).toBeVisible();

    await field.locator('li', {hasText: 'valid.pdf'}).getByRole('button').click();
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page).toHaveURL('/gliders/1/');
    expect(requests).toEqual([]);
});

test('replace document when at limit', async ({page}) => {
    await openEdit(page, 13);
    const requests = await mockDocuments(page);
    const field = documentsField(page);
    await field.locator('li', {hasText: 'doc-1.pdf'}).getByRole('button', {name: 'Remove'}).click();
    await expect(field.getByText('doc-1.pdf')).not.toBeVisible();
    await page.setInputFiles('#documents', [pdfFile('new.pdf')]);
    await expect(field.locator('li', {hasText: 'new.pdf'})).not.toContainText('at most');

    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page).toHaveURL('/gliders/1/');
    expect(requests).toEqual([
        'DELETE /api/v1/gliders/1/events/13/documents/1',
        'POST /api/v1/gliders/1/events/13/documents?filename=new.pdf',
    ]);
});

test('failed deletion shows the reason and is retried', async ({page}) => {
    await openEdit(page, 13);
    const requests: string[] = [];
    let failDeletion = true;
    await page.route('/api/v1/gliders/1/events/13/documents/1', (route) => {
        requests.push(route.request().method());
        return route.fulfill({status: failDeletion ? 500 : 204});
    });

    await documentsField(page)
        .locator('li', {hasText: 'doc-1.pdf'})
        .getByRole('button', {name: 'Remove'})
        .click();
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('could not be saved: doc-1.pdf (HTTP 500)')).toBeVisible();
    await expect(page).toHaveURL('/gliders/1/events/13/edit/');

    failDeletion = false;
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page).toHaveURL('/gliders/1/');
    expect(requests).toEqual(['DELETE', 'DELETE']);
});

test('too many files rejected', async ({page}) => {
    await openEdit(page, 13);
    await page.setInputFiles('#documents', [pdfFile('extra.pdf')]);
    await expect(documentsField(page).locator('li', {hasText: 'extra.pdf'})).toContainText(
        'An event can have at most 5 documents',
    );
});

test('failed upload keeps event and retries only failed files', async ({page}) => {
    await openAdd(page);
    const failingUploads = new Set(['second.pdf']);
    const requests = await mockDocuments(page, failingUploads);
    const creations = await recordSubmissions(page);
    let edits = 0;
    await page.route('/api/v1/gliders/1/events/12', (route) => {
        edits += 1;
        return route.fulfill({status: 204});
    });

    await page.locator('#eventDate').fill('2025-04-01');
    await page.setInputFiles('#documents', [pdfFile('first.pdf'), pdfFile('second.pdf')]);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('could not be saved: second.pdf')).toBeVisible();
    await expect(page).toHaveURL('/gliders/1/events/12/edit/');
    await expect(documentsField(page).locator('li', {hasText: 'second.pdf'})).toContainText(
        'HTTP 500',
    );
    expect(requests).toHaveLength(2);
    expect(creations()).toBe(1);
    expect(edits).toBe(0);

    failingUploads.clear();
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page).toHaveURL('/gliders/1/');
    expect(requests).toEqual([
        'POST /api/v1/gliders/1/events/12/documents?filename=first.pdf',
        'POST /api/v1/gliders/1/events/12/documents?filename=second.pdf',
        'POST /api/v1/gliders/1/events/12/documents?filename=second.pdf',
    ]);
    expect(creations()).toBe(1);
    expect(edits).toBe(1);
});

test('pending documents count as unsaved changes', async ({page}) => {
    await openAdd(page);
    await page.setInputFiles('#documents', [pdfFile('pending.pdf')]);

    const dialogPromise = page.waitForEvent('dialog');
    const clickPromise = page
        .getByRole('navigation', {name: 'main navigation'})
        .getByRole('link', {name: 'Home'})
        .click();
    const dialog = await dialogPromise;
    expect(dialog.type()).toBe('confirm');
    await dialog.dismiss();
    await clickPromise;
    await expect(page).toHaveURL('/gliders/1/events/add/');
});

test('removing an existing document counts as an unsaved change', async ({page}) => {
    await openEdit(page, 13);
    await documentsField(page)
        .locator('li', {hasText: 'doc-1.pdf'})
        .getByRole('button', {name: 'Remove'})
        .click();

    const dialogPromise = page.waitForEvent('dialog');
    const clickPromise = page
        .getByRole('navigation', {name: 'main navigation'})
        .getByRole('link', {name: 'Home'})
        .click();
    const dialog = await dialogPromise;
    expect(dialog.type()).toBe('confirm');
    await dialog.dismiss();
    await clickPromise;
    await expect(page).toHaveURL('/gliders/1/events/13/edit/');
});

test('the documents field is locked while uploading', async ({page}) => {
    await openAdd(page);
    let releaseUpload: () => void = () => {};
    const uploadReleased = new Promise<void>((resolve) => (releaseUpload = resolve));
    await page.route(/\/api\/v1\/gliders\/1\/events\/12\/documents/, async (route) => {
        await uploadReleased;
        return route.fulfill({status: 201, json: documentJson(100, 'slow.pdf')});
    });

    await page.locator('#eventDate').fill('2025-04-01');
    await page.setInputFiles('#documents', [pdfFile('slow.pdf')]);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('Uploading slow.pdf')).toBeVisible();

    // The whole form, including the file input and the remove buttons, is inert while saving
    await expect(page.locator('form')).toHaveAttribute('inert', '');
    await expect(page.locator('form[inert] #documents')).toHaveCount(1);
    const removeButton = documentsField(page)
        .locator('li', {hasText: 'slow.pdf'})
        .locator('button');
    await expect(removeButton).toHaveCount(1);
    // Inert elements don't receive clicks
    await expect(removeButton.click({timeout: 1000})).rejects.toThrow();
    await expect(page.locator('#documents').click({timeout: 1000})).rejects.toThrow();

    releaseUpload();
    await expect(page).toHaveURL('/gliders/1/');
});

function selectedCurrency(page: Page): Locator {
    return page.locator('#costCurrency option:checked');
}

test('another currency than the default can be selected', async ({page}) => {
    await openAdd(page);
    await expect(selectedCurrency(page)).toHaveText('CHF – Swiss Franc');
    await page.locator('#eventDate').fill('2025-04-01');
    await page.locator('#cost').fill('80');
    await page.locator('#costCurrency').selectOption('EUR');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toMatchObject({
        cost: 80,
        costCurrency: 'EUR',
    });
});

test('a cost without a default currency requires selecting one', async ({page}) => {
    await openAdd(page, {defaultCurrency: undefined});
    const submissions = await recordSubmissions(page);
    await expect(selectedCurrency(page)).toHaveText('Select currency');
    await page.locator('#eventDate').fill('2025-04-01');
    await page.locator('#cost').fill('250');
    const error = page.getByText('Error: Please select a currency');
    await expect(error).toHaveCount(0);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(error).toBeVisible();
    expect(submissions()).toBe(0);

    // Selecting a currency clears the error
    await page.locator('#costCurrency').selectOption('CHF');
    await expect(error).toHaveCount(0);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect.poll(submissions).toBe(1);
});

test('a hidden cost does not require a currency', async ({page}) => {
    await openAdd(page, {defaultCurrency: undefined});
    await page.locator('#cost').fill('500');
    await page.locator('#eventType').selectOption('tree_landing');
    await page.locator('#eventDate').fill('2025-04-01');
    expect(await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/$/)).toEqual({
        eventType: 'tree_landing',
        eventDate: '2025-04-01',
        countsForNextInspection: false,
    });
});

test('an unchanged cost with an unknown currency can be saved', async ({page}) => {
    await openEdit(page, 10);
    // The default currency is not preselected
    await expect(selectedCurrency(page)).toHaveText('Select currency');
    await page.locator('#notes').fill('Fixed typo');
    const payload = await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/10$/);
    expect(payload).toMatchObject({cost: 175, notes: 'Fixed typo'});
    expect(payload).not.toHaveProperty('costCurrency');
});

test('a changed cost with an unknown currency requires selecting one', async ({page}) => {
    await openEdit(page, 10);
    await page.locator('#cost').fill('180');
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('Error: Please select a currency')).toBeVisible();
});

test('a retry compares the cost with the last saved one', async ({page}) => {
    await openEdit(page, 10);
    await mockDocuments(page, new Set(['report.pdf']));
    await page.locator('#cost').fill('90');
    await page.locator('#costCurrency').selectOption('EUR');
    await page.setInputFiles('#documents', [pdfFile('report.pdf')]);
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('could not be saved: report.pdf')).toBeVisible();

    // The event was saved with 90 EUR, so going back to 175 without a currency is a change
    await page.locator('#cost').fill('175');
    await page.locator('#costCurrency').selectOption('Select currency');
    await page.getByRole('button', {name: 'Submit'}).click();
    await expect(page.getByText('Error: Please select a currency')).toBeVisible();
});

test('a currency unknown to the browser is kept', async ({page}) => {
    await openEdit(page, 14);
    await expect(selectedCurrency(page)).toHaveText('XQZ');
    const payload = await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/14$/);
    expect(payload).toMatchObject({cost: 60, costCurrency: 'XQZ'});
});

test('clearing the cost also clears its currency', async ({page}) => {
    await openEdit(page, 14);
    await page.locator('#cost').fill('');
    const payload = await submitAndGetJson(page, /\/api\/v1\/gliders\/1\/events\/14$/);
    expect(payload).not.toHaveProperty('cost');
    expect(payload).not.toHaveProperty('costCurrency');
});
