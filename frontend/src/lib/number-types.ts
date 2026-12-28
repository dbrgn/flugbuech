// Licensing: This file is originally based on `packages/ts-utils/src/integer/` and
// `packages/ts-utils/src/float/` as part of Threema Desktop
// (https://github.com/threema-ch/threema-desktop/), which is released under the AGPLv3 license.

// Number types, which document the expected range of a value.
//
// Note: These are plain aliases, i.e. the compiler accepts any number for each of them. Otherwise,
// every calculation would need an explicit cast, due to the lack of operator overloading. Use the
// type guards and `ensure` functions below, or the schemas in `zod-helpers.ts`, to check values.

/* eslint-disable no-restricted-syntax -- The only place where plain numbers are allowed */

/** Unsigned 8-bit integer. */
export type u8 = number;

/** Unsigned integer that can be represented exactly, e.g. a count or a duration in seconds. */
export type u53 = number;

/** Signed integer that can be represented exactly, e.g. an elevation. */
export type i53 = number;

/**
 * Floating point number, e.g. a coordinate or a distance. Also used for the values of number
 * inputs, which may be fractional until they are validated.
 */
export type f64 = number;

/* eslint-enable no-restricted-syntax */

/**
 * Type guard for {@link u8}.
 */
export function isU8(value: unknown): value is u8 {
    return isU53(value) && value <= 255;
}

/**
 * Ensure that a value is a valid {@link u8}.
 *
 * @throws {Error} If the value is not an integer in the range.
 */
export function ensureU8(value: unknown): u8 {
    if (!isU8(value)) {
        throw new Error(`Value ${value} is not a valid integer in the u8 range`);
    }
    return value;
}

/**
 * Type guard for {@link u53}.
 */
export function isU53(value: unknown): value is u53 {
    return isI53(value) && value >= 0;
}

/**
 * Ensure that a value is a valid {@link u53}.
 *
 * @throws {Error} If the value is not an integer in the range.
 */
export function ensureU53(value: unknown): u53 {
    if (!isU53(value)) {
        throw new Error(`Value ${value} is not a valid integer in the u53 range`);
    }
    return value;
}

/**
 * Type guard for {@link i53}.
 */
export function isI53(value: unknown): value is i53 {
    return Number.isSafeInteger(value);
}

/**
 * Ensure that a value is a valid {@link i53}.
 *
 * @throws {Error} If the value is not an integer in the range.
 */
export function ensureI53(value: unknown): i53 {
    if (!isI53(value)) {
        throw new Error(`Value ${value} is not a valid integer in the i53 range`);
    }
    return value;
}
