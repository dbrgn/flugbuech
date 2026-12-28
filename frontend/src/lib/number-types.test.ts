import {describe, expect, it} from 'vitest';

import {ensureI53, ensureU53, ensureU8, isI53, isU53, isU8} from './number-types';
import {numeric} from './zod-helpers';

const MAX = Number.MAX_SAFE_INTEGER;
const MIN = Number.MIN_SAFE_INTEGER;
const NEVER_INTEGERS = [1.5, NaN, Infinity, -Infinity, MAX + 1, MIN - 1, '1', null, undefined];

describe.each([
    {
        type: 'u8',
        is: isU8,
        ensure: ensureU8,
        schema: numeric.u8(),
        valid: [0, 255],
        invalid: [-1, 256],
    },
    {
        type: 'u53',
        is: isU53,
        ensure: ensureU53,
        schema: numeric.u53(),
        valid: [0, MAX],
        invalid: [-1],
    },
    {
        type: 'i53',
        is: isI53,
        ensure: ensureI53,
        schema: numeric.i53(),
        valid: [MIN, 0, MAX],
        invalid: [],
    },
])('$type', ({type, is, ensure, schema, valid, invalid}) => {
    it.each(valid)('accepts %s', (value) => {
        expect(is(value)).toBe(true);
        expect(ensure(value)).toBe(value);
        expect(schema.parse(value)).toBe(value);
    });

    it.each([...invalid, ...NEVER_INTEGERS])('rejects %s', (value) => {
        expect(is(value)).toBe(false);
        expect(() => ensure(value)).toThrow(`in the ${type} range`);
        expect(schema.safeParse(value).success).toBe(false);
    });
});

describe('f64', () => {
    it('accepts fractions, but not NaN', () => {
        expect(numeric.f64().parse(-46.5)).toBe(-46.5);
        expect(numeric.f64().safeParse(NaN).success).toBe(false);
    });
});
