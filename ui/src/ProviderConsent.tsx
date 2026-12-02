import { useEffect, useState } from "react";
import { rpc, errorText } from "./api";
import { Modal } from "./components";
import { useI18n } from "./i18n";
export function ProviderConsent({
  title,
  detail,
  kind = "text",
  target,
  onCancel,
  onConfirm,
}: {
  title: string;
  detail: string;
  kind?: string;
  target?: { baseUrl: string; model: string; imageModel?: string };
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const { t } = useI18n();
  const [config, setConfig] = useState<{
      baseUrl: string;
      model: string;
      imageModel?: string;
    } | null>(null),
    [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    setConfig(null);
    setError("");
    if (target) {
      if (!target.baseUrl || !(kind === "image" ? target.imageModel : target.model))
        setError(t("请先在设置中配置服务地址与所需模型。"));
      else setConfig(target);
      return;
    }
    rpc<{ baseUrl: string; model: string; imageModel: string }>("provider.get")
      .then((c) => {
        if (live) {
          if (!c.baseUrl || !(kind === "image" ? c.imageModel : c.model))
            setError(t("请先在设置中配置服务地址与所需模型。"));
          else setConfig(c);
        }
      })
      .catch((e) => {
        if (live) setError(errorText(e));
      });
    return () => {
      live = false;
    };
  }, [kind, target?.baseUrl, target?.model, target?.imageModel]);
  return (
    <Modal title={title} onClose={onCancel}>
      <p>{detail}</p>
      {error ? (
        <p className="error" role="alert">
          {error}
        </p>
      ) : config ? (
        <>
          <dl className="system-info">
            <dt>{t("接收服务")}</dt>
            <dd>{config.baseUrl}</dd>
            <dt>{t("使用模型")}</dt>
            <dd>{kind === "image" ? config.imageModel : config.model}</dd>
          </dl>
        </>
      ) : (
        <p role="status">{t("正在读取已保存的服务地址与模型…")}</p>
      )}
      <footer>
        <button onClick={onCancel}>{t("取消")}</button>
        <button
          className="primary"
          disabled={!config}
          onClick={onConfirm}
        >
          {t("确认")}
        </button>
      </footer>
    </Modal>
  );
}
