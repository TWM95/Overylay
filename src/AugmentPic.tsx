import { useState } from "react";

/** A small picture, or nothing if it won't load. */
export default function AugmentPic({ src, size }: { src?: string; size: number }) {
  const [broken, setBroken] = useState(false);
  if (!src || broken) return null;
  return (
    <img className="aug-pic" src={src} width={size} height={size} alt="" draggable={false} onError={() => setBroken(true)} />
  );
}
