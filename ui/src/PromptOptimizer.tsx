import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Sparkles } from "lucide-react";
import { rpc, errorText } from "./api";
import { Modal } from "./components";
import { PromptBodyEditor } from "./PromptBodyEditor";
import { useI18n } from "./i18n";
import "./prompt-optimizer.css";

interface Suggestion { original: string; prompt: string; model: string }
interface Props {
  body: string;
  disabled?: boolean;
  onApply: (body: string) => void;
  onError: (message: string) => void;
}

export function PromptOptimizer({ body, disabled = false, onApply, onError }: Props) {
  const { t } = useI18n();
  const [suggestion, setSuggestion] = useState<Suggestion | null>(null);
  const [optimizing, setOptimizing] = useState(false);
  const pending = useRef(false);
  const live = useRef(false);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);

  async function optimize(snapshot: string) {
    if (pending.current) return;
    pending.current = true;
    setOptimizing(true);
    onError("");
    try {
      const result = await rpc<Suggestion>("provider.optimize_draft", { prompt: snapshot, consent: true });
      if (!live.current) return;
      if (result.original !== snapshot || typeof result.prompt !== "string" || !result.prompt.trim()) throw new Error(t("模型未返回有效的优化正文。"));
      setSuggestion(result);
    } catch (reason) {
      if (live.current) onError(errorText(reason));
    } finally {
      pending.current = false;
      if (live.current) setOptimizing(false);
    }
  }

  const stale = suggestion !== null && suggestion.original !== body;
  return (
    <>
      <button type="button" className="optimize-prompt-button" disabled={disabled || optimizing || suggestion !== null || !body.trim()}
        aria-busy={optimizing} title={t("使用文本模型优化当前正文")}
        onClick={() => void optimize(body)}>
        <Sparkles size={14} aria-hidden="true" />{t(optimizing ? "正在优化…" : "优化提示词")}
      </button>
      {suggestion && createPortal(<Modal title={t("预览优化后的提示词")} wide onClose={() => setSuggestion(null)}>
        <p>{t("使用模型")}: {suggestion.model}</p>
        <div className="prompt-optimization-preview">
          <section><h3>{t("原始正文")}</h3><PromptBodyEditor label={t("原始正文")} value={suggestion.original} readOnly /></section>
          <section><h3>{t("优化后的正文")}</h3><PromptBodyEditor label={t("优化后的正文")} value={suggestion.prompt} readOnly /></section>
        </div>
        {stale && <p role="alert" className="error">{t("正文已在生成期间修改。请保留当前草稿并重新优化。")}</p>}
        <p className="muted">{t("采纳后可继续编辑或撤销，点击“保存修改”才会写入本地。")}</p>
        <footer>
          <button type="button" onClick={() => setSuggestion(null)}>{t("放弃建议")}</button>
          <button type="button" className="primary" disabled={stale || disabled} onClick={() => {
            if (suggestion.original !== body) return;
            onApply(suggestion.prompt);
            setSuggestion(null);
          }}>{t("采纳到正文")}</button>
        </footer>
      </Modal>, document.body)}
    </>
  );
}
