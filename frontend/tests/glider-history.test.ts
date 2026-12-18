import {expect, test, type Page} from '@playwright/test';

import {logIn} from './helpers';

const GLIDER = {
    id: 1,
    manufacturer: 'Ozone',
    model: 'Enzo 2',
    stats: {flights: 42, seconds: 453_600, secondsComplete: true},
};

function eventFixtures(): Record<string, unknown>[] {
    return [
        {
            id: 40,
            gliderId: 1,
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
            eventType: 'professional_inspection',
            eventDate: '2026-05-01',
            countsForNextInspection: false,
        },
        {
            id: 80,
            gliderId: 1,
            eventType: 'repair',
            eventDate: '2026-01-01',
            countsForNextInspection: false,
        },
        {
            id: 70,
            gliderId: 1,
            eventType: 'tree_landing',
            eventDate: '2026-01-01',
            countsForNextInspection: false,
            flight: {id: 42, number: 7, launchDate: '2025-12-31'},
        },
        {
            id: 60,
            gliderId: 1,
            eventType: 'other',
            eventDate: '2025-12-01',
            countsForNextInspection: false,
            flight: {id: 43},
        },
        {
            id: 20,
            gliderId: 1,
            eventType: 'self_inspection',
            eventDate: '2025-01-01',
            countsForNextInspection: false,
        },
        {
            id: 10,
            gliderId: 1,
            eventType: 'official_inspection',
            eventDate: '2024-04-01',
            countsForNextInspection: false,
            nextInspectionMonths: 24,
            nextInspectionHours: 150,
            performedBy: 'Check Center',
            cost: 250,
            notes: 'All good',
        },
    ];
}

async function mockGlider(page: Page): Promise<void> {
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [GLIDER]}}));
}

async function openHistory(page: Page, events: Record<string, unknown>[]): Promise<void> {
    await mockGlider(page);
    await page.route('/api/v1/gliders/1/events', (route) => route.fulfill({json: {events}}));
    await logIn(page);
    await page.goto('/gliders/1/');
    await expect(page.getByRole('heading', {name: 'Ozone Enzo 2', exact: true})).toBeVisible();
}

test('history shows all event types in the order from the API', async ({page}) => {
    await openHistory(page, eventFixtures());
    const cards = page.locator('[data-event-id]');
    await expect(cards).toHaveCount(7);
    await expect(
        cards.evaluateAll((nodes) => nodes.map((node) => node.getAttribute('data-event-id'))),
    ).resolves.toEqual(['40', '30', '80', '70', '60', '20', '10']);

    for (const [id, label] of [
        ['10', 'Official inspection'],
        ['40', 'Professional inspection'],
        ['20', 'Self-inspection'],
        ['80', 'Repair'],
        ['70', 'Tree landing'],
        ['60', 'Other incident'],
    ] as const) {
        await expect(page.locator(`[data-event-id="${id}"] h3`)).toHaveText(label);
    }

    const official = page.locator('[data-event-id="10"]');
    await expect(official).toContainText('24 months');
    await expect(official).toContainText('150 h total');
    await expect(official).toContainText('Check Center');
    await expect(official).toContainText('250');
    await expect(official).toContainText('All good');
    await expect(official).not.toContainText('two years');

    const markedProfessional = page.locator('[data-event-id="40"]');
    await expect(markedProfessional).toContainText('non-official');
    await expect(markedProfessional).toContainText('Counts toward the next inspection');
    await expect(markedProfessional).toContainText('18 months');
    await expect(markedProfessional).toContainText('170 h total');
    const unmarkedProfessional = page.locator('[data-event-id="30"]');
    await expect(unmarkedProfessional).toContainText('non-official');
    await expect(unmarkedProfessional).not.toContainText('Counts toward the next inspection');

    const flightLink = page.locator('[data-event-id="70"]').getByRole('link', {name: /Flight 7/});
    await expect(flightLink).toHaveAttribute('href', '/flights/42/');
    await expect(flightLink).toContainText('2025-12-31');
    const flightWithoutNumber = page
        .locator('[data-event-id="60"]')
        .getByRole('link', {name: 'Flight with ID 43'});
    await expect(flightWithoutNumber).toHaveAttribute('href', '/flights/43/');
});

test('history shows an empty state', async ({page}) => {
    await openHistory(page, []);
    await expect(page.getByText('No events recorded yet.')).toBeVisible();
});

test('deleting an event removes it after confirmation', async ({page}) => {
    const events = eventFixtures();
    await openHistory(page, events);
    let deletedId: number | undefined;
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

test('the glider list links to its history', async ({page}) => {
    await mockGlider(page);
    await logIn(page);
    await page.goto('/gliders/');
    await expect(page.getByRole('link', {name: 'History'})).toHaveAttribute('href', '/gliders/1/');
});
