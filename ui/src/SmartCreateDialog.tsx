import { useId, useRef, useState, type FormEvent } from "react";
import { Sparkles } from "lucide-react";
import { errorText } from "./api";
import { Field, Modal } from "./components";
import { useI18n } from "./i18n";

const maxRequirementsBytes = 16 * 1024;

export function SmartCreateDialog({ returnFocus, onClose, onCreate }: {
  returnFocus: HTMLElement;
  onClose: () => void;
  onCreate: (requirements: string) => Promise<void>;
}) {
  const { t } = useI18n();
  const [requirements, setRequirements] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const pending = useRef(false);
  const noticeId = useId();
  const limitId = useId();
  const trimmed = requirements.trim();
  const tooLong = new TextEncoder().encode(trimmed).byteLength > maxRequirementsBytes;

  function close() {
    if (!pending.current) onClose();
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending.current || !trimmed || tooLong) return;
    pending.current = true;
    setBusy(true);
    setError("");
    try {
      await onCreate(trimmed);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  return (
    <Modal title={t("智能创建")} onClose={close} closeDisabled={busy} returnFocus={returnFocus}>
      <p id={noticeId}>{t("点击「生成并保存」会将输入的要求和可用分类名称发送给已配置的模型，生成成功后会保存提示词。")}</p>
      <form onSubmit={submit}>
        <Field label={t("提示词要求")}>
          <textarea
            rows={6}
            required
            readOnly={busy}
            value={requirements}
            aria-describedby={tooLong ? `${noticeId} ${limitId}` : noticeId}
            aria-invalid={tooLong}
            onChange={(event) => { setRequirements(event.target.value); setError(""); }}
          />
        </Field>
        {tooLong && <p id={limitId} className="error" role="alert">{t("提示词要求不能超过 16 KiB（UTF-8）。")}</p>}
        {error && <p className="error" role="alert">{error}</p>}
        {busy && <p className="muted" role="status">{t("正在生成并保存…")}</p>}
        <footer>
          <button type="button" disabled={busy} onClick={close}>{t("取消")}</button>
          <button type="submit" className="primary" disabled={busy || !trimmed || tooLong}>
            <Sparkles size={16} />
            {t("生成并保存")}
          </button>
        </footer>
      </form>
    </Modal>
  );
}
