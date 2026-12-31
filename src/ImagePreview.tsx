import { memo, useEffect, useState } from "react";
import type { Messages } from "./i18n";

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export const ImagePreview = memo(function ImagePreview({
  src,
  name,
  ext,
  sizeBytes,
  msg,
}: {
  src: string;
  name: string;
  ext: string | null;
  sizeBytes: number;
  msg: Messages;
}) {
  const [dims, setDims] = useState<{ w: number; h: number } | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setDims(null);
    setFailed(false);
  }, [src]);

  if (failed) {
    return (
      <div className="h-full flex flex-col items-center justify-center text-center bg-precision-grid rounded-lg px-6">
        <p
          className="text-[14px] font-medium"
          style={{ color: "var(--text-primary)" }}
        >
          图片无法解码预览
        </p>
        <p className="mt-1 text-[13px]" style={{ color: "var(--text-muted)" }}>
          按 Enter 可使用系统图片查看器打开
        </p>
      </div>
    );
  }

  return (
    <div className="h-full flex flex-col gap-3">
      <div
        className="flex-1 min-h-0 flex items-center justify-center rounded-lg p-4 bg-precision-grid overflow-hidden"
        style={{ border: "1px solid var(--border-hairline)" }}
      >
        <img
          src={src}
          alt={name}
          onLoad={(e) => {
            const img = e.currentTarget;
            if (img.naturalWidth > 0 && img.naturalHeight > 0) {
              setDims({ w: img.naturalWidth, h: img.naturalHeight });
            }
          }}
          onError={() => setFailed(true)}
          className="max-h-full max-w-full object-contain rounded shadow-sm"
        />
      </div>
      <div
        className="shrink-0 flex items-center justify-between text-[12.5px]"
        style={{ color: "var(--text-muted)" }}
      >
        <span>
          {msg.previewImageMeta(ext ?? "image", formatBytes(sizeBytes))}
          {dims ? ` · ${dims.w} × ${dims.h} px` : ""}
        </span>
        <span className="font-code">{formatBytes(sizeBytes)}</span>
      </div>
    </div>
  );
});
