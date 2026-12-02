import { useEffect, useState } from "react";
import { translator, useI18n, type Locale, type MessageKey } from "./i18n";
const MAX_BASE64 = 8 * 1024 * 1024;
export function safeImageSource(value: unknown, locale: Locale = "zh-CN"): {
  src?: string;
  url?: string;
  error?: string;
} {
  const t = translator(locale);
  if (!value || typeof value !== "object")
    return { error: t("图片记录格式无效，已阻止加载") };
  const im = value as Record<string, unknown>;
  if (typeof im.base64 === "string") {
    if (
      !["image/png", "image/jpeg", "image/webp"].includes(String(im.mimeType))
    )
      return { error: t("图片类型不受支持，已阻止加载") };
    if (
      im.base64.length > MAX_BASE64 ||
      im.base64.length < 16 ||
      !/^[A-Za-z0-9+/]*={0,2}$/.test(im.base64)
    )
      return { error: t("图片数据过大或格式无效，已阻止加载") };
    try {
      const raw = atob(im.base64.slice(0, 131072));
      const b = Uint8Array.from(raw, (c) => c.charCodeAt(0));
      const dv = new DataView(b.buffer);
      let w = 0,
        h = 0;
      if (
        im.mimeType === "image/png" &&
        b.length >= 24 &&
        b[0] === 137 &&
        raw.slice(1, 4) === "PNG" &&
        raw.slice(12, 16) === "IHDR"
      ) {
        w = dv.getUint32(16);
        h = dv.getUint32(20);
      } else if (im.mimeType === "image/jpeg" && b[0] === 255 && b[1] === 216) {
        let p = 2;
        while (p + 9 < b.length) {
          if (b[p++] !== 255) break;
          while (b[p] === 255) p++;
          const marker = b[p++];
          if (marker === 217 || marker === 218) break;
          const length = dv.getUint16(p);
          if (length < 2) break;
          if (
            [
              192, 193, 194, 195, 197, 198, 199, 201, 202, 203, 205, 206, 207,
            ].includes(marker)
          ) {
            h = dv.getUint16(p + 3);
            w = dv.getUint16(p + 5);
            break;
          }
          p += length;
        }
      } else if (
        im.mimeType === "image/webp" &&
        raw.slice(0, 4) === "RIFF" &&
        raw.slice(8, 12) === "WEBP"
      ) {
        const type = raw.slice(12, 16);
        if (type === "VP8X" && b.length >= 30) {
          w = 1 + b[24] + (b[25] << 8) + (b[26] << 16);
          h = 1 + b[27] + (b[28] << 8) + (b[29] << 16);
        } else if (type === "VP8L" && b.length >= 25 && b[20] === 47) {
          w = 1 + b[21] + ((b[22] & 63) << 8);
          h = 1 + (b[22] >> 6) + (b[23] << 2) + ((b[24] & 15) << 10);
        } else if (
          type === "VP8 " &&
          b.length >= 30 &&
          b[23] === 157 &&
          b[24] === 1 &&
          b[25] === 42
        ) {
          w = dv.getUint16(26, true) & 16383;
          h = dv.getUint16(28, true) & 16383;
        }
      }
      if (!w || !h || w > 4096 || h > 4096 || w * h > 16777216)
        return { error: t("图片尺寸过大或无法安全识别，已阻止加载") };
      return { src: `data:${im.mimeType};base64,${im.base64}` };
    } catch {
      return { error: t("图片数据损坏，已阻止加载") };
    }
  }
  if (typeof im.url === "string" && im.url.length <= 8192) {
    try {
      const url = new URL(im.url);
      if (url.protocol === "https:" && !url.username && !url.password)
        return { url: url.href };
    } catch {}
  }
  return { error: t("图片链接或数据无效，已阻止加载") };
}
export function SafeImages({ images }: { images: unknown }) {
  const { t } = useI18n();
  if (images === undefined || images === null) return null;
  if (!Array.isArray(images))
    return (
      <p className="error" role="alert">
        {t("图片记录格式无效，已阻止加载")}
      </p>
    );
  return (
    <>
      {images.length > 4 && <p className="info">{t("仅显示前 4 张图片。")}</p>}
      {images.slice(0, 4).map((im, i) => (
        <SafeImage key={i} value={im} index={i} />
      ))}
    </>
  );
}
function SafeImage({ value, index }: { value: unknown; index: number }) {
  const { t, locale } = useI18n();
  const safe = safeImageSource(value, locale);
  const [failed, setFailed] = useState(false),
    [copied, setCopied] = useState<MessageKey>("复制图片链接");
  useEffect(() => { setFailed(false); setCopied("复制图片链接"); }, [value]);
  if (safe.error || failed)
    return (
      <p role="alert" className="error">
        {safe.error || t("图片解码失败，无法显示")}
      </p>
    );
  return safe.src ? (
    <img
      className="generated-image"
      src={safe.src}
      alt={t("生成图片 {index}", { index: index + 1 })}
      onError={() => setFailed(true)}
    />
  ) : (
    <div className="padded">
      <p className="info">{t("外部图片未自动加载，请核实链接后打开。")}</p>
      <a href={safe.url} target="_blank" rel="noreferrer">
        {t("打开外部图片链接")}
      </a>
      <button
        className="text-button"
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(safe.url!);
            setCopied("已复制");
          } catch {
            setCopied("复制失败，请手动复制链接");
          }
        }}
      >
        {t(copied)}
      </button>
    </div>
  );
}
