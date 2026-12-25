import { useEffect, useRef, useState } from "react";
import { frames } from "./api";
import { character } from "./characters";

/** The head is a live picture laid over the photo it was made from; its soft edges make the seam invisible. */
export function Face({ who }: { who: string }) {
  const { photo, frame, head } = character(who);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [live, setLive] = useState(false);
  useEffect(() => {
    let gone = false;
    let seen = false;
    void frames(async (data) => {
      const b = await createImageBitmap(new Blob([data], { type: "image/jpeg" }));
      const c = canvas.current;
      if (c && !gone) {
        if (c.width !== b.width) c.width = c.height = b.width;
        c.getContext("2d", { alpha: false })?.drawImage(b, 0, 0);
        if (!seen) setLive((seen = true));
      }
      b.close();
    }, () => gone);
    return () => { gone = true; };
  }, []);
  return (
    <div className="person" style={frame}>
      <img src={photo} alt="Konrad, wirtualny ambasador szkoły" draggable={false} />
      <canvas ref={canvas} width={512} height={512} className={live ? "on" : ""} style={head} aria-hidden />
    </div>
  );
}
