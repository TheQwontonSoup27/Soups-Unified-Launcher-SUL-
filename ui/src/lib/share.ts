import type { CSSProperties } from "react";

/** How long a bar is, as a part of the longest one. */
export const share = (part: number, longest: number) => ({ "--share": longest === 0 ? 0 : part / longest }) as CSSProperties;
