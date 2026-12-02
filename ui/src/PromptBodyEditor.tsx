import { useEffect, useRef, useState } from "react";
import type { editor, IDisposable } from "monaco-editor/editor/editor.api";
import { useI18n } from "./i18n";
import { errorText } from "./api";
import "./prompt-body-editor.css";

interface Props {
  label: string;
  value: string;
  readOnly?: boolean;
  onChange?: (value: string) => void;
  onSave?: () => void;
}

export function PromptBodyEditor({ label, value, readOnly = false, onChange, onSave }: Props) {
  const { t } = useI18n();
  const container = useRef<HTMLDivElement>(null);
  const instance = useRef<editor.IStandaloneCodeEditor | null>(null);
  const latest = useRef({ label, value, readOnly, onChange, onSave });
  latest.current = { label, value, readOnly, onChange, onSave };
  const applyingValue = useRef(false);
  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let disposed = false;
    let model: editor.ITextModel | undefined;
    let change: IDisposable | undefined;
    setReady(false);
    setError("");
    void import("./monaco").then(({ monaco }) => {
      if (disposed || !container.current) return;
      model = monaco.editor.createModel(latest.current.value, "markdown");
      const view = monaco.editor.create(container.current, {
        model,
        theme: "prompt-workbench",
        ariaLabel: latest.current.label,
        readOnly: latest.current.readOnly,
        domReadOnly: latest.current.readOnly,
        automaticLayout: true,
        // Use Monaco's stable textarea input path for WebView2 and Chinese IME support.
        editContext: false,
        minimap: { enabled: false },
        wordWrap: "on",
        fontFamily: '"SFMono-Regular", Consolas, "Microsoft YaHei", monospace',
        fontSize: 13,
        lineHeight: 24,
        lineNumbersMinChars: 3,
        scrollBeyondLastLine: false,
        folding: false,
        glyphMargin: false,
        renderLineHighlight: "line",
        overviewRulerLanes: 0,
        contextmenu: false,
        tabSize: 2,
        tabFocusMode: true,
        padding: { top: 16, bottom: 16 },
        scrollbar: { alwaysConsumeMouseWheel: false },
        quickSuggestions: false,
        wordBasedSuggestions: "off",
      });
      instance.current = view;
      change = view.onDidChangeModelContent(() => {
        if (!applyingValue.current && !latest.current.readOnly) latest.current.onChange?.(view.getValue());
      });
      // Monaco consumes editor shortcuts before they reach the window listener.
      view.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => {
        if (!latest.current.readOnly) latest.current.onSave?.();
      });
      setReady(true);
    }).catch((reason) => {
      if (!disposed) setError(errorText(reason));
    });
    return () => {
      disposed = true;
      change?.dispose();
      instance.current?.dispose();
      instance.current = null;
      model?.dispose();
    };
  }, [attempt]);

  useEffect(() => {
    const view = instance.current;
    if (view && view.getValue() !== value) {
      applyingValue.current = true;
      try {
        const model = view.getModel();
        if (readOnly || !model) view.setValue(value);
        else {
          view.pushUndoStop();
          view.executeEdits("prompt-body-update", [{ range: model.getFullModelRange(), text: value }]);
          view.pushUndoStop();
        }
      } finally { applyingValue.current = false; }
    }
  }, [value, ready]);

  useEffect(() => {
    instance.current?.updateOptions({ ariaLabel: label, readOnly, domReadOnly: readOnly });
  }, [label, readOnly, ready]);

  return (
    <div className={`prompt-body-editor${readOnly ? " readonly" : ""}`} aria-busy={!ready && !error}>
      <div ref={container} className="monaco-host" />
      {!ready && <div className="monaco-status" role={error ? "alert" : "status"}>
        {error ? <><span>{t("编辑器加载失败")} · {error}</span><button type="button" onClick={() => setAttempt((current) => current + 1)}>{t("重试")}</button></> : t("正在加载编辑器…")}
      </div>}
    </div>
  );
}
