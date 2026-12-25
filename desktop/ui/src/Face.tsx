import { useEffect, useRef, useState } from "react";
import { frames } from "./api";
import portrait from "./konrad.jpg";

/** The head is a live picture laid over the photo it was made from; its soft edges make the seam invisible. */
export function Face() {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [live, setLive] = useState(false);
  useEffect(() => {
    let busy = false;
    let gone = false;
    let seen = false;
    frames((data) => {
      if (busy || gone || !(data instanceof ArrayBuffer)) return; // a slow window skips pictures instead of falling behind
      busy = true;
      createImageBitmap(new Blob([data], { type: "image/jpeg" }))
        .then((b) => {
          const c = canvas.current;
          if (c && !gone) {
            if (c.width !== b.width) c.width = c.height = b.width;
            c.getContext("2d", { alpha: false })?.drawImage(b, 0, 0);
            if (!seen) setLive((seen = true));
          }
          b.close();
        })
        .catch(() => undefined)
        .finally(() => { busy = false; });
    });
    return () => { gone = true; };
  }, []);
  return (
    <div className="person">
      <img src={portrait} alt="Konrad, wirtualny ambasador szkoły" draggable={false} />
      <canvas ref={canvas} width={512} height={512} className={live ? "on" : ""} aria-hidden />
    </div>
  );
}
