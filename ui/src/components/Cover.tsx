import { useEffect, useRef, useSyncExternalStore } from "react";
import type { Covers } from "../lib/covers";

/** Say `then` once when `el` is less than one window's height away from being seen. What scrolls is the page, or the inside of a dialog. */
function whenNear(el: Element, then: () => void): () => void {
  const watcher = new IntersectionObserver(
    (seen) => {
      if (!seen.some((e) => e.isIntersecting)) return;
      watcher.disconnect();
      then();
    },
    { root: el.closest(".dialog > div, .content"), rootMargin: "100%" },
  );
  watcher.observe(el);
  return () => watcher.disconnect();
}

/** The picture of a game, or the first letter of its name when there is none. The name is beside it, so a screen reader passes over it. */
export function Cover({ covers, gameId, name }: { covers: Covers; gameId: string; name: string }) {
  const place = useRef<HTMLSpanElement>(null);
  const url = useSyncExternalStore(covers.subscribe, () => covers.of(gameId));
  useEffect(() => whenNear(place.current!, () => covers.want(gameId)), [covers, gameId]);
  return (
    <span className="cover" ref={place} aria-hidden="true">
      {url ? <img src={url} alt="" decoding="async" onError={() => covers.broken(gameId)} /> : url === null && [...name][0]}
    </span>
  );
}
