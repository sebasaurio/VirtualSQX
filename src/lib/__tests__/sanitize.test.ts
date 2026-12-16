import { describe, expect, it } from "vitest";
import { sanitizeHtml } from "../sanitize";

describe("sanitizeHtml", () => {
  it("conserva el formato simple (b, div, br)", () => {
    const html = "<b>Breakout setup</b><div><br></div><div>Volatility settings</div>";
    const out = sanitizeHtml(html);
    expect(out).toContain("<b>Breakout setup</b>");
    expect(out).toContain("Volatility settings");
  });

  it("elimina scripts y su contenido", () => {
    const out = sanitizeHtml("<p>ok</p><script>alert(1)</script>");
    expect(out).not.toContain("script");
    expect(out).toContain("ok");
  });

  it("elimina iframes, objects y formularios", () => {
    const out = sanitizeHtml(
      "<iframe src='https://evil'></iframe><form><input></form><object data='x'></object>",
    );
    expect(out.toLowerCase()).not.toContain("iframe");
    expect(out.toLowerCase()).not.toContain("<form");
    expect(out.toLowerCase()).not.toContain("<input");
    expect(out.toLowerCase()).not.toContain("<object");
  });

  it("elimina handlers on* y urls javascript:", () => {
    const out = sanitizeHtml(
      "<p onclick='evil()'>texto</p><a href='javascript:evil()'>link</a><img src='javascript:x'>",
    );
    expect(out).not.toContain("onclick");
    expect(out).not.toContain("javascript:");
  });

  it("elimina XSS complejo o malformado", () => {
    const out = sanitizeHtml(
      "<a href='jAvascRipT:alert(1)'>link</a><img src=x onerror=alert(1)>",
    );
    expect(out).not.toContain("alert(1)");
    expect(out).not.toContain("onerror");
  });
});