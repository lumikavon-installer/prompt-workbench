import { useState } from "react";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Modal } from "./components";

describe("modal focus with settings tabs", () => {
  it("wraps focus through visible enabled controls, excluding inactive panels and tabs", () => {
    render(<Modal title="Settings fixture" onClose={() => {}}>
      <button role="tab" tabIndex={0}>Active tab</button>
      <button role="tab" tabIndex={-1}>Inactive tab</button>
      <section role="tabpanel"><button>Visible save</button></section>
      <section role="tabpanel" hidden inert><button>Hidden panel action</button></section>
      <fieldset disabled><button>Disabled fieldset action</button></fieldset>
      <button tabIndex={-1}>Programmatic focus only</button>
    </Modal>);
    const close = screen.getByRole("button", { name: "关闭" });
    const save = screen.getByRole("button", { name: "Visible save" });
    close.focus();
    fireEvent.keyDown(close, { key: "Tab", shiftKey: true });
    expect(save).toHaveFocus();
    fireEvent.keyDown(save, { key: "Tab" });
    expect(close).toHaveFocus();
  });

  it("lets only the nested confirmation handle Tab and Escape", () => {
    const outerClose = vi.fn();
    const innerClose = vi.fn();
    function NestedFixture() {
      const [open, setOpen] = useState(false);
      return <Modal title="Settings fixture" onClose={outerClose}>
        <button onClick={() => setOpen(true)}>Test draft</button>
        {open && <Modal title="Test confirmation" onClose={innerClose}>
          <button>Confirm fixture</button>
        </Modal>}
      </Modal>;
    }
    render(<NestedFixture />);
    fireEvent.click(screen.getByRole("button", { name: "Test draft" }));
    const inner = screen.getByRole("dialog", { name: "Test confirmation" });
    const close = within(inner).getByRole("button", { name: "关闭" });
    const confirm = within(inner).getByRole("button", { name: "Confirm fixture" });
    confirm.focus();
    fireEvent.keyDown(confirm, { key: "Tab" });
    expect(close).toHaveFocus();
    fireEvent.keyDown(close, { key: "Tab", shiftKey: true });
    expect(confirm).toHaveFocus();
    fireEvent.keyDown(confirm, { key: "Escape" });
    expect(innerClose).toHaveBeenCalledOnce();
    expect(outerClose).not.toHaveBeenCalled();
  });
});
