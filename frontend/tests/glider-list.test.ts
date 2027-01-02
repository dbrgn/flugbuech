import {expect, test, type Locator, type Page} from '@playwright/test';

import type {u53} from '#lib/number-types.ts';

import {logIn} from './helpers';

const HOUR = 3600;

// All relative dates are relative to this (local) day
const NOW = new Date(2026, 11, 18, 12, 0);

const OFFICIAL_SOURCE = {eventType: 'official_inspection', eventDate: '2025-05-18'};

interface GliderFixture {
    model: string;
    until?: string;
    // Incomplete flight time in total, but not necessarily since the inspection
    secondsComplete?: boolean;
    nextInspection?: {
        dueDate?: string;
        dueAfterFlightHours?: u53;
        flightSecondsSinceInspection: u53;
        flightSecondsSinceInspectionComplete?: boolean;
        source: {eventType: string; eventDate: string};
    };
}

const FIXTURES: GliderFixture[] = [
    {
        model: 'Both overdue',
        nextInspection: {
            dueDate: '2026-04-10',
            dueAfterFlightHours: 100,
            flightSecondsSinceInspection: 112.5 * HOUR,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Date overdue',
        nextInspection: {
            dueDate: '2026-12-08',
            dueAfterFlightHours: 150,
            flightSecondsSinceInspection: 126 * HOUR,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Nothing reached',
        nextInspection: {
            dueDate: '2028-05-18',
            dueAfterFlightHours: 150,
            flightSecondsSinceInspection: 113.5 * HOUR,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Due today',
        nextInspection: {
            dueDate: '2026-12-18',
            flightSecondsSinceInspection: 0,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Due in years',
        nextInspection: {
            dueDate: '2029-06-01',
            flightSecondsSinceInspection: 0,
            source: {eventType: 'professional_inspection', eventDate: '2026-06-01'},
        },
    },
    {model: 'No inspection'},
    {
        model: 'No longer owned',
        until: '2020-04-30',
        nextInspection: {
            dueDate: '2000-01-01',
            dueAfterFlightHours: 100,
            flightSecondsSinceInspection: 126 * HOUR,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Incomplete upcoming',
        secondsComplete: false,
        nextInspection: {
            dueAfterFlightHours: 150,
            flightSecondsSinceInspection: 126 * HOUR,
            flightSecondsSinceInspectionComplete: false,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Incomplete before inspection only',
        secondsComplete: false,
        nextInspection: {
            dueAfterFlightHours: 150,
            flightSecondsSinceInspection: 126 * HOUR,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Incomplete due',
        secondsComplete: false,
        nextInspection: {
            dueAfterFlightHours: 100,
            flightSecondsSinceInspection: 100 * HOUR,
            flightSecondsSinceInspectionComplete: false,
            source: OFFICIAL_SOURCE,
        },
    },
    {
        model: 'Incomplete overdue',
        secondsComplete: false,
        nextInspection: {
            dueAfterFlightHours: 100,
            flightSecondsSinceInspection: 100 * HOUR + 1,
            flightSecondsSinceInspectionComplete: false,
            source: OFFICIAL_SOURCE,
        },
    },
];

async function openGliderList(page: Page, layout: 'table' | 'list' = 'table'): Promise<void> {
    await page.clock.setFixedTime(NOW);
    const gliders = FIXTURES.map((fixture, index) => ({
        id: index + 1,
        name: `Ozone ${fixture.model}`,
        manufacturer: 'Ozone',
        model: fixture.model,
        until: fixture.until,
        // The total flight time is much higher than the time flown since the inspection
        stats: {
            flights: 10,
            seconds: 500 * HOUR,
            secondsComplete: fixture.secondsComplete ?? true,
        },
        nextInspection:
            fixture.nextInspection === undefined
                ? undefined
                : {
                      ...fixture.nextInspection,
                      flightSecondsSinceInspectionComplete:
                          fixture.nextInspection.flightSecondsSinceInspectionComplete ?? true,
                  },
    }));
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders}}));
    await logIn(page);
    await page.goto('/gliders/');
    await expect(page.getByRole(layout, {name: 'Current gliders'})).toBeVisible();
}

function nextInspectionCell(page: Page, model: string): Locator {
    return page.getByRole('row').filter({hasText: model}).locator('td.next-inspection');
}

function dateLine(cell: Locator): Locator {
    return cell.locator('[data-threshold="date"]');
}

function hoursLine(cell: Locator): Locator {
    return cell.locator('[data-threshold="hours"]');
}

/** The single tag shown once the inspection is due, with the reached reasons on hover. */
function reachedTag(cell: Locator): Locator {
    return cell.locator('[data-reached]');
}

test('reached thresholds are shown as a single overdue tag', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Both overdue');
    await expect(cell).toHaveAttribute('data-status', 'overdue');
    await expect(reachedTag(cell)).toHaveText('Overdue');
    await expect(reachedTag(cell)).toHaveClass(/is-danger/);
    await expect(reachedTag(cell)).toHaveAttribute(
        'title',
        '8 months overdue · 12 flight hours overdue · Set by the official inspection on 2025-05-18',
    );
    // No "or" alternatives once the inspection is due
    await expect(dateLine(cell)).toHaveCount(0);
    await expect(hoursLine(cell)).toHaveCount(0);
});

test('one reached threshold is enough, the other one does not matter', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Date overdue');
    await expect(cell).toHaveAttribute('data-status', 'overdue');
    await expect(cell).toHaveText('Overdue', {useInnerText: true});
    await expect(reachedTag(cell)).toHaveAttribute(
        'title',
        '10 days overdue · Set by the official inspection on 2025-05-18',
    );
});

test('unreached thresholds are upcoming, with details on hover', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Nothing reached');
    await expect(cell).toHaveAttribute('data-status', 'upcoming');
    await expect(dateLine(cell)).toHaveText('due in 17 months');
    await expect(dateLine(cell)).toHaveAttribute(
        'title',
        '2028-05-18 · Set by the official inspection on 2025-05-18',
    );
    await expect(hoursLine(cell)).toHaveText('or after 37 flight hours');
    await expect(hoursLine(cell)).toHaveAttribute(
        'title',
        '113 of 150 flight hours flown · Set by the official inspection on 2025-05-18',
    );
    await expect(cell.locator('.tag')).toHaveCount(0);
});

test('a due date of today is due, but not overdue', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Due today');
    await expect(cell).toHaveAttribute('data-status', 'due');
    await expect(reachedTag(cell)).toHaveText('Due');
    await expect(reachedTag(cell)).toHaveClass(/is-warning/);
    await expect(reachedTag(cell)).toHaveAttribute('title', /^due today · /);
});

test('distant due dates are shown in years, with a professional source', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Due in years');
    await expect(dateLine(cell)).toHaveText('due in 2 years');
    await expect(dateLine(cell)).toHaveAttribute(
        'title',
        '2029-06-01 · Set by the professional inspection on 2026-06-01',
    );
});

test('gliders without a qualifying threshold show a dash', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'No inspection');
    await expect(cell).toHaveText('-');
    await expect(cell).not.toHaveAttribute('data-status');
});

test('incomplete flight time refers to the footnote', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Incomplete upcoming');
    await expect(dateLine(cell)).toHaveCount(0);
    await expect(hoursLine(cell)).toHaveText('due after 24 flight hours 1');
    await expect(hoursLine(cell).locator('sup')).toHaveText('1');
    await expect(cell).toHaveAttribute('data-status', 'upcoming');
});

test('incomplete flight time before the inspection does not matter', async ({page}) => {
    await openGliderList(page);
    const cell = nextInspectionCell(page, 'Incomplete before inspection only');
    await expect(hoursLine(cell)).toHaveText('due after 24 flight hours');
    await expect(hoursLine(cell).locator('sup')).toHaveCount(0);
});

test('known hours reaching the threshold are due despite incomplete flight time', async ({
    page,
}) => {
    await openGliderList(page);
    const due = nextInspectionCell(page, 'Incomplete due');
    await expect(due).toHaveAttribute('data-status', 'due');
    await expect(reachedTag(due)).toHaveText('Due');
    await expect(reachedTag(due)).toHaveAttribute('title', /^flight hours reached · /);
    await expect(due.locator('sup')).toHaveText('1');

    const overdue = nextInspectionCell(page, 'Incomplete overdue');
    await expect(overdue).toHaveAttribute('data-status', 'overdue');
    await expect(reachedTag(overdue)).toHaveText('Overdue');
});

test('current and former gliders are listed in separate tables', async ({page}) => {
    await openGliderList(page);

    const current = page.getByRole('table', {name: 'Current gliders'});
    await expect(current.locator('tbody tr')).toHaveCount(FIXTURES.length - 1);
    await expect(current).not.toContainText('No longer owned');
    await expect(current.getByRole('columnheader', {name: 'Until'})).toHaveCount(0);

    // Inspections don't matter anymore for gliders that are no longer owned
    const former = page.getByRole('table', {name: 'Former gliders'});
    await expect(former.locator('tbody tr')).toHaveCount(1);
    await expect(former).toContainText('No longer owned');
    await expect(former).toContainText('2020-04-30');
    await expect(former.getByRole('columnheader', {name: 'Next inspection'})).toHaveCount(0);
    await expect(former.locator('td.next-inspection')).toHaveCount(0);
});

test('without current gliders, there is no table for them', async ({page}) => {
    const glider = {
        id: 1,
        name: 'Ozone Sold',
        manufacturer: 'Ozone',
        model: 'Sold',
        until: '2020-04-30',
        stats: {flights: 10, seconds: 10 * HOUR, secondsComplete: true},
    };
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [glider]}}));
    await logIn(page);
    await page.goto('/gliders/');
    await expect(page.getByRole('table', {name: 'Former gliders'})).toBeVisible();
    await expect(page.getByRole('table')).toHaveCount(1);
    await expect(page.getByRole('heading', {name: 'Current gliders'})).toHaveCount(0);
});

test('deleting a glider warns that its history and documents are deleted as well', async ({
    page,
}) => {
    const glider = {
        id: 1,
        name: 'Ozone Unflown',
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
                'history of this glider, including attached documents, will be deleted as well.',
        ),
    ).toBeVisible();
});

test('the glider list shows the glider name', async ({page}) => {
    const glider = {
        id: 1,
        name: 'Advance Xi (23, 2024)',
        manufacturer: 'Advance',
        model: 'Xi',
        size: '23',
        stats: {flights: 0, seconds: 0, secondsComplete: true},
    };
    await page.route('/api/v1/gliders', (route) => route.fulfill({json: {gliders: [glider]}}));
    await logIn(page);
    await page.goto('/gliders/');
    await expect(
        page.getByRole('cell', {name: 'Advance Xi (23, 2024)', exact: true}),
    ).toBeVisible();
    // Without former gliders, there is no table for them
    await expect(page.getByRole('table')).toHaveCount(1);
    await page.getByRole('button', {name: 'Delete Glider'}).click();
    await expect(
        page.getByText('Are you sure that you want to delete the glider “Advance Xi (23, 2024)”?'),
    ).toBeVisible();
});

test.describe('on mobile', () => {
    test.use({viewport: {width: 360, height: 740}});

    async function openCard(page: Page, model: string): Promise<Locator> {
        await openGliderList(page, 'list');
        return page.getByRole('listitem').filter({hasText: model});
    }

    test('cards are shown instead of the tables', async ({page}) => {
        await openGliderList(page, 'list');
        await expect(page.getByRole('table')).toHaveCount(0);
        const current = page.getByRole('list', {name: 'Current gliders'});
        await expect(current.getByRole('listitem')).toHaveCount(FIXTURES.length - 1);

        const former = page.getByRole('list', {name: 'Former gliders'});
        await expect(former.getByRole('listitem')).toHaveCount(1);
        await expect(former).toContainText('10 flights · 500:00 h');
        await expect(former).toContainText('Until 2020-04-30');
        // Inspections don't matter anymore for gliders that are no longer owned
        await expect(former).not.toContainText('Next inspection');
    });

    test('the reasons for a due inspection are visible', async ({page}) => {
        const card = await openCard(page, 'Both overdue');
        await expect(card.getByText('8 months overdue', {exact: true})).toBeVisible();
        await expect(card.getByText('12 flight hours overdue', {exact: true})).toBeVisible();
    });

    test('the name and actions of a card are available', async ({page}) => {
        const card = await openCard(page, 'Due today');
        await expect(card.getByRole('link', {name: 'Ozone Due today'})).toHaveAttribute(
            'href',
            '/gliders/4/',
        );
        await expect(card.getByRole('link', {name: 'Edit Glider'})).toBeVisible();
        // Only gliders without flights can be deleted
        await expect(card.getByRole('button', {name: 'Delete Glider'})).toHaveCount(0);
    });
});
