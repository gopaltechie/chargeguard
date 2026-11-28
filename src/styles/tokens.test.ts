import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(resolve(__dirname, "tokens.css"), "utf8");

function token(name: string): string {
  const m = css.match(new RegExp(`${name}:\\s*([^;]+);`));
  if (!m) throw new Error(`tokens.css lacks ${name}`);
  return m[1].trim();
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

describe("design tokens", () => {
  it("keeps touch targets at 44px", () => {
    expect(token("--target-min")).toBe("44px");
  });

  it.each([
    ["--ink", "--ground"],
    ["--ink", "--surface"],
    ["--muted", "--ground"],
    ["--muted", "--surface"],
    ["--muted", "--surface-2"],
    ["--accent-ink", "--accent"],
    ["--accent-soft-ink", "--accent-soft"],
    ["--danger-text", "--surface"],
    ["--ok", "--surface"],
  ])("%s on %s has contrast >= 4.5", (fg, bg) => {
    expect(contrast(token(fg), token(bg))).toBeGreaterThanOrEqual(4.5);
  });

  it("gives the reminder cards pixel sizes Rust can read", () => {
    for (const name of ["--toast-w", "--toast-pad", "--toast-gap", "--toast-alert-h", "--toast-info-h"]) {
      expect(token(name)).toMatch(/^\d+px$/);
    }
  });
});
