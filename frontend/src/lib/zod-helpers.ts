import {z} from 'zod';

import {isI53, isU53, isU8} from '#lib/number-types.ts';

/**
 * A plain date string in "YYYY-MM-DD" format.
 *
 * Kept as string (and not parsed into a `Date`), so that displaying it does
 * not depend on the browser's time zone.
 */
export const SCHEMA_DATE_STRING = z.string().regex(/^\d{4}-\d{2}-\d{2}$/u);

export const SCHEMA_DATETIME_STRING = z
    .string()
    .transform((dateTimeString) => new Date(dateTimeString));

/**
 * Schemas for the types in `number-types.ts`, to be used like `z.number()`.
 *
 * Checked with `refine` instead of converting with the `ensure` functions, because Zod doesn't
 * catch errors thrown in a transform, i.e. the error would not mention the field.
 */
export const numeric = {
    u8: () => z.number().refine(isU8, 'Not a valid u8'),
    u53: () => z.number().refine(isU53, 'Not a valid u53'),
    i53: () => z.number().refine(isI53, 'Not a valid i53'),
    f64: () => z.number(),
};
