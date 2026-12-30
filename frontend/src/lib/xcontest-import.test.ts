import {describe, expect, it} from 'vitest';

import {parseFlightMessage} from './xcontest-import';

const FLIGHT_URL = 'https://www.xcontest.org/2026/world/en/flights/detail:foo/8.8.2026/12:39';
const IGC = new TextEncoder().encode('AXCT\r\n').buffer;

/**
 * Flight data as returned by the XContest API, limited to the relevant fields.
 */
function flightData({
    route = {type: 'FREE_FLIGHT', distance: 32.316},
    ...rest
}: {route?: object; comment?: unknown; igc?: unknown} = {}): object {
    return {id: 1, comment: '<p>Hi</p>', igc: {name: 'a.igc'}, league: {route}, ...rest};
}

function message(overrides: object = {}): object {
    return {
        type: 'flugbuech:flight',
        url: FLIGHT_URL,
        flight: flightData(),
        igc: IGC,
        ...overrides,
    };
}

describe('parseFlightMessage', () => {
    it('extracts all values of a complete flight', async () => {
        const flight = parseFlightMessage(message());
        expect(flight).toMatchObject({
            url: FLIGHT_URL,
            tracktype: 'free_flight',
            distance: 32.316,
            commentHtml: '<p>Hi</p>',
            result: 'complete',
        });
        expect(flight?.igcFile?.name).toBe('a.igc');
        expect(await flight?.igcFile?.text()).toBe('AXCT\r\n');
    });

    it.each([
        ['FREE_FLIGHT', 'free_flight'],
        ['FREE_TRIANGLE', 'flat_triangle'],
        ['FAI_TRIANGLE', 'fai_triangle'],
        ['SOMETHING_NEW', undefined],
    ])('maps the route type %s to %s', (type, expected) => {
        const flight = flightData({route: {type, distance: 1}});
        expect(parseFlightMessage(message({flight}))?.tracktype).toBe(expected);
    });

    it('only drops the field with an unexpected type', () => {
        const flight = flightData({route: {type: 'FAI_TRIANGLE', distance: '32'}});
        expect(parseFlightMessage(message({flight}))).toMatchObject({
            tracktype: 'fai_triangle',
            distance: undefined,
            commentHtml: '<p>Hi</p>',
        });
        expect(
            parseFlightMessage(message({flight: flightData({comment: 42, igc: 'x'})})),
        ).toMatchObject({tracktype: 'free_flight', distance: 32.316, commentHtml: undefined});
    });

    it('treats an empty comment as missing', () => {
        const flight = flightData({comment: ''});
        expect(parseFlightMessage(message({flight}))).toMatchObject({
            commentHtml: undefined,
            result: 'complete',
        });
    });

    it.each([
        ['the IGC file', {igc: undefined}],
        ['an empty IGC file', {igc: new ArrayBuffer(0)}],
        [
            'an IGC file (web page instead)',
            {igc: new TextEncoder().encode('\n<!DOCTYPE html>').buffer},
        ],
        ['the flight data', {flight: undefined}],
        ['the flight data (error response)', {flight: {error: 'Forbidden'}}],
    ])('is partial without %s', (_, overrides) => {
        expect(parseFlightMessage(message(overrides))?.result).toBe('partial');
    });

    it('is failed without flight data and IGC file, but keeps the URL', () => {
        expect(parseFlightMessage(message({flight: undefined, igc: undefined}))).toEqual({
            url: FLIGHT_URL,
            tracktype: undefined,
            distance: undefined,
            commentHtml: undefined,
            igcFile: undefined,
            result: 'failed',
        });
    });

    it.each([undefined, {}, {name: 'track.txt'}, {name: 7}])(
        'uses a default name for the IGC file if the name is unusable (%j)',
        (igc) => {
            const flight = flightData({igc});
            expect(parseFlightMessage(message({flight}))?.igcFile?.name).toBe('xcontest.igc');
        },
    );

    it('removes the hash of the URL', () => {
        expect(parseFlightMessage(message({url: `${FLIGHT_URL}#fd=route`}))?.url).toBe(FLIGHT_URL);
    });

    it.each(['https://evil.example/', 'javascript:alert(1)', 'nope', 42])(
        'drops the URL if it does not belong to XContest (%s)',
        (url) => {
            const flight = parseFlightMessage(message({url}));
            expect(flight?.url).toBeUndefined();
            expect(flight?.result).toBe('complete');
        },
    );

    it.each([null, undefined, 'x', {}, {type: 'other'}])('ignores other messages (%j)', (data) => {
        expect(parseFlightMessage(data)).toBeUndefined();
    });
});
