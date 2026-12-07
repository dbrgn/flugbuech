import {z} from 'zod';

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
