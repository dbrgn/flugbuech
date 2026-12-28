import type {i18n as I18nextType} from 'i18next';

import type {u53} from '#lib/number-types.ts';

import type {Glider, GliderCertification} from './api';

/** Range of plausible years of manufacture, also enforced by the API. */
export const YEAR_OF_MANUFACTURE_RANGE = {min: 1900, max: 2100} as const;

/**
 * Label of a certification class. Class names are the same in all languages, only "Uncertified"
 * and "Other" are translated.
 *
 * Note: Translation keys are spelled out, so that the i18n extractor finds them.
 */
export function gliderCertificationLabel(
    certification: GliderCertification,
    i18n: I18nextType,
): string {
    switch (certification) {
        case 'en_a':
            return 'EN A';
        case 'en_b':
            return 'EN B';
        case 'en_c':
            return 'EN C';
        case 'en_d':
            return 'EN D';
        case 'ccc':
            return 'CCC';
        case 'ltf_1':
            return 'LTF 1';
        case 'ltf_1_2':
            return 'LTF 1-2';
        case 'ltf_2':
            return 'LTF 2';
        case 'ltf_2_3':
            return 'LTF 2-3';
        case 'ltf_3':
            return 'LTF 3';
        case 'uncertified':
            return i18n.t('glider.certification--uncertified');
        case 'other':
            return i18n.t('glider.certification--other');
    }
}

/**
 * Total use of a glider including its prior use, or undefined if no prior use is known.
 *
 * Unknown prior flights or hours count as zero.
 */
export function getTotalUse(glider: Glider): {flights: u53; seconds: u53} | undefined {
    if (glider.priorFlights === undefined && glider.priorHours === undefined) {
        return undefined;
    }
    return {
        flights: glider.stats.flights + (glider.priorFlights ?? 0),
        seconds: glider.stats.seconds + (glider.priorHours ?? 0) * 3600,
    };
}
