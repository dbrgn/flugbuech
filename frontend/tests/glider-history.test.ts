import {expect, test, type Locator, type Page} from '@playwright/test';

import {unwrap} from '#lib/assert.ts';
import type {u53} from '#lib/number-types.ts';

import {expectTableValue, logIn, mockProfile} from './helpers';

const GLIDER = {
    id: 1,
    name: 'Ozone Enzo 2',
    manufacturer: 'Ozone',
    model: 'Enzo 2',
    since: '2024-03-01',
    source: 'Flight school',
    cost: 4200,
    costCurrency: 'CHF',
    comment: 'Bought used',
    stats: {flights: 42, seconds: 453_600, secondsComplete: true},
    nextInspection: {
        dueDate: '2099-03-01',
        dueAfterFlightHours: 150,
        flightSecondsSinceInspection: 113 * 3600,
        flightSecondsSinceInspectionComplete: false,
        source: {eventType: 'official_inspection', eventDate: '2024-04-01'},
    },
};

function eventFixtures(): Record<string, unknown>[] {
    return [
        {
            id: 40,
            gliderId: 1,
            documents: [],
            eventType: 'professional_inspection',
            eventDate: '2026-06-01',
            countsForNextInspection: true,
            nextInspectionMonths: 18,
            nextInspectionHours: 170,
            performedBy: 'Flight School',
        },
        {
            id: 30,
            gliderId: 1,
            documents: [],
            eventType: 'professional_inspection',
            eventDate: '2026-05-01',
            countsForNextInspection: false,
        },
        {
            id: 80,
            gliderId: 1,
            documents: [],
            eventType: 'repair',
            eventDate: '2026-01-01',
            countsForNextInspection: false,
        },
        {
            id: 70,
            gliderId: 1,
            documents: [],
            eventType: 'tree_landing',
            eventDate: '2026-01-01',
            countsForNextInspection: false,
            flight: {
                id: 42,
                number: 7,
                launchDate: '2025-12-31',
                launchAt: 'Niesen',
                landingAt: 'Mülenen',
            },
        },
        {
            id: 60,
            gliderId: 1,
            documents: [],
            eventType: 'other_incident',
            eventDate: '2025-12-01',
            countsForNextInspection: false,
            flight: {id: 43},
        },
        {
            id: 50,
            gliderId: 1,
            documents: [],
            eventType: 'other',
            eventDate: '2025-06-01',
            countsForNextInspection: false,
            performedBy: 'SHV',
        },
        {
            id: 20,
            gliderId: 1,
            documents: [],
            eventType: 'self_inspection',
            eventDate: '2025-01-01',
            countsForNextInspection: false,
        },
        {
            id: 10,
            gliderId: 1,
            documents: [],
            eventType: 'official_inspection',
            eventDate: '2024-04-01',
            countsForNextInspection: false,
            nextInspectionMonths: 24,
            nextInspectionHours: 150,
            performedBy: 'Check Center',
            cost: 250,
            costCurrency: 'EUR',
            notes: 'All good',
        },
    ];
}

/**
 * Expect a detail row with the label and the exact value, including non-breaking spaces.
 */
async function expectDetail(event: Locator, label: string, value: string): Promise<void> {
    const dt = event.locator('dt', {hasText: label});
    await expect(dt).toHaveCount(1);
    const dd = dt.locator('xpath=following-sibling::dd[1]');
    expect(await dd.evaluate((node) => node.textContent?.trim())).toBe(value);
}

async function mockGlider(page: Page, glider: Record<string, unknown> = GLIDER): Promise<void> {
    await mockProfile(page);
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [glider]}}));
}

async function openHistory(
    page: Page,
    events: Record<string, unknown>[],
    glider: Record<string, unknown> = GLIDER,
): Promise<void> {
    await mockGlider(page, glider);
    await page.route('/api/v1/gliders/1/events', (route) => route.fulfill({json: {events}}));
    await logIn(page);
    await page.goto('/gliders/1/');
    await expect(page.getByRole('heading', {name: 'Ozone Enzo 2', exact: true})).toBeVisible();
}

test('history shows all event types in the order from the API', async ({page}) => {
    await openHistory(page, eventFixtures());
    const cards = page.locator('[data-event-id]');
    await expect(cards).toHaveCount(8);
    await expect(
        cards.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('data-event-id'))),
    ).resolves.toEqual(['40', '30', '80', '70', '60', '50', '20', '10']);

    for (const [id, label] of [
        ['10', 'Official inspection'],
        ['40', 'Professional inspection'],
        ['20', 'Self-inspection'],
        ['80', 'Repair'],
        ['70', 'Tree landing'],
        ['60', 'Other incident'],
        ['50', 'Other event'],
    ] as const) {
        await expect(page.locator(`[data-event-id="${id}"] h3`)).toHaveText(label);
    }

    const official = page.locator('[data-event-id="10"]');
    await expectDetail(official, 'Months until next inspection', '24\u00a0months');
    await expectDetail(official, 'Flight hours until next inspection', '150\u00a0h');
    await expect(official).toContainText('Check Center');
    await expect(official).toContainText('250');
    await expectDetail(official, 'Notes', 'All good');
    await expect(official).not.toContainText('two years');

    const markedProfessional = page.locator('[data-event-id="40"]');
    await expect(markedProfessional).toContainText('non-official');
    await expect(markedProfessional).toContainText('Counts toward the next inspection');
    await expectDetail(markedProfessional, 'Months until next inspection', '18\u00a0months');
    await expectDetail(markedProfessional, 'Flight hours until next inspection', '170\u00a0h');
    const unmarkedProfessional = page.locator('[data-event-id="30"]');
    await expect(unmarkedProfessional).toContainText('non-official');
    await expect(unmarkedProfessional).not.toContainText('Counts toward the next inspection');

    const flightLink = page.locator('[data-event-id="70"]').getByRole('link', {name: /Flight 7/});
    await expect(flightLink).toHaveAttribute('href', '/flights/42/');
    await expect(flightLink).toHaveText('Flight 7 from Niesen to Mülenen · 2025-12-31');
    const flightWithoutNumber = page
        .locator('[data-event-id="60"]')
        .getByRole('link', {name: 'Flight with ID 43'});
    await expect(flightWithoutNumber).toHaveAttribute('href', '/flights/43/');
});

test('history shows the acquisition and end of ownership of the glider', async ({page}) => {
    await openHistory(page, eventFixtures(), {...GLIDER, until: '2026-01-01'});
    const entries = page.locator('[data-timeline-entry]');
    await expect(
        entries.evaluateAll((nodes) =>
            nodes.map(
                (node) =>
                    node.getAttribute('data-event-id') ?? node.getAttribute('data-timeline-entry'),
            ),
        ),
    ).resolves.toEqual([
        '40',
        '30',
        // Ownership ends after the events of the same day
        'end_of_ownership',
        '80',
        '70',
        '60',
        '50',
        '20',
        '10',
        'acquisition',
    ]);

    const acquisition = page.locator('[data-timeline-entry="acquisition"]');
    await expect(acquisition.locator('h3')).toHaveText('Acquisition');
    await expect(acquisition).toContainText('2024-03-01');
    await expectDetail(acquisition, 'Source', 'Flight school');
    await expectDetail(acquisition, 'Cost', 'CHF\u00a04,200');
    await expectDetail(page.locator('[data-event-id="10"]'), 'Cost', '€250');
    await expect(acquisition.getByRole('button')).toHaveCount(0);
    await expect(acquisition.getByRole('link')).toHaveCount(0);

    const endOfOwnership = page.locator('[data-timeline-entry="end_of_ownership"]');
    await expect(endOfOwnership.locator('h3')).toHaveText('End of ownership');
    await expect(endOfOwnership).toContainText('2026-01-01');
    await expect(endOfOwnership.locator('dl')).toHaveCount(0);
    await expect(endOfOwnership.getByRole('button')).toHaveCount(0);
    await expect(endOfOwnership.getByRole('link')).toHaveCount(0);
});

test('history shows an empty state', async ({page}) => {
    await openHistory(page, [], {...GLIDER, since: undefined});
    await expect(page.getByText('No events recorded yet.')).toBeVisible();
});

test('history without events shows the acquisition instead of the empty state', async ({page}) => {
    await openHistory(page, []);
    await expect(page.locator('[data-timeline-entry="acquisition"]')).toBeVisible();
    await expect(page.getByText('No events recorded yet.')).toHaveCount(0);
});

test('deleting an event removes it after confirmation', async ({page}) => {
    const events = eventFixtures();
    await openHistory(page, events);
    let deletedId: u53 | undefined;
    await page.route('/api/v1/gliders/1/events/10', (route) => {
        if (route.request().method() !== 'DELETE') {
            return route.continue();
        }
        deletedId = 10;
        events.splice(
            events.findIndex((event) => event.id === deletedId),
            1,
        );
        return route.fulfill({status: 204});
    });

    await page.locator('[data-event-id="10"]').getByRole('button', {name: 'Delete event'}).click();
    await page.getByRole('button', {name: 'Yes, delete'}).click();
    await expect.poll(() => deletedId).toBe(10);
    await expect(page.locator('[data-event-id="10"]')).toHaveCount(0);
    await expect(page.getByText('Event successfully deleted')).toBeVisible();
});

test('the glider list links to the glider page', async ({page}) => {
    await mockGlider(page);
    await logIn(page);
    await page.goto('/gliders/');
    await expect(page.getByRole('link', {name: 'View Glider'})).toHaveAttribute(
        'href',
        '/gliders/1/',
    );
});

test('a cost without a currency is shown as a plain number', async ({page}) => {
    await openHistory(page, [], {...GLIDER, costCurrency: undefined});
    await expectTableValue(page.locator('.glider-details'), 'Cost', '4,200');
});

test('the glider page shows the glider details and next inspection', async ({page}) => {
    await openHistory(page, []);
    const details = page.locator('.glider-details');
    await expectTableValue(details, 'Since', '2024-03-01');
    await expectTableValue(details, 'Source', 'Flight school');
    await expectTableValue(details, 'Cost', 'CHF\u00a04,200');
    await expectTableValue(details, 'Flights', '42');
    await expectTableValue(details, 'Flight hours', '126:00');
    await expectTableValue(details, 'Comment', 'Bought used');
    await expectTableValue(details, 'Until', '-');

    // The next inspection is shown as progress bars for time and flight hours
    const nextInspection = details.locator('.next-inspection');
    const time = nextInspection.locator('[data-threshold="date"]');
    await expect(time).toContainText('Time');
    await expect(time).toContainText('due in');
    await expect(time.locator('progress')).toHaveClass(/is-info/);
    const hours = nextInspection.locator('[data-threshold="hours"]');
    await expect(hours).toContainText('113 of 150 flight hours flown');
    await expect(hours.locator('sup')).toHaveText('1');
    await expect(hours.locator('progress')).toHaveAttribute('value', String(113 * 3600));
    await expect(hours.locator('progress')).toHaveAttribute('max', String(150 * 3600));
    // Incomplete flight time since the inspection is explained in the footnote
    await expect(
        page.getByText('Warning: There are flights without launch or landing date/time'),
    ).toBeVisible();

    await expect(page.getByRole('link', {name: 'Edit this glider'})).toHaveAttribute(
        'href',
        '/gliders/1/edit/',
    );
    await expect(page.getByRole('heading', {name: 'History'})).toBeVisible();
});

test('the glider edit page points to the history on the glider page', async ({page}) => {
    await mockGlider(page);
    await logIn(page);
    await page.goto('/gliders/1/edit/');
    await expect(page.getByText('Checks, repairs and incidents are recorded')).toBeVisible();
    await expect(page.getByRole('link', {name: 'glider page'})).toHaveAttribute(
        'href',
        '/gliders/1/',
    );
});

test('a network failure while deleting shows an error and allows retrying', async ({page}) => {
    await openHistory(page, eventFixtures());
    let deleted = false;
    await page.route('/api/v1/gliders/1/events/10', (route) => {
        deleted = true;
        return route.fulfill({status: 204});
    });
    // While offline, reloading the data fails as well
    await page.route('/api/v1/**', (route) => route.abort('internetdisconnected'));

    await page.locator('[data-event-id="10"]').getByRole('button', {name: 'Delete event'}).click();
    await page.getByRole('button', {name: 'Yes, delete'}).click();
    await expect(page.getByText('The event could not be deleted')).toBeVisible();
    await page.getByRole('button', {name: 'Close'}).click();

    // The event is still there, and deleting it again works
    await page.unroute('/api/v1/**');
    await page.locator('[data-event-id="10"]').getByRole('button', {name: 'Delete event'}).click();
    await expect(page.getByRole('button', {name: 'Yes, delete'})).toBeEnabled();
    await page.getByRole('button', {name: 'Yes, delete'}).click();
    await expect.poll(() => deleted).toBe(true);
});

test('history shows document download links', async ({page}) => {
    const events = eventFixtures();
    unwrap(events[7]).documents = [
        {
            id: 901,
            filename: 'check.pdf',
            contentType: 'application/pdf',
            sizeBytes: 2048,
            uploadedAt: '2024-04-02T10:00:00Z',
        },
        {
            id: 902,
            filename: 'photo.jpg',
            contentType: 'image/jpeg',
            sizeBytes: 1_500_000,
            uploadedAt: '2024-04-02T10:01:00Z',
        },
    ];
    // Event 20 has no other details, so the list only appears through its documents
    unwrap(events[6]).documents = [
        {
            id: 903,
            filename: 'self.png',
            contentType: 'image/png',
            sizeBytes: 10,
            uploadedAt: '2025-01-02T10:00:00Z',
        },
    ];
    await openHistory(page, events);

    const event = page.locator('[data-event-id="10"]');
    await expect(event.locator('dt', {hasText: 'Documents'})).toHaveCount(1);
    for (const [id, filename, size] of [
        [901, 'check.pdf', '2.0 KiB'],
        [902, 'photo.jpg', '1.4 MiB'],
    ] as const) {
        const link = event.getByRole('link', {name: new RegExp(filename)});
        await expect(link).toHaveAttribute('href', `/api/v1/gliders/1/events/10/documents/${id}`);
        await expect(link).toHaveAttribute('rel', 'external');
        await expect(link).toContainText(filename);
        await expect(link.locator('xpath=..')).toContainText(size);
    }
    await expect(event.locator('.fa-file-pdf')).toHaveCount(1);
    await expect(event.locator('.fa-file-image')).toHaveCount(1);

    await expect(page.locator('[data-event-id="20"] dt', {hasText: 'Documents'})).toHaveCount(1);
    await expect(page.locator('[data-event-id="80"] dl')).toHaveCount(0);
    await expect(page.locator('[data-event-id="80"]')).not.toContainText('Documents');
});

test.describe('in a Swiss browser', () => {
    test.use({locale: 'de-CH'});

    test('costs are shown in the Swiss format', async ({page}) => {
        await openHistory(page, []);
        const details = page.locator('.glider-details');
        await expectTableValue(details, 'Kosten', "CHF\u00a04'200");
    });

    test('costs are shown in the Swiss format with another app language', async ({page}) => {
        await page.addInitScript(() => localStorage.setItem('language', 'en'));
        await openHistory(page, []);
        const details = page.locator('.glider-details');
        await expectTableValue(details, 'Cost', "CHF\u00a04'200");
    });
});
