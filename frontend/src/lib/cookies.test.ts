import {describe, it, expect} from 'vitest';

import {getCookiesMap} from './cookies';

describe('cookies', () => {
    it('can deal with empty cookies', () => {
        expect(getCookiesMap('')).toEqual({});
    });

    it('can parse a single cookie', () => {
        expect(getCookiesMap('a=b')).to.deep.equal({a: 'b'});
    });

    it('can parse multiple cookies', () => {
        expect(getCookiesMap('hello=world;something=asdf;true=false')).to.deep.equal({
            hello: 'world',
            something: 'asdf',
            true: 'false',
        });
    });

    it('ignores cookies without a value, but not with an empty value', () => {
        expect(getCookiesMap('a; b=; c=d')).toStrictEqual({b: '', c: 'd'});
    });
});
