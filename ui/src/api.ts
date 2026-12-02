import { invoke } from "@tauri-apps/api/core";
import { translator } from "./messages";
export const isDesktop = () => "__TAURI_INTERNALS__" in window;
export async function rpc<T>(
  method: string,
  params: Record<string, unknown> = {},
): Promise<T> {
  if (!isDesktop())
    throw new Error(
      translator(document.documentElement.lang === "en" ? "en" : "zh-CN")("请在桌面应用中打开工作台。浏览器预览无法访问本地数据库或模型配置。"),
    );
  try {
    return await invoke<T>("rpc", { method, params });
  } catch (e) {
    throw new Error(
      typeof e === "string"
        ? e
        : e instanceof Error
          ? e.message
          : JSON.stringify(e),
    );
  }
}
export function errorText(e: unknown) {
  if (e instanceof Error) return e.message;
  if (e && typeof e === "object" && "message" in e)
    return `${"code" in e ? String(e.code) + ": " : ""}${String(e.message)}`;
  return typeof e === "string" ? e : JSON.stringify(e);
}
