import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";
import { createElement, type ChangeEvent, type KeyboardEvent } from "react";
import { vi } from "vitest";

// App tests exercise the editor contract; PromptBodyEditor.test uses the real wrapper.
vi.mock("./PromptBodyEditor", () => ({
  PromptBodyEditor: ({ label, value, readOnly, onChange, onSave }: { label: string; value: string; readOnly?: boolean; onChange?: (value: string) => void; onSave?: () => void }) => createElement("textarea", {
    "aria-label": label, value, readOnly,
    onChange: (event: ChangeEvent<HTMLTextAreaElement>) => onChange?.(event.target.value),
    onKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") { event.preventDefault(); event.stopPropagation(); onSave?.(); }
    },
  }),
}));
afterEach(() => cleanup());
