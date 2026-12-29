import {loadApiProfile} from '../../profile/api';

export interface Data {
    /** Currency to preselect for the cost */
    readonly defaultCurrency?: string;
}

export async function load({fetch, url}): Promise<Data> {
    const {defaultCurrency} = await loadApiProfile(fetch, url.pathname);
    return {defaultCurrency};
}
