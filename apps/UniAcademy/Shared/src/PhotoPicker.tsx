// A player's photo: from a file, the camera, or a pasted / dragged picture,
// then cropped to a square (drag to move, slider or wheel to zoom). The result
// is two small WebP files: 512 × 512 for the profile and 128 × 128 for lists
// (docs/specification.md §5.3).
import { useCallback, useEffect, useRef, useState } from "react";
import { useI18n } from "./i18n";
import { Button, Modal } from "./ui";

export type CroppedPhoto = { photo: Blob; thumb: Blob; previewUrl: string };

const VIEW = 280;

export function PhotoPicker({ onDone, onClose }: { onDone: (p: CroppedPhoto) => void; onClose: () => void }) {
  const { t } = useI18n();
  const [image, setImage] = useState<HTMLImageElement | null>(null);
  const [camera, setCamera] = useState(false);
  const [error, setError] = useState("");
  const [dragOver, setDragOver] = useState(false);

  const load = useCallback(
    (blob: Blob | null | undefined) => {
      if (!blob || !blob.type.startsWith("image/")) {
        setError(t("photoNotImage"));
        return;
      }
      const url = URL.createObjectURL(blob);
      const img = new Image();
      img.onload = () => {
        setError("");
        setCamera(false);
        setImage(img);
      };
      img.onerror = () => setError(t("photoNotImage"));
      img.src = url;
    },
    [t],
  );

  // Paste a picture anywhere while this is open.
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const item = [...(e.clipboardData?.items ?? [])].find((i) => i.type.startsWith("image/"));
      if (item) {
        e.preventDefault();
        load(item.getAsFile());
      }
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [load]);

  return (
    <Modal title={t("photo")} onClose={onClose}>
      {image ? (
        <Cropper image={image} onBack={() => setImage(null)} onDone={onDone} />
      ) : camera ? (
        <Camera onShot={load} onCancel={() => setCamera(false)} />
      ) : (
        <div
          className={`photo-drop ${dragOver ? "over" : ""}`}
          onDragOver={(e) => {
            e.preventDefault();
            setDragOver(true);
          }}
          onDragLeave={() => setDragOver(false)}
          onDrop={(e) => {
            e.preventDefault();
            setDragOver(false);
            load(e.dataTransfer.files[0]);
          }}
        >
          <div className="photo-drop-icon">📷</div>
          <div>{t("photoDrop")}</div>
          <div className="row wrap center">
            <label className="btn btn-primary">
              {t("photoUpload")}
              <input type="file" accept="image/*" hidden onChange={(e) => load(e.target.files?.[0])} />
            </label>
            {"mediaDevices" in navigator && (
              <Button type="button" onClick={() => setCamera(true)}>
                {t("photoCamera")}
              </Button>
            )}
          </div>
        </div>
      )}
      {error && <div className="error">{error}</div>}
    </Modal>
  );
}

function Camera({ onShot, onCancel }: { onShot: (b: Blob) => void; onCancel: () => void }) {
  const { t } = useI18n();
  const video = useRef<HTMLVideoElement>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let stream: MediaStream | null = null;
    navigator.mediaDevices
      .getUserMedia({ video: { facingMode: "user", width: { ideal: 1280 } }, audio: false })
      .then((s) => {
        stream = s;
        if (video.current) video.current.srcObject = s;
      })
      .catch(() => setFailed(true));
    return () => stream?.getTracks().forEach((tr) => tr.stop());
  }, []);
  const shoot = () => {
    const v = video.current;
    if (!v || !v.videoWidth) return;
    const c = document.createElement("canvas");
    c.width = v.videoWidth;
    c.height = v.videoHeight;
    c.getContext("2d")!.drawImage(v, 0, 0);
    c.toBlob((b) => b && onShot(b), "image/jpeg", 0.92);
  };
  return (
    <div className="stack">
      {failed ? <div className="error">{t("cameraFailed")}</div> : <video ref={video} autoPlay playsInline muted className="camera" />}
      <div className="row end">
        <Button type="button" onClick={onCancel}>
          {t("cancel")}
        </Button>
        <Button type="button" kind="primary" onClick={shoot} disabled={failed}>
          {t("photoTake")}
        </Button>
      </div>
    </div>
  );
}

function Cropper({ image, onBack, onDone }: { image: HTMLImageElement; onBack: () => void; onDone: (p: CroppedPhoto) => void }) {
  const { t } = useI18n();
  const base = Math.max(VIEW / image.naturalWidth, VIEW / image.naturalHeight);
  const [zoom, setZoom] = useState(1);
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const drag = useRef<{ x: number; y: number; ox: number; oy: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const scale = base * zoom;
  const w = image.naturalWidth * scale;
  const h = image.naturalHeight * scale;
  // Keep the picture covering the square.
  const clamp = (o: { x: number; y: number }, s = scale) => {
    const mx = (image.naturalWidth * s - VIEW) / 2;
    const my = (image.naturalHeight * s - VIEW) / 2;
    return { x: Math.min(mx, Math.max(-mx, o.x)), y: Math.min(my, Math.max(-my, o.y)) };
  };
  const setZoomClamped = (z: number) => {
    const nz = Math.min(4, Math.max(1, z));
    setZoom(nz);
    setOffset((o) => clamp(o, base * nz));
  };

  const finish = async () => {
    setBusy(true);
    // The square shown, in the picture's own pixels.
    const sx = (w / 2 - VIEW / 2 - offset.x) / scale;
    const sy = (h / 2 - VIEW / 2 - offset.y) / scale;
    const side = VIEW / scale;
    const render = (size: number) =>
      new Promise<Blob>((resolve) => {
        const c = document.createElement("canvas");
        c.width = c.height = size;
        const g = c.getContext("2d")!;
        g.imageSmoothingQuality = "high";
        g.drawImage(image, sx, sy, side, side, 0, 0, size, size);
        // WebP where the browser can make it, else JPEG.
        c.toBlob((b) => {
          if (b && b.type === "image/webp") resolve(b);
          else c.toBlob((j) => resolve(j!), "image/jpeg", 0.88);
        }, "image/webp", 0.85);
      });
    const [photo, thumb] = await Promise.all([render(512), render(128)]);
    onDone({ photo, thumb, previewUrl: URL.createObjectURL(photo) });
  };

  return (
    <div className="stack center-items">
      <div
        className="crop-view"
        style={{ width: VIEW, height: VIEW }}
        onPointerDown={(e) => {
          (e.target as HTMLElement).setPointerCapture(e.pointerId);
          drag.current = { x: e.clientX, y: e.clientY, ox: offset.x, oy: offset.y };
        }}
        onPointerMove={(e) => {
          const d = drag.current;
          if (d) setOffset(clamp({ x: d.ox + e.clientX - d.x, y: d.oy + e.clientY - d.y }));
        }}
        onPointerUp={() => (drag.current = null)}
        onWheel={(e) => setZoomClamped(zoom * (e.deltaY < 0 ? 1.1 : 0.9))}
      >
        <img
          src={image.src}
          alt=""
          draggable={false}
          style={{ width: w, height: h, transform: `translate(${(VIEW - w) / 2 + offset.x}px, ${(VIEW - h) / 2 + offset.y}px)` }}
        />
        <div className="crop-ring" />
      </div>
      <div className="muted small">{t("photoCropHint")}</div>
      <input type="range" min={1} max={4} step={0.01} value={zoom} onChange={(e) => setZoomClamped(Number(e.target.value))} aria-label={t("zoom")} className="zoom" />
      <div className="row end full">
        <Button type="button" onClick={onBack}>
          {t("photoOther")}
        </Button>
        <Button type="button" kind="primary" onClick={finish} disabled={busy}>
          {t("usePhoto")}
        </Button>
      </div>
    </div>
  );
}
