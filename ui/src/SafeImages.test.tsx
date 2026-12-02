import { describe, it, expect } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { SafeImages, safeImageSource } from "./SafeImages";
const png =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aWQAAAABJRU5ErkJggg==";
describe("untrusted image history", () => {
  it("clears a prior decode failure when another record is selected", () => {
    const {rerender}=render(<SafeImages images={[{base64:png,mimeType:"image/png"}]} />);
    fireEvent.error(screen.getByRole("img"));
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    rerender(<SafeImages images={[{base64:png,mimeType:"image/png"}]} />);
    expect(screen.getByRole("img")).toBeInTheDocument();
  });
  it("rejects non-array images without a render crash", () => {
    render(<SafeImages images={{ url: "bad" }} />);
    expect(screen.getByRole("alert")).toHaveTextContent("格式无效");
  });
  it("guards every image item and limits display to four", () => {
    render(<SafeImages images={[null, 2, "bad", {}, {}]} />);
    expect(screen.getAllByRole("alert")).toHaveLength(4);
    expect(screen.getByText("仅显示前 4 张图片。")).toBeInTheDocument();
  });
  it("rejects script, insecure, credential URLs and unsupported MIME", () => {
    for (const url of [
      "javascript:alert(1)",
      "data:image/svg+xml,<svg/>",
      "http://example.com/a.png",
      "https://user:password@example.com/a.png",
    ])
      expect(safeImageSource({ url }).error).toBeTruthy();
    expect(
      safeImageSource({ base64: png, mimeType: "image/svg+xml" }).error,
    ).toBeTruthy();
  });
  it("does not decode oversized base64 or unsafe dimensions", () => {
    expect(
      safeImageSource({
        base64: "A".repeat(8 * 1024 * 1024 + 1),
        mimeType: "image/png",
      }).error,
    ).toMatch(/过大/);
    const bytes = Uint8Array.from(atob(png), (c) => c.charCodeAt(0));
    new DataView(bytes.buffer).setUint32(16, 65535);
    const source = btoa(String.fromCharCode(...bytes));
    expect(
      safeImageSource({ base64: source, mimeType: "image/png" }).error,
    ).toMatch(/尺寸/);
  });
  it("accepts bounded PNG and renders HTTPS only as an external link", () => {
    expect(safeImageSource({ base64: png, mimeType: "image/png" }).src).toBe(
      `data:image/png;base64,${png}`,
    );
    render(<SafeImages images={[{ url: "https://example.com/a.png" }]} />);
    expect(screen.getByRole("link")).toHaveAttribute(
      "href",
      "https://example.com/a.png",
    );
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });
});
