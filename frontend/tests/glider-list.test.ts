import {expect, test, type Locator, type Page} from '@playwright/test';

import {logIn} from './helpers';

const HOUR = 3600;

interface GliderFixture {
    model: string;
    seconds: number;
    secondsComplete?: boolean;
    until?: string;
    nextInspection?: {dueDate?: string; flightHours?: number};
}

const FIXTURES: GliderFixture[] = [
    {
        model: 'Both overdue',
        seconds: 126 * HOUR,
        nextInspection: {dueDate: '2000-01-01', flightHours: 100},
    },
    {
        model: 'Date overdue',
        seconds: 126 * HOUR,
        nextInspection: {dueDate: '2000-01-01', flightHours: 150},
    },
    {
        model: 'Nothing reached',
        seconds: 126 * HOUR,
        nextInspection: {dueDate: '9999-12-31', flightHours: 150},
    },
    {model: 'No inspection', seconds: 126 * HOUR},
    {
        model: 'No longer owned',
        seconds: 126 * HOUR,
        until: '2020-04-30',
        nextInspection: {dueDate: '2000-01-01', flightHours: 100},
    },
    {
        model: 'Incomplete upcoming',
        seconds: 126 * HOUR,
        secondsComplete: false,
        nextInspection: {flightHours: 150},
    },
    {
        model: 'Incomplete due',
        seconds: 100 * HOUR,
        secondsComplete: false,
        nextInspection: {flightHours: 100},
    },
    {
        model: 'Incomplete overdue',
        seconds: 100 * HOUR + 1,
        secondsComplete: false,
        nextInspection: {flightHours: 100},
    },
];

async function openGliderList(page: Page): Promise<void> {
    const gliders = FIXTURES.map((fixture, index) => ({
        id: index + 1,
        manufacturer: 'Ozone',
        model: fixture.model,
        until: fixture.until,
        stats: {
            flights: 10,
            seconds: fixture.seconds,
            secondsComplete: fixture.secondsComplete ?? true,
        },
        nextInspection: fixture.nextInspection,
    }));
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders}}));
    await logIn(page);
    await page.goto('/gliders/');
    await expect(page.getByRole('columnheader', {name: 'Next inspection'})).toBeVisible();
}

function nextInspectionCell(page: Page, model: string): Locator {
    return page.getByRole('row').filter({hasText: model}).locator('td.next-inspection');
}

test('both reached thresholds are overdue', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Both overdue');
    await expect(cell).toHaveAttribute('data-status', 'overdue');
    await expect(cell.locator('[data-threshold="date"]')).toHaveAttribute('data-status', 'overdue');
    await expect(cell.locator('[data-threshold="date"]')).toContainText('2000-01-01');
    await expect(cell.locator('[data-threshold="hours"]')).toHaveAttribute(
        'data-status',
        'overdue',
    );
    await expect(cell.locator('[data-threshold="hours"]')).toContainText('126 / 100 h');
    await expect(cell.getByText('Overdue')).toHaveCount(2);
});

test('one reached threshold is enough to highlight the reminder', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Date overdue');
    await expect(cell).toHaveAttribute('data-status', 'overdue');
    await expect(cell.locator('[data-threshold="date"]')).toHaveAttribute('data-status', 'overdue');
    await expect(cell.locator('[data-threshold="hours"]')).toHaveAttribute(
        'data-status',
        'upcoming',
    );
    await expect(cell.locator('[data-threshold="hours"]')).toContainText('126 / 150 h');
    await expect(cell.getByText('Overdue')).toHaveCount(1);
});

test('unreached thresholds are upcoming', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Nothing reached');
    await expect(cell).toHaveAttribute('data-status', 'upcoming');
    await expect(cell.locator('[data-threshold="date"]')).toHaveAttribute(
        'data-status',
        'upcoming',
    );
    await expect(cell.locator('[data-threshold="date"]')).toContainText('9999-12-31');
    await expect(cell.locator('[data-threshold="hours"]')).toHaveAttribute(
        'data-status',
        'upcoming',
    );
    await expect(cell.getByText('Overdue')).toHaveCount(0);
    await expect(cell.getByText('Due', {exact: true})).toHaveCount(0);
});

test('gliders without a qualifying threshold show a dash', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'No inspection');
    await expect(cell).toHaveText('-');
    await expect(cell).not.toHaveAttribute('data-status');
});

test('incomplete flight time is shown as a lower bound', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Incomplete upcoming');
    await expect(cell.locator('[data-threshold="date"]')).toHaveCount(0);
    await expect(cell.locator('[data-threshold="hours"]')).toContainText('126+ / 150 h');
    await expect(cell.locator('[data-threshold="hours"]')).toContainText('flight time incomplete');
    await expect(cell).toHaveAttribute('data-status', 'upcoming');
});

test('known hours reaching the threshold are due despite incomplete flight time', async ({
    page,
}) => {
    await openGliderList(page);
    const due = nextInspectionCell(page, 'Incomplete due');
    await expect(due).toHaveAttribute('data-status', 'due');
    await expect(due.locator('[data-threshold="hours"]')).toHaveAttribute('data-status', 'due');
    await expect(due.locator('[data-threshold="hours"]')).toContainText('100+ / 100 h');
    await expect(due.getByText('Due', {exact: true})).toBeVisible();

    const overdue = nextInspectionCell(page, 'Incomplete overdue');
    await expect(overdue).toHaveAttribute('data-status', 'overdue');
    await expect(overdue.locator('[data-threshold="hours"]')).toHaveAttribute(
        'data-status',
        'overdue',
    );
    await expect(overdue.getByText('Overdue')).toBeVisible();
});

test('gliders that are no longer owned omit the reminder', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'No longer owned');
    await expect(cell).toHaveText('-');
    await expect(cell).not.toHaveAttribute('data-status');
});

test('deleting a glider warns that its history is deleted as well', async ({page}) => {
    const glider = {
        id: 1,
        manufacturer: 'Ozone',
        model: 'Unflown',
        stats: {flights: 0, seconds: 0, secondsComplete: true},
    };
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [glider]}}));
    await logIn(page);
    await page.goto('/gliders/');
    await page.getByRole('button', {name: 'Delete Glider'}).click();
    await expect(
        page.getByText(
            'Are you sure that you want to delete the glider “Ozone Unflown”? Any maintenance ' +
                'history of this glider will be deleted as well.',
        ),
    ).toBeVisible();
});
