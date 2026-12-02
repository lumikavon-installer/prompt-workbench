import * as monaco from "monaco-editor/editor/editor.api";
import "monaco-editor/editor/contrib/find/browser/findController";
import "monaco-editor/editor/contrib/clipboard/browser/clipboard";
import "monaco-editor/editor/contrib/bracketMatching/browser/bracketMatching";
import "monaco-editor/languages/definitions/markdown/register";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";

// Both the editor and its worker are bundled locally, including in offline desktop builds.
globalThis.MonacoEnvironment = {
  getWorker: () => new EditorWorker(),
};

monaco.editor.defineTheme("prompt-workbench", {
  base: "vs",
  inherit: true,
  rules: [],
  colors: {
    "editor.background": "#fafbf9",
    "editor.foreground": "#34464c",
    "editorLineNumber.foreground": "#819087",
    "editorLineNumber.activeForeground": "#177467",
    "editor.selectionBackground": "#d3e9e3",
    "editor.inactiveSelectionBackground": "#e3eee9",
    "editor.lineHighlightBackground": "#f0f4ef",
    "editorCursor.foreground": "#177467",
  },
});

export { monaco };
