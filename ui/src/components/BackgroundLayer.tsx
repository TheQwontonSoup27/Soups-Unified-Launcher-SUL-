import { useEffect, useRef, type ReactNode } from "react";
import { isVideoType } from "../background";
import { useSettings } from "../settings";

/** A muted, looping video that stops while SUL is hidden (minimised), so a game gets the graphics card. */
function MovingBackground({ url }: { url: string }) {
  const video = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const follow = () => {
      if (document.hidden) video.current?.pause();
      // Starting can be refused, for example when the file went away; the picture then simply stands still.
      else video.current?.play().catch(() => undefined);
    };
    document.addEventListener("visibilitychange", follow);
    return () => document.removeEventListener("visibilitychange", follow);
  }, []);
  return <video ref={video} src={url} autoPlay loop muted playsInline />;
}

export function BackgroundLayer() {
  const { bg, wallpapers, custom } = useSettings();
  let media: ReactNode = null;
  if (bg.mode === "custom" && custom) {
    media = isVideoType(custom.type)
      ? <MovingBackground url={custom.url} />
      : <img src={custom.url} alt="" />;
  } else if (bg.mode === "gallery") {
    const w = wallpapers.find((x) => x.id === bg.galleryId);
    if (w) media = <img src={w.file} alt="" />;
  }
  return (
    <div className="bg-layer" aria-hidden>
      {media}
      {media && <div className="bg-dim" style={{ opacity: bg.overlay }} />}
    </div>
  );
}
