/**
 * This type allows to verify at compile time that `TPartial` contains only properties from type
 * `T`, all optional. It's similar to recursively applying {@link Partial} while ensuring that no
 * extra keys are present.
 */
export type StrictPartial<TPartial, T extends TPartial> = TPartial extends object
    ? {
          [P in keyof TPartial]?: P extends keyof TPartial
              ? StrictPartial<TPartial[P], T[P]>
              : never;
      }
    : TPartial;

/**
 * Make all properties of `T` nullable, e.g. for the values of form inputs, which are `null` when
 * empty. (Unlike {@link Partial}, which makes them optional, i.e. `undefined`.)
 */
export type Nullable<T> = {[K in keyof T]: T[K] | null};
