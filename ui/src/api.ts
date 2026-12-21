import { invoke } from "@tauri-apps/api/core";
import { translator } from "./messages";
export const isDesktop = () => "__TAURI_INTERNALS__" in window;
export async function rpc<T>(
  method: string,
  params: Record<string, unknown> = {},
): Promise<T> {
  const t = translator(document.documentElement.lang === "en" ? "en" : "zh-CN");
  if (!isDesktop())
    throw new Error(
      t("请在桌面应用中打开工作台。浏览器预览无法访问本地数据库或模型配置。"),
    );
  try {
    return await invoke<T>("rpc", { method, params });
  } catch (e) {
    if (e && typeof e === "object" && "code" in e) {
      switch (e.code) {
        case "KEY_MISSING":
          throw new Error(t("系统凭据库缺少配置加密密钥。请恢复原加密密钥，或在 AI 配置管理器中重新保存 API Key。"));
        case "DECRYPT_FAILED":
          throw new Error(t("AI 配置管理器无法解密已保存的 API Key。请恢复原加密密钥，或重新保存 API Key。"));
        case "VAULT_UNAVAILABLE":
          throw new Error(t("AI 配置管理器无法访问系统凭据库。请检查系统凭据库后重试。"));
        case "ENCRYPTED_KEY_UNAVAILABLE":
          throw new Error(t("无法从 AI 配置管理器读取加密 API Key。请检查管理器的本地服务和 OpenAI 配置。"));
      }
    }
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
