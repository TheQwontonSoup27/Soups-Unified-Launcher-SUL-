// What the app sends is looked at before it is used: a wrong shape would otherwise crash the page.

/** An object with all of these names. */
export const has = (o: unknown, names: string[]): boolean => typeof o === "object" && o !== null && names.every((name) => name in o);

/** A list of objects that all have these names. */
export const isList = (list: unknown, names: string[]): boolean => Array.isArray(list) && list.every((o) => has(o, names));

export const notUnderstood = (what: string): Error => new Error(`The app sent the ${what} in a shape this page does not understand, so they were not used.`);
