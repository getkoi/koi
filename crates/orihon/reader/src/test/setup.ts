import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  document.documentElement.removeAttribute("data-theme");
  document.documentElement.removeAttribute("data-zen");
  document.documentElement.removeAttribute("data-comment");
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
