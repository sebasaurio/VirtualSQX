/** Sanitiza HTML que llega de archivos externos (p.ej. notas del Builder de SQX)
 * antes de insertarlo con `dangerouslySetInnerHTML`.
 *
 * Elimina etiquetas peligrosas (script, iframe, object, embed, link, style,
 * form…) y atributos que puedan ejecutar código (`on*`, `href`/`src` con
 * `javascript:`). Conserva el formato simple (b, i, u, div, br, ul, li…).
 */
import DOMPurify from "dompurify";

export function sanitizeHtml(html: string): string {
  if (typeof window === "undefined" && typeof DOMParser === "undefined") {
    return "";
  }

  return DOMPurify.sanitize(html, {
    FORBID_TAGS: [
      "script",
      "iframe",
      "object",
      "embed",
      "link",
      "meta",
      "base",
      "style",
      "form",
      "input",
      "button",
      "textarea",
      "select",
      "option",
      "template",
      "svg",
      "math",
    ],
    FORBID_ATTR: ["style"],
  });
}